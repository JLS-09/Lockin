//! The streak: how many study days in a row you kept your word.
//!
//! - A day counts when you completed a study session that day.
//! - A day without any sessions doesn't matter: a free weekend breaks nothing.
//! - A day with sessions but none completed (all missed) ends the streak, and
//!   so does a day on which you used the emergency button.
//! - Today can only end it with the emergency button: until midnight there's
//!   still time to complete a session.
//!
//! Nothing is stored: it's worked out from the sessions every time.

use std::collections::BTreeMap;

use anyhow::Result;
use chrono::{DateTime, Local, NaiveDate, Utc};
use sqlx::sqlite::SqlitePool;

use crate::model::Streak;

/// How one day went.
#[derive(Default)]
struct Day {
    completed: bool,
    stopped: bool,
}

/// The streak at `now`, in local days. A session belongs to the day it starts.
pub async fn streak(pool: &SqlitePool, now: DateTime<Utc>) -> Result<Streak> {
    let sessions: Vec<(String, String)> = sqlx::query_as(
        "SELECT start_at, status FROM study_session
         WHERE deleted = 0 AND status IN ('done', 'stopped', 'missed', 'skipped')",
    )
    .fetch_all(pool)
    .await?;

    // A BTreeMap keeps the days in order, oldest first.
    let mut days: BTreeMap<NaiveDate, Day> = BTreeMap::new();
    for (start_at, status) in sessions {
        let date = DateTime::parse_from_rfc3339(&start_at)?
            .with_timezone(&Local)
            .date_naive();
        let day = days.entry(date).or_default();
        match status.as_str() {
            "done" => day.completed = true,
            "stopped" => day.stopped = true,
            // Missed: the day had a session, and nothing more.
            _ => {}
        }
    }

    let today = now.with_timezone(&Local).date_naive();
    let mut result = Streak {
        days: 0,
        best: 0,
        day_number: None,
    };
    for (date, day) in &days {
        if day.completed && !day.stopped {
            result.days += 1;
            result.best = result.best.max(result.days);
        } else if day.stopped || *date < today {
            result.days = 0;
        }
    }

    // Which day of the streak today is, or will be once a session is completed.
    result.day_number = match days.get(&today) {
        Some(day) if day.stopped => None,
        Some(day) if day.completed => Some(result.days),
        _ => Some(result.days + 1),
    };
    Ok(result)
}
