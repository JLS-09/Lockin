//! Points: every change is one line in `points_ledger` (earned +, lost −), so
//! the balance is simply the sum of the lines.
//!
//! Studying earns 1 point per minute, paid out when the session ends. Only
//! minutes in which the daemon was awake count (`watch`), so a suspended laptop
//! or a killed daemon earns nothing. Checking off activities earns nothing
//! either: you make those yourself, so they would be free points.
//! The emergency button costs 50 and leaves the session without study points.
//!
//! Always read through the `points_counted` view (migration 0015): it leaves
//! out the lines that don't count.

use std::collections::HashMap;

use anyhow::Result;
use chrono::{DateTime, Utc};
use sqlx::sqlite::SqlitePool;

use crate::ids::stable_id;
use crate::model::{PointsEntry, SessionState, StudySession};
use crate::{new_id, now_text};

/// The reason written for the emergency button's penalty.
pub const REASON_EMERGENCY: &str = "emergency";
/// The reason written for the minutes you studied.
pub const REASON_STUDY: &str = "study";
/// The reason written for something bought in the shop.
pub const REASON_SHOP: &str = "shop";
/// Studying this long earns one point.
pub const SECONDS_PER_POINT: i64 = 60;
/// The daemon starts a session up to 5 seconds late. This much is forgiven, so
/// a full hour is still 60 points.
pub const START_DELAY_SECONDS: i64 = 10;
/// The daemon looks every 5 seconds. When it hasn't looked for longer than
/// this, it was off or the computer slept, and that time earns nothing.
pub const WATCH_GAP_SECONDS: i64 = 60;

/// Write one line: `points` (negative for a penalty) at `at`, for `reason`,
/// optionally tied to a study session.
pub async fn add(
    pool: &SqlitePool,
    points: i64,
    reason: &str,
    session_id: Option<&str>,
    at: DateTime<Utc>,
) -> Result<()> {
    // For a session, one line per reason, with the same id on every computer
    // (ids.rs): two daemons running the session don't charge it twice.
    // Study points are the exception. Each computer writes what it watched
    // itself, and the highest counts: a laptop that slept through half the
    // session can't replace the full amount of the desktop.
    let id = match session_id {
        Some(session) if reason != REASON_STUDY => {
            stable_id("points", &format!("{session}:{reason}"))
        }
        _ => new_id(),
    };
    sqlx::query(
        "INSERT OR IGNORE INTO points_ledger (id, at, points, reason, session_id, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
    .bind(points)
    .bind(reason)
    .bind(session_id)
    .bind(now_text())
    .execute(pool)
    .await?;
    Ok(())
}

/// The daemon looks at a running session: study time since its last look earns
/// points, unless it wasn't there to see it. `state` is where the session
/// stands at `now`, so breaks are left out already.
pub async fn watch(
    pool: &SqlitePool,
    session: &StudySession,
    state: &SessionState,
    now: DateTime<Utc>,
) -> Result<()> {
    let last: Option<(i64, i64, String)> = sqlx::query_as(
        "SELECT watched_seconds, worked_seconds, seen_at FROM session_watch WHERE session_id = ?",
    )
    .bind(&session.id)
    .fetch_optional(pool)
    .await?;

    // The first look only notes where the session stands.
    let mut watched = 0;
    if let Some((watched_before, worked_before, seen_at)) = last {
        let gap = (now - DateTime::parse_from_rfc3339(&seen_at)?.with_timezone(&Utc)).num_seconds();
        watched = watched_before;
        if (0..=WATCH_GAP_SECONDS).contains(&gap) {
            watched += (state.worked_seconds - worked_before).max(0);
        }
    }

    sqlx::query(
        "INSERT INTO session_watch (session_id, watched_seconds, worked_seconds, seen_at)
         VALUES (?, ?, ?, ?)
         ON CONFLICT (session_id) DO UPDATE SET
           watched_seconds = excluded.watched_seconds,
           worked_seconds = excluded.worked_seconds,
           seen_at = excluded.seen_at",
    )
    .bind(&session.id)
    .bind(watched)
    .bind(state.worked_seconds)
    .bind(now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
    .execute(pool)
    .await?;
    Ok(())
}

/// The points a session has earned so far on this computer ("+79 pts so far").
/// Whole minutes, with `START_DELAY_SECONDS` to spare.
pub async fn earned(pool: &SqlitePool, session_id: &str) -> Result<i64> {
    let watched: Option<i64> =
        sqlx::query_scalar("SELECT watched_seconds FROM session_watch WHERE session_id = ?")
            .bind(session_id)
            .fetch_optional(pool)
            .await?;
    Ok((watched.unwrap_or(0) + START_DELAY_SECONDS) / SECONDS_PER_POINT)
}

/// Your points right now: the sum of every line.
pub async fn balance(pool: &SqlitePool) -> Result<i64> {
    let total: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(points), 0) FROM points_counted")
        .fetch_one(pool)
        .await?;
    Ok(total)
}

/// The most recent lines, newest first.
pub async fn recent(pool: &SqlitePool, limit: i64) -> Result<Vec<PointsEntry>> {
    let lines = sqlx::query_as(
        "SELECT id, at, points, reason, session_id FROM points_counted
         ORDER BY at DESC, line_order DESC LIMIT ?",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(lines)
}

/// The points each of these sessions earned or cost, summed per session.
/// Sessions without any lines are left out.
pub async fn for_sessions(
    pool: &SqlitePool,
    session_ids: &[String],
) -> Result<HashMap<String, i64>> {
    let mut totals = HashMap::new();
    for id in session_ids {
        let total: Option<i64> =
            sqlx::query_scalar("SELECT SUM(points) FROM points_counted WHERE session_id = ?")
                .bind(id)
                .fetch_one(pool)
                .await?;
        if let Some(total) = total {
            totals.insert(id.clone(), total);
        }
    }
    Ok(totals)
}
