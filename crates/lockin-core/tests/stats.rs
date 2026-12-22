//! Tests for the statistics per week. Times are in 2099, like the other tests:
//! Mon 2 Nov 2099 starts the first week.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use lockin_core::db::{self, Pool};
use lockin_core::model::{SessionDetails, WeekStats};
use lockin_core::{activity, points, session, stats};

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2099, 11, day).unwrap()
}

/// A local time on a 2099 day: at(4, 13, 0) = Wed 4 Nov 2099 13:00.
fn at(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
    session::local_time(date(day), NaiveTime::from_hms_opt(hour, minute, 0).unwrap()).unwrap()
}

async fn database() -> Pool {
    let pool = db::open_in_memory().await.unwrap();
    sqlx::query(
        "INSERT INTO course (id, name, code, updated_at)
         VALUES ('c1', 'Databanken', 'E1', '2099-11-01T00:00:00Z')",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool
}

/// Plan a session from this hour, this many minutes long.
async fn plan(pool: &Pool, course: Option<&str>, start: DateTime<Utc>, minutes: i64) -> String {
    let details = SessionDetails {
        course_id: course.map(String::from),
        ..Default::default()
    };
    let end = start + Duration::minutes(minutes);
    session::plan(pool, &details, start, end, at(2, 0, 0) - Duration::days(1))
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

/// The weeks of 2 and 9 November, seen on Fri 13 Nov.
async fn two_weeks(pool: &Pool) -> Vec<WeekStats> {
    stats::weeks(pool, date(4), date(13), at(13, 18, 0))
        .await
        .unwrap()
}

#[tokio::test]
async fn empty_weeks_are_there_with_zeros() {
    let weeks = two_weeks(&database().await).await;
    assert_eq!(weeks.len(), 2);
    assert_eq!(weeks[0].week, "2099-11-02");
    assert_eq!(weeks[1].week, "2099-11-09");
    assert_eq!(weeks[0].planned_seconds, 0);
    assert!(weeks[0].courses.is_empty());
}

#[tokio::test]
async fn planned_studied_and_breaks_per_course() {
    let pool = database().await;
    // An hour of Databanken with a 5-minute break, and half an hour without a course.
    let id = plan(&pool, Some("c1"), at(4, 13, 0), 60).await;
    daemon(&pool, at(4, 13, 0), at(4, 13, 40)).await;
    session::take_break(&pool, &id, at(4, 13, 40))
        .await
        .unwrap();
    daemon(&pool, at(4, 13, 40), at(4, 14, 0)).await;
    plan(&pool, None, at(5, 9, 0), 30).await;
    daemon(&pool, at(5, 9, 0), at(5, 9, 30)).await;
    // Still to come, next week.
    plan(&pool, Some("c1"), at(14, 9, 0), 120).await;

    let weeks = two_weeks(&pool).await;
    let first = &weeks[0];
    assert_eq!(first.planned_seconds, 90 * 60);
    assert_eq!(first.studied_seconds, 85 * 60);
    assert_eq!(first.break_taken_seconds, 5 * 60);
    assert_eq!(first.break_earned_seconds, 10 * 60);
    assert_eq!(first.points, 85);
    assert_eq!(first.courses.len(), 2);
    assert_eq!(first.courses[0].course_id.as_deref(), Some("c1"));
    assert_eq!(first.courses[0].studied_seconds, 55 * 60);
    assert_eq!(first.courses[1].course_id, None);

    assert_eq!(weeks[1].planned_seconds, 120 * 60);
    assert_eq!(weeks[1].studied_seconds, 0);
}

#[tokio::test]
async fn sleeping_doesnt_count_as_studying() {
    let pool = database().await;
    plan(&pool, None, at(4, 13, 0), 120).await;
    // 10 minutes, then the laptop sleeps until the next day.
    daemon(&pool, at(4, 13, 0), at(4, 13, 10)).await;
    daemon(&pool, at(5, 8, 0), at(5, 8, 1)).await;
    let first = &two_weeks(&pool).await[0];
    assert_eq!(first.studied_seconds, 10 * 60);
    assert_eq!(first.break_earned_seconds, 0);
}

#[tokio::test]
async fn sessions_from_before_points_use_their_log() {
    let pool = database().await;
    let id = plan(&pool, None, at(4, 13, 0), 60).await;
    session::start(&pool, &id, at(4, 13, 0), None)
        .await
        .unwrap();
    session::finish(&pool, &id, at(4, 14, 0)).await.unwrap();
    sqlx::query("DELETE FROM session_watch")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(two_weeks(&pool).await[0].studied_seconds, 60 * 60);

    // The points another computer earned with it say more than the log.
    points::add(&pool, 45, points::REASON_STUDY, Some(&id), at(4, 14, 0))
        .await
        .unwrap();
    assert_eq!(two_weeks(&pool).await[0].studied_seconds, 45 * 60);
}

#[tokio::test]
async fn stops_missed_sessions_and_activities() {
    let pool = database().await;
    let id = plan(&pool, None, at(4, 13, 0), 60).await;
    daemon(&pool, at(4, 13, 0), at(4, 13, 20)).await;
    session::emergency_stop(&pool, &id, at(4, 13, 20))
        .await
        .unwrap();
    plan(&pool, None, at(5, 9, 0), 60).await;
    session::tick(&pool, at(5, 12, 0)).await.unwrap(); // the PC was off: missed

    let done = activity::add_to_week(&pool, None, date(2), "Read")
        .await
        .unwrap();
    activity::set_done(&pool, &done, true).await.unwrap();
    activity::add_to_week(&pool, None, date(2), "Write")
        .await
        .unwrap();

    let first = &two_weeks(&pool).await[0];
    assert_eq!((first.emergency_stops, first.missed), (1, 1));
    // The minutes until the stop were studied, they just earned nothing.
    assert_eq!(first.studied_seconds, 20 * 60);
    assert_eq!(first.points, -50);
    assert_eq!((first.activities_done, first.activities_total), (1, 2));
}

#[tokio::test]
async fn sunday_evening_belongs_to_the_week_before() {
    let pool = database().await;
    plan(&pool, None, at(8, 23, 0), 90).await;
    plan(&pool, None, at(9, 0, 45), 30).await;
    let weeks = two_weeks(&pool).await;
    assert_eq!(weeks[0].planned_seconds, 90 * 60);
    assert_eq!(weeks[1].planned_seconds, 30 * 60);
}
