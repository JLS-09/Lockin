//! Tests for earning points (only minutes the daemon saw) and for the streak.
//! Times are in 2099, like the other tests: Mon 2 Nov 2099 is "now" at first.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use lockin_core::db::{self, Pool};
use lockin_core::model::SessionDetails;
use lockin_core::streak::streak;
use lockin_core::{ids, points, session};

/// A local time on a 2099 day: at(4, 13, 0) = Wed 4 Nov 2099 13:00.
fn at(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
    session::local_time(
        NaiveDate::from_ymd_opt(2099, 11, day).unwrap(),
        NaiveTime::from_hms_opt(hour, minute, 0).unwrap(),
    )
    .unwrap()
}

/// Plan a session of one hour.
async fn plan(pool: &Pool, day: u32, hour: u32) -> String {
    session::plan(
        pool,
        &SessionDetails::default(),
        at(day, hour, 0),
        at(day, hour + 1, 0),
        at(2, 9, 0),
    )
    .await
    .unwrap()
}

/// The daemon running from `from` to `to`: a tick every 5 seconds.
async fn daemon(pool: &Pool, from: DateTime<Utc>, to: DateTime<Utc>) {
    let mut now = from;
    while now <= to {
        session::tick(pool, now).await.unwrap();
        now += Duration::seconds(5);
    }
}

#[tokio::test]
async fn an_hour_studied_is_sixty_points() {
    let pool = db::open_in_memory().await.unwrap();
    let id = plan(&pool, 4, 13).await;
    // The daemon's ticks don't fall exactly on the hour.
    let first = at(4, 13, 0) + Duration::seconds(4);
    daemon(&pool, first, at(4, 13, 30)).await;
    assert_eq!(points::earned(&pool, &id).await.unwrap(), 30);
    // Paid out at the end, not before.
    assert_eq!(points::balance(&pool).await.unwrap(), 0);
    daemon(&pool, at(4, 13, 30), at(4, 14, 1)).await;
    assert_eq!(points::balance(&pool).await.unwrap(), 60);
    let lines = points::recent(&pool, 10).await.unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].reason, "study");
}

/// A test session can be taken out again: its points, its log and its day of the streak.
#[tokio::test]
async fn a_forgotten_session_leaves_nothing() {
    let pool = db::open_in_memory().await.unwrap();
    let id = plan(&pool, 4, 13).await;
    daemon(&pool, at(4, 13, 0), at(4, 13, 30)).await;
    assert!(session::forget(&pool, &id).await.is_err(), "it's running");
    daemon(&pool, at(4, 13, 30), at(4, 14, 1)).await;
    assert_eq!(points::balance(&pool).await.unwrap(), 60);
    assert_eq!(streak(&pool, at(4, 15, 0)).await.unwrap().days, 1);

    session::forget(&pool, &id).await.unwrap();
    assert_eq!(points::balance(&pool).await.unwrap(), 0);
    assert_eq!(streak(&pool, at(4, 15, 0)).await.unwrap().days, 0);
    let shown = session::between(&pool, at(1, 0, 0), at(30, 0, 0)).await;
    assert!(shown.unwrap().is_empty());
    // Soft-deleted, so the sync tells the other computers.
    let rows: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM study_session WHERE deleted = 1)
              + (SELECT COUNT(*) FROM session_event WHERE deleted = 0)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rows, 1);
}

#[tokio::test]
async fn half_minutes_are_not_rounded_up() {
    let pool = db::open_in_memory().await.unwrap();
    let id = plan(&pool, 4, 13).await;
    let half_past = at(4, 13, 29) + Duration::seconds(30);
    daemon(&pool, at(4, 13, 0), half_past).await;
    assert_eq!(points::earned(&pool, &id).await.unwrap(), 29);
}

#[tokio::test]
async fn breaks_earn_nothing() {
    let pool = db::open_in_memory().await.unwrap();
    let id = plan(&pool, 4, 13).await;
    daemon(&pool, at(4, 13, 0), at(4, 13, 40)).await;
    session::take_break(&pool, &id, at(4, 13, 40))
        .await
        .unwrap();
    // The break ends by itself after 5 minutes.
    daemon(&pool, at(4, 13, 40), at(4, 14, 0)).await;
    assert_eq!(points::balance(&pool).await.unwrap(), 55);
}

#[tokio::test]
async fn a_sleeping_computer_earns_nothing() {
    let pool = db::open_in_memory().await.unwrap();
    plan(&pool, 4, 13).await;
    // 10 minutes of studying, then the laptop closes until the next morning.
    daemon(&pool, at(4, 13, 0), at(4, 13, 10)).await;
    daemon(&pool, at(5, 8, 0), at(5, 8, 1)).await;
    assert_eq!(points::balance(&pool).await.unwrap(), 10);

    // Half an hour of sleep in the middle.
    plan(&pool, 6, 13).await;
    daemon(&pool, at(6, 13, 0), at(6, 13, 10)).await;
    daemon(&pool, at(6, 13, 40), at(6, 14, 0)).await;
    assert_eq!(points::balance(&pool).await.unwrap(), 10 + 30);
}

