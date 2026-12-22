//! The streak: how many study days in a row you kept your word.
//!
//! - A day counts when you completed a study session and studied at least
//!   `MINUTES_NEEDED` that day.
//! - A day without any sessions doesn't matter: a free weekend breaks nothing.
//!   Neither does a day with only a short session: doing a little must never
//!   be worse than doing nothing.
//! - A day on which you missed a session and didn't make up for it ends the
//!   streak, and so does a day on which you used the emergency button.
//! - Today can only end it with the emergency button: until midnight there's
//!   still time to study.
//!
//! Nothing is stored: it's worked out from the sessions every time.

use std::collections::BTreeMap;

use anyhow::Result;
use chrono::{DateTime, Local, NaiveDate, Utc};
use sqlx::sqlite::SqlitePool;

use crate::model::Streak;
use crate::points::START_DELAY_SECONDS;
use crate::{session, stats};

/// A day needs this many minutes of studying to count, so a one-minute session
/// can't keep a streak alive.
pub const MINUTES_NEEDED: i64 = 30;

/// How one day went.
#[derive(Default)]
struct Day {
    /// Seconds studied in completed sessions.
    studied: i64,
    stopped: bool,
    missed: bool,
}

impl Day {
    fn counts(&self) -> bool {
        // The daemon starts a session a few seconds late: half an hour is enough.
        !self.stopped && self.studied + START_DELAY_SECONDS >= MINUTES_NEEDED * 60
    }

    /// `over`: the day is behind us.
    fn ends_the_streak(&self, over: bool) -> bool {
        self.stopped || (over && self.missed && !self.counts())
    }
}

/// The streak at `now`, in local days. A session belongs to the day it starts.
pub async fn streak(pool: &SqlitePool, now: DateTime<Utc>) -> Result<Streak> {
    let sessions: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT id, start_at, status FROM study_session
         WHERE deleted = 0 AND status IN ('done', 'stopped', 'missed', 'skipped')",
    )
    .fetch_all(pool)
    .await?;
    let watched = stats::watched(pool).await?;

    // A BTreeMap keeps the days in order, oldest first.
    let mut days: BTreeMap<NaiveDate, Day> = BTreeMap::new();
    for (id, start_at, status) in sessions {
        let date = DateTime::parse_from_rfc3339(&start_at)?
            .with_timezone(&Local)
            .date_naive();
        let day = days.entry(date).or_default();
        match status.as_str() {
            "done" => {
                day.studied += match watched.get(&id) {
                    Some(seconds) => *seconds,
                    // From before the daemon counted minutes: what the log says.
                    None => {
                        let item = session::get(pool, &id).await?;
                        session::state_now(pool, &item, now).await?.worked_seconds
                    }
                }
            }
            "stopped" => day.stopped = true,
            _ => day.missed = true,
        }
    }

    let today = now.with_timezone(&Local).date_naive();
    let mut result = Streak {
        days: 0,
        best: 0,
        day_number: None,
        minutes_needed: MINUTES_NEEDED,
    };
    for (date, day) in &days {
        if day.counts() {
            result.days += 1;
            result.best = result.best.max(result.days);
        } else if day.ends_the_streak(*date < today) {
            result.days = 0;
        }
    }

    // Which day of the streak today is, or will be once you've studied enough.
    result.day_number = match days.get(&today) {
        Some(day) if day.stopped => None,
        Some(day) if day.counts() => Some(result.days),
        _ => Some(result.days + 1),
    };
    Ok(result)
}
