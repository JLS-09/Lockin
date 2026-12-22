//! The statistics: how much you planned and how much you really did, per week
//! and per course. Everything is worked out from the sessions, their log and the
//! activities, nothing is kept separately.
//!
//! The app asks for a range of weeks and adds them up itself for "Semester", so
//! switching between "This week" and "Semester" needs no new request.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, Utc};
use sqlx::sqlite::SqlitePool;

use crate::model::{CourseTime, StudySession, WeekStats};
use crate::points::{self, SECONDS_PER_POINT};
use crate::session;

/// The Monday of the week a day falls in.
pub fn monday_of(date: NaiveDate) -> NaiveDate {
    date - Duration::days(date.weekday().num_days_from_monday() as i64)
}

/// The Monday (local time) of the week a stored time falls in.
fn week_of(time: &str) -> Result<NaiveDate> {
    let local = DateTime::parse_from_rfc3339(time)?.with_timezone(&Local);
    Ok(monday_of(local.date_naive()))
}

/// The study time of each session that the daemon really saw, in seconds.
///
/// The log alone would count a sleeping computer as studying (points.rs), so
/// what the daemon watched wins: the session's study points (these arrive from
/// your other computer too) or what this computer watched, whichever is more.
/// Sessions from before that was recorded aren't in the answer.
pub(crate) async fn watched(pool: &SqlitePool) -> Result<HashMap<String, i64>> {
    let mut found: HashMap<String, i64> =
        sqlx::query_as("SELECT session_id, watched_seconds FROM session_watch")
            .fetch_all(pool)
            .await?
            .into_iter()
            .collect();
    let paid: Vec<(String, i64)> = sqlx::query_as(
        "SELECT session_id, points FROM points_counted
         WHERE reason = ? AND session_id IS NOT NULL",
    )
    .bind(points::REASON_STUDY)
    .fetch_all(pool)
    .await?;
    for (session_id, amount) in paid {
        let seconds = found.entry(session_id).or_default();
        *seconds = (*seconds).max(amount * SECONDS_PER_POINT);
    }
    Ok(found)
}

/// Add one session to its week.
async fn add_session(
    pool: &SqlitePool,
    week: &mut WeekStats,
    item: &StudySession,
    watched: Option<i64>,
    now: DateTime<Utc>,
) -> Result<()> {
    let start = DateTime::parse_from_rfc3339(&item.start_at)?;
    let end = DateTime::parse_from_rfc3339(&item.end_at)?;
    let planned = (end - start).num_seconds();
    let state = session::state_now(pool, item, now).await?;
    let studied = watched.unwrap_or(state.worked_seconds);

    week.planned_seconds += planned;
    week.studied_seconds += studied;
    week.break_taken_seconds += state.credit_used_seconds;
    // Never less than what was taken: the credit in the session itself comes
    // from the log, which can be a little ahead of what was watched.
    week.break_earned_seconds += session::credit_for(studied).max(state.credit_used_seconds);
    match item.status.as_str() {
        "stopped" => week.emergency_stops += 1,
        "missed" => week.missed += 1,
        _ => {}
    }

    match week
        .courses
        .iter_mut()
        .find(|course| course.course_id == item.course_id)
    {
        Some(course) => {
            course.planned_seconds += planned;
            course.studied_seconds += studied;
        }
        None => week.courses.push(CourseTime {
            course_id: item.course_id.clone(),
            planned_seconds: planned,
            studied_seconds: studied,
        }),
    }
    Ok(())
}

/// The statistics of every week from the one `from` falls in to the one `to`
/// falls in, both included, oldest first. Weeks without anything are there too,
/// with zeros. A session belongs to the week it starts in, in local time.
pub async fn weeks(
    pool: &SqlitePool,
    from: NaiveDate,
    to: NaiveDate,
    now: DateTime<Utc>,
) -> Result<Vec<WeekStats>> {
    let first = monday_of(from);
    let last = monday_of(to);
    let mut weeks: BTreeMap<NaiveDate, WeekStats> = BTreeMap::new();
    let mut monday = first;
    while monday <= last {
        weeks.insert(
            monday,
            WeekStats {
                week: monday.format("%Y-%m-%d").to_string(),
                ..Default::default()
            },
        );
        monday += Duration::days(7);
    }

    let watched = watched(pool).await?;
    let range_start = session::local_time(first, NaiveTime::MIN)?;
    let range_end = session::local_time(last + Duration::days(7), NaiveTime::MIN)?;
    for item in session::between(pool, range_start, range_end).await? {
        if let Some(week) = weeks.get_mut(&week_of(&item.start_at)?) {
            add_session(pool, week, &item, watched.get(&item.id).copied(), now).await?;
        }
    }

    let activities: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT week, SUM(done), COUNT(*) FROM activity_with_week
         WHERE week IS NOT NULL GROUP BY week",
    )
    .fetch_all(pool)
    .await?;
    for (monday, done, total) in activities {
        if let Some(week) = weeks.get_mut(&monday.parse::<NaiveDate>()?) {
            week.activities_done = done;
            week.activities_total = total;
        }
    }

    // Earned and lost with studying; what you'll spend in the shop isn't about studying.
    let changes: Vec<(String, i64)> =
        sqlx::query_as("SELECT at, points FROM points_counted WHERE session_id IS NOT NULL")
            .fetch_all(pool)
            .await?;
    for (at, amount) in changes {
        if let Some(week) = weeks.get_mut(&week_of(&at)?) {
            week.points += amount;
        }
    }

    Ok(weeks.into_values().collect())
}