#[tokio::test]
async fn the_emergency_button_leaves_only_the_penalty() {
    let pool = db::open_in_memory().await.unwrap();
    let id = plan(&pool, 4, 13).await;
    daemon(&pool, at(4, 13, 0), at(4, 13, 50)).await;
    session::emergency_stop(&pool, &id, at(4, 13, 50))
        .await
        .unwrap();
    assert_eq!(points::balance(&pool).await.unwrap(), -50);

    // Another computer let it run to the end before it heard of the stop.
    points::add(&pool, 60, points::REASON_STUDY, Some(&id), at(4, 14, 0))
        .await
        .unwrap();
    assert_eq!(points::balance(&pool).await.unwrap(), -50);
}

#[tokio::test]
async fn two_computers_earn_a_session_once() {
    let pool = db::open_in_memory().await.unwrap();
    let id = plan(&pool, 4, 13).await;
    let end = at(4, 14, 0);
    // The laptop slept through a part, the desktop saw all of it; twice the
    // same amount counts once too.
    for amount in [20, 60, 60] {
        points::add(&pool, amount, points::REASON_STUDY, Some(&id), end)
            .await
            .unwrap();
    }
    // Opening the database must not merge the lines into one id.
    assert_eq!(ids::make_ids_stable(&pool).await.unwrap(), 0);
    assert_eq!(points::balance(&pool).await.unwrap(), 60);
    assert_eq!(points::recent(&pool, 10).await.unwrap().len(), 1);
    let per_session = points::for_sessions(&pool, std::slice::from_ref(&id))
        .await
        .unwrap();
    assert_eq!(per_session.get(&id), Some(&60));
}

/// A session of an hour on this day that ended with this status; a done one was
/// studied in full.
async fn ended(pool: &Pool, day: u32, hour: u32, status: &str) {
    ended_after(pool, day, hour, status, 60).await;
}

/// The same, with this many minutes studied.
async fn ended_after(pool: &Pool, day: u32, hour: u32, status: &str, minutes: i64) {
    let id = plan(pool, day, hour).await;
    sqlx::query("UPDATE study_session SET status = ? WHERE id = ?")
        .bind(status)
        .bind(&id)
        .execute(pool)
        .await
        .unwrap();
    if status == "done" {
        let end = at(day, hour + 1, 0);
        points::add(pool, minutes, points::REASON_STUDY, Some(&id), end)
            .await
            .unwrap();
    }
}

/// (days, best, day number) at noon on this day.
async fn streak_on(pool: &Pool, day: u32) -> (i64, i64, Option<i64>) {
    let found = streak(pool, at(day, 12, 0)).await.unwrap();
    (found.days, found.best, found.day_number)
}

#[tokio::test]
async fn free_days_keep_the_streak() {
    let pool = db::open_in_memory().await.unwrap();
    assert_eq!(streak_on(&pool, 4).await, (0, 0, Some(1)));
    ended(&pool, 4, 13, "done").await;
    ended(&pool, 6, 9, "done").await;
    ended(&pool, 6, 13, "done").await; // twice on a day is still one day
    // Nothing on Thursday, nor in the weekend.
    assert_eq!(streak_on(&pool, 9).await, (2, 2, Some(3)));
    ended(&pool, 9, 9, "done").await;
    assert_eq!(streak_on(&pool, 9).await, (3, 3, Some(3)));
}

#[tokio::test]
async fn a_missed_day_ends_it_but_not_before_midnight() {
    let pool = db::open_in_memory().await.unwrap();
    ended(&pool, 4, 13, "done").await;
    ended(&pool, 5, 13, "done").await;
    ended(&pool, 6, 9, "missed").await;
    // Still today: another session can save it.
    assert_eq!(streak_on(&pool, 6).await, (2, 2, Some(3)));
    assert_eq!(streak_on(&pool, 7).await, (0, 2, Some(1)));
    ended(&pool, 6, 15, "done").await;
    assert_eq!(streak_on(&pool, 7).await, (3, 3, Some(4)));
}

#[tokio::test]
async fn the_emergency_button_ends_it_at_once() {
    let pool = db::open_in_memory().await.unwrap();
    ended(&pool, 4, 13, "done").await;
    ended(&pool, 5, 9, "stopped").await;
    ended(&pool, 5, 13, "done").await; // doesn't make up for it
    assert_eq!(streak_on(&pool, 5).await, (0, 1, None));
    assert_eq!(streak_on(&pool, 6).await, (0, 1, Some(1)));
}

#[tokio::test]
async fn a_day_needs_half_an_hour() {
    let pool = db::open_in_memory().await.unwrap();
    ended(&pool, 4, 13, "done").await;
    // 29 minutes don't count, but don't end the streak either.
    ended_after(&pool, 5, 9, "done", 29).await;
    assert_eq!(streak_on(&pool, 5).await, (1, 1, Some(2)));
    assert_eq!(streak_on(&pool, 6).await, (1, 1, Some(2)));
    // Two short sessions together do.
    ended_after(&pool, 5, 11, "done", 1).await;
    assert_eq!(streak_on(&pool, 6).await, (2, 2, Some(3)));
    // A short one doesn't make up for a missed one.
    ended(&pool, 6, 9, "missed").await;
    ended_after(&pool, 6, 11, "done", 5).await;
    assert_eq!(streak_on(&pool, 7).await, (0, 2, Some(1)));
}
