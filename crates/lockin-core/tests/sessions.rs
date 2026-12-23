//! Tests for study sessions: planning, weekly repeats, the log and break credit,
//! and what the daemon does every tick. Times are in 2099, like the sample feeds.

use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime, Timelike, Utc};
use lockin_core::db::{self, Pool};
use lockin_core::emergency::{Checked, EmergencyStop};
use lockin_core::model::{SessionDetails, StudySession};
use lockin_core::{points, session};

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn clock(hour: u32, minute: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
}

/// A local time on a 2099 day, e.g. at(4, 13, 0) = Wed 4 Nov 2099 13:00 local.
fn at(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
    session::local_time(date(2099, 11, day), clock(hour, minute)).unwrap()
}

/// "Now" in the tests: Mon 2 Nov 2099, 09:00.
fn monday() -> DateTime<Utc> {
    at(2, 9, 0)
}

/// A session with this title and nothing else.
fn about(title: Option<&str>) -> SessionDetails {
    SessionDetails {
        title: title.map(String::from),
        ..Default::default()
    }
}

fn minutes(count: i64) -> Duration {
    Duration::minutes(count)
}

async fn empty_database() -> Pool {
    db::open_in_memory().await.unwrap()
}

/// Plan Wed 4 Nov 13:00–15:30 and return it.
async fn wednesday_session(pool: &Pool) -> StudySession {
    let id = session::plan(
        pool,
        &about(Some("Exercises")),
        at(4, 13, 0),
        at(4, 15, 30),
        monday(),
    )
    .await
    .unwrap();
    session::get(pool, &id).await.unwrap()
}

#[test]
fn semester_ends_in_january_or_july() {
    assert_eq!(session::semester_end(date(2099, 11, 4)), date(2100, 1, 31));
    assert_eq!(session::semester_end(date(2100, 1, 10)), date(2100, 1, 31));
    assert_eq!(session::semester_end(date(2100, 2, 1)), date(2100, 7, 31));
    assert_eq!(session::semester_end(date(2100, 7, 31)), date(2100, 7, 31));
    assert_eq!(session::semester_end(date(2100, 8, 1)), date(2101, 1, 31));
}

#[test]
fn credit_comes_in_whole_steps() {
    assert_eq!(session::credit_for(29 * 60), 0);
    assert_eq!(session::credit_for(30 * 60), 5 * 60);
    assert_eq!(session::credit_for(89 * 60), 10 * 60);
    assert_eq!(session::credit_for(90 * 60), 15 * 60);
}

#[tokio::test]
async fn planning_checks_the_times() {
    let pool = empty_database().await;
    let session = wednesday_session(&pool).await;
    assert_eq!(session.status, "planned");
    assert_eq!(session.title.as_deref(), Some("Exercises"));

    let nothing = SessionDetails::default();
    let plan = |start, end| session::plan(&pool, &nothing, start, end, monday());
    // Ends before it starts, in the past, too long.
    assert!(plan(at(5, 13, 0), at(5, 12, 0)).await.is_err());
    assert!(plan(at(1, 13, 0), at(1, 14, 0)).await.is_err());
    assert!(plan(at(5, 6, 0), at(5, 19, 0)).await.is_err());
    // Overlaps Wednesday's session.
    let error = plan(at(4, 15, 0), at(4, 16, 0)).await.unwrap_err();
    assert!(error.to_string().contains("overlaps"));
    // Right after it is fine.
    assert!(plan(at(4, 15, 30), at(4, 16, 30)).await.is_ok());
}

#[tokio::test]
async fn a_blank_title_is_no_title() {
    let pool = empty_database().await;
    let id = session::plan(
        &pool,
        &about(Some("  ")),
        at(4, 13, 0),
        at(4, 14, 0),
        monday(),
    )
    .await
    .unwrap();
    assert_eq!(session::get(&pool, &id).await.unwrap().title, None);
}

#[tokio::test]
async fn weekly_repeat_runs_to_the_end_of_the_semester() {
    let pool = empty_database().await;
    // A one-off session in the way on Wed 18 Nov.
    session::plan(
        &pool,
        &SessionDetails::default(),
        at(18, 14, 0),
        at(18, 15, 0),
        monday(),
    )
    .await
    .unwrap();

    let result = session::plan_weekly(
        &pool,
        &about(Some("Databanken")),
        date(2099, 11, 4),
        clock(13, 0),
        clock(15, 30),
        None,
        monday(),
    )
    .await
    .unwrap();
    // Wednesdays from 4 Nov 2099 to 27 Jan 2100: 13 weeks, one overlapping.
    assert_eq!(result.planned, 12);
    assert_eq!(result.overlapping, 1);

    let sessions = session::between(&pool, at(1, 0, 0), at(1, 0, 0) + Duration::days(120))
        .await
        .unwrap();
    let weekly: Vec<_> = sessions
        .iter()
        .filter(|s| s.series_id.as_deref() == Some(result.series_id.as_str()))
        .collect();
    assert_eq!(weekly.len(), 12);
    assert!(
        weekly
            .iter()
            .all(|s| s.title.as_deref() == Some("Databanken"))
    );
}

#[tokio::test]
async fn weekly_repeat_keeps_the_local_time_when_the_clock_changes() {
    let pool = empty_database().await;
    let now = session::local_time(date(2100, 3, 1), clock(9, 0)).unwrap();
    // Wednesdays 10 March to 14 April 2100: the clock goes forward on 28 March.
    let result = session::plan_weekly(
        &pool,
        &SessionDetails::default(),
        date(2100, 3, 10),
        clock(13, 0),
        clock(14, 0),
        Some(date(2100, 4, 14)),
        now,
    )
    .await
    .unwrap();
    assert_eq!(result.planned, 6);

    let sessions = session::between(&pool, now, now + Duration::days(60))
        .await
        .unwrap();
    for item in sessions {
        let start = DateTime::parse_from_rfc3339(&item.start_at)
            .unwrap()
            .with_timezone(&Local);
        assert_eq!((start.hour(), start.minute()), (13, 0));
    }
}

#[tokio::test]
async fn weekly_repeat_needs_a_future_start_and_room() {
    let pool = empty_database().await;
    let nothing = SessionDetails::default();
    let weekly = |first, until| {
        session::plan_weekly(
            &pool,
            &nothing,
            first,
            clock(13, 0),
            clock(14, 0),
            until,
            monday(),
        )
    };
    // The first session is already past.
    assert!(weekly(date(2099, 11, 1), None).await.is_err());
    // Ends before it starts.
    assert!(
        weekly(date(2099, 11, 4), Some(date(2099, 11, 3)))
            .await
            .is_err()
    );
    // Every week taken: refused, and the repeat isn't kept.
    weekly(date(2099, 11, 4), Some(date(2099, 11, 18)))
        .await
        .unwrap();
    assert!(
        weekly(date(2099, 11, 4), Some(date(2099, 11, 18)))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn only_sessions_still_to_come_can_change() {
    let pool = empty_database().await;
    let item = wednesday_session(&pool).await;

    session::update(
        &pool,
        &item.id,
        &about(Some("Review")),
        at(4, 14, 0),
        at(4, 16, 0),
        monday(),
    )
    .await
    .unwrap();
    let changed = session::get(&pool, &item.id).await.unwrap();
    assert_eq!(changed.title.as_deref(), Some("Review"));
    assert_eq!(
        DateTime::parse_from_rfc3339(&changed.start_at).unwrap(),
        at(4, 14, 0)
    );

    // Once it has started, it can't be changed or removed.
    session::start(&pool, &item.id, at(4, 14, 0), Some("daemon"))
        .await
        .unwrap();
    let later = at(4, 14, 10);
    assert!(
        session::update(
            &pool,
            &item.id,
            &SessionDetails::default(),
            at(4, 15, 0),
            at(4, 16, 0),
            later
        )
        .await
        .is_err()
    );
    assert!(session::remove(&pool, &item.id, later).await.is_err());
}

#[tokio::test]
async fn removing_and_bringing_back() {
    let pool = empty_database().await;
    let item = wednesday_session(&pool).await;
    session::remove(&pool, &item.id, monday()).await.unwrap();
    assert!(
        session::between(&pool, at(4, 0, 0), at(5, 0, 0))
            .await
            .unwrap()
            .is_empty()
    );

    session::restore(&pool, &item.id, monday()).await.unwrap();
    assert_eq!(
        session::between(&pool, at(4, 0, 0), at(5, 0, 0))
            .await
            .unwrap()
            .len(),
        1
    );

    // Another session took its time: it can't come back.
    session::remove(&pool, &item.id, monday()).await.unwrap();
    session::plan(
        &pool,
        &SessionDetails::default(),
        at(4, 13, 0),
        at(4, 14, 0),
        monday(),
    )
    .await
    .unwrap();
    assert!(session::restore(&pool, &item.id, monday()).await.is_err());
}

#[tokio::test]
async fn removing_this_and_following_weeks() {
    let pool = empty_database().await;
    session::plan_weekly(
        &pool,
        &SessionDetails::default(),
        date(2099, 11, 4),
        clock(13, 0),
        clock(14, 0),
        Some(date(2099, 12, 2)),
        monday(),
    )
    .await
    .unwrap();
    let all = session::between(&pool, monday(), monday() + Duration::days(40))
        .await
        .unwrap();
    assert_eq!(all.len(), 5);

    // From the third week (18 Nov) on.
    let removed = session::remove_following(&pool, &all[2].id, monday())
        .await
        .unwrap();
    assert_eq!(removed, 3);
    let left = session::between(&pool, monday(), monday() + Duration::days(40))
        .await
        .unwrap();
    assert_eq!(left.len(), 2);
}

#[tokio::test]
async fn studying_earns_break_credit() {
    let pool = empty_database().await;
    let item = wednesday_session(&pool).await;
    let start = at(4, 13, 0);

    // Not started yet.
    let state = session::state_now(&pool, &item, start - minutes(5))
        .await
        .unwrap();
    assert_eq!(state.phase, "planned");

    session::start(&pool, &item.id, start, Some("daemon"))
        .await
        .unwrap();
    let item = session::get(&pool, &item.id).await.unwrap();
    assert_eq!(item.status, "running");

    // 29 minutes in: no credit yet, so no break.
    let state = session::state_now(&pool, &item, start + minutes(29))
        .await
        .unwrap();
    assert_eq!(state.phase, "working");
    assert_eq!(state.credit_left_seconds, 0);
    assert!(!state.can_take_break);
    assert!(
        session::take_break(&pool, &item.id, start + minutes(29))
            .await
            .is_err()
    );

    // An hour in: 10 minutes of credit. A break may take all of it; this one is
    // ended after 3 minutes.
    session::take_break(&pool, &item.id, start + minutes(60))
        .await
        .unwrap();
    let state = session::state_now(&pool, &item, start + minutes(61))
        .await
        .unwrap();
    assert_eq!(state.phase, "break");
    assert_eq!(
        state.break_ends_at.as_deref(),
        Some(
            (start + minutes(70))
                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
                .as_str()
        )
    );
    session::resume(&pool, &item.id, start + minutes(63), None)
        .await
        .unwrap();

    // The 7 minutes not taken stay as credit; study time doesn't count the break.
    let state = session::state_now(&pool, &item, start + minutes(70))
        .await
        .unwrap();
    assert_eq!(state.phase, "working");
    assert_eq!(state.worked_seconds, 67 * 60);
    assert_eq!(state.credit_used_seconds, 3 * 60);
    assert_eq!(state.credit_left_seconds, 7 * 60);
    assert!(state.can_take_break);
}

/// You end a break when you like: one break can use all the credit you saved up.
#[tokio::test]
async fn a_break_lasts_as_long_as_you_like() {
    let pool = empty_database().await;
    let item = wednesday_session(&pool).await;
    let start = at(4, 13, 0);
    session::start(&pool, &item.id, start, None).await.unwrap();
    let item = session::get(&pool, &item.id).await.unwrap();

    // An hour and a half in: 15 minutes of credit, 12 of them in one go.
    session::take_break(&pool, &item.id, start + minutes(90))
        .await
        .unwrap();
    let state = session::state_now(&pool, &item, start + minutes(101))
        .await
        .unwrap();
    assert_eq!(state.phase, "break");
    assert_eq!(state.credit_left_seconds, 4 * 60);
    session::resume(&pool, &item.id, start + minutes(102), None)
        .await
        .unwrap();
    let state = session::state_now(&pool, &item, start + minutes(110))
        .await
        .unwrap();
    assert_eq!(state.credit_used_seconds, 12 * 60);
    assert_eq!(state.credit_left_seconds, 3 * 60);
    assert_eq!(state.worked_seconds, 98 * 60);
}

#[tokio::test]
async fn a_break_ends_by_itself() {
    let pool = empty_database().await;
    let item = wednesday_session(&pool).await;
    let start = at(4, 13, 0);
    session::start(&pool, &item.id, start, None).await.unwrap();
    let item = session::get(&pool, &item.id).await.unwrap();

    // 30 minutes in: 5 minutes of credit. Take 2, then a break that may last only 3.
    session::take_break(&pool, &item.id, start + minutes(30))
        .await
        .unwrap();
    session::resume(&pool, &item.id, start + minutes(32), None)
        .await
        .unwrap();
    session::take_break(&pool, &item.id, start + minutes(40))
        .await
        .unwrap();

    // No "resume" in the log, yet the break is over after 3 minutes.
    let state = session::state_now(&pool, &item, start + minutes(50))
        .await
        .unwrap();
    assert_eq!(state.phase, "working");
    assert_eq!(state.credit_used_seconds, 5 * 60);
    assert_eq!(state.credit_left_seconds, 0);
    assert_eq!(state.worked_seconds, (30 + 8 + 7) * 60);

    // The daemon's tick writes the resume, at the moment the break ended.
    let result = session::tick(&pool, start + minutes(50)).await.unwrap();
    assert_eq!(result.resumed, vec![item.id.clone()]);
    let events = session::events(&pool, &item.id).await.unwrap();
    let last = events.last().unwrap();
    assert_eq!(last.kind, "resume");
    assert_eq!(last.detail.as_deref(), Some("auto"));
    assert_eq!(
        DateTime::parse_from_rfc3339(&last.at).unwrap(),
        start + minutes(43)
    );
    // And not twice.
    let again = session::tick(&pool, start + minutes(51)).await.unwrap();
    assert!(again.resumed.is_empty());
}

#[tokio::test]
async fn the_daemon_starts_and_ends_sessions_on_time() {
    let pool = empty_database().await;
    let item = wednesday_session(&pool).await;

    // Before the start: nothing happens.
    let result = session::tick(&pool, at(4, 12, 59)).await.unwrap();
    assert!(result.started.is_empty());

    // A few seconds after the start: it starts.
    let result = session::tick(&pool, at(4, 13, 0) + Duration::seconds(5))
        .await
        .unwrap();
    assert_eq!(result.started, vec![item.id.clone()]);
    let events = session::events(&pool, &item.id).await.unwrap();
    assert_eq!(events[0].kind, "start");
    assert_eq!(events[0].detail.as_deref(), Some("daemon"));
    assert!(session::running(&pool).await.unwrap().is_some());

    // After the end: done, with the end logged at the planned end.
    let result = session::tick(&pool, at(4, 15, 31)).await.unwrap();
    assert_eq!(result.ended, vec![item.id.clone()]);
    let done = session::get(&pool, &item.id).await.unwrap();
    assert_eq!(done.status, "done");
    let events = session::events(&pool, &item.id).await.unwrap();
    assert_eq!(
        DateTime::parse_from_rfc3339(&events.last().unwrap().at).unwrap(),
        at(4, 15, 30)
    );
    let state = session::state_now(&pool, &done, at(4, 16, 0))
        .await
        .unwrap();
    assert_eq!(state.phase, "over");
    // Started 5 seconds after 13:00.
    assert_eq!(state.worked_seconds, 150 * 60 - 5);
    assert!(session::running(&pool).await.unwrap().is_none());
}

#[tokio::test]
async fn a_late_daemon_starts_the_session_late() {
    let pool = empty_database().await;
    let item = wednesday_session(&pool).await;
    // The PC was off at 13:00; the daemon comes up at 13:40.
    let result = session::tick(&pool, at(4, 13, 40)).await.unwrap();
    assert_eq!(result.started, vec![item.id.clone()]);
    let events = session::events(&pool, &item.id).await.unwrap();
    assert_eq!(events[0].detail.as_deref(), Some("late"));

    // Study time (and so credit and points) only counts from 13:40.
    let running = session::get(&pool, &item.id).await.unwrap();
    let state = session::state_now(&pool, &running, at(4, 14, 10))
        .await
        .unwrap();
    assert_eq!(state.worked_seconds, 30 * 60);
    assert_eq!(state.credit_earned_seconds, 5 * 60);
}

#[tokio::test]
async fn a_session_that_never_started_is_missed() {
    let pool = empty_database().await;
    let item = wednesday_session(&pool).await;
    // The PC was off for the whole session; the daemon comes up at 16:00.
    let result = session::tick(&pool, at(4, 16, 0)).await.unwrap();
    assert_eq!(result.missed, vec![item.id.clone()]);
    assert!(result.started.is_empty());
    let missed = session::get(&pool, &item.id).await.unwrap();
    assert_eq!(missed.status, "missed");
    assert!(session::events(&pool, &item.id).await.unwrap().is_empty());
    let state = session::state_now(&pool, &missed, at(4, 16, 0))
        .await
        .unwrap();
    assert_eq!(state.worked_seconds, 0);
    // Missed sessions don't come back as the next one.
    assert!(session::next(&pool, at(4, 16, 0)).await.unwrap().is_none());
}

#[tokio::test]
async fn a_session_starts_only_once() {
    let pool = empty_database().await;
    let item = wednesday_session(&pool).await;
    session::start(&pool, &item.id, at(4, 13, 0), Some("daemon"))
        .await
        .unwrap();
    // A second process trying the same start gets an error and no second log line.
    let again = session::start(&pool, &item.id, at(4, 13, 0), Some("daemon")).await;
    assert!(again.is_err());
    assert_eq!(session::events(&pool, &item.id).await.unwrap().len(), 1);
}

#[tokio::test]
async fn the_emergency_button_stops_a_session() {
    let pool = empty_database().await;
    let item = wednesday_session(&pool).await;
    let start = at(4, 13, 0);
    session::start(&pool, &item.id, start, None).await.unwrap();
    session::emergency_stop(&pool, &item.id, start + minutes(40))
        .await
        .unwrap();

    let stopped = session::get(&pool, &item.id).await.unwrap();
    assert_eq!(stopped.status, "stopped");
    let state = session::state_now(&pool, &stopped, start + minutes(90))
        .await
        .unwrap();
    assert_eq!(state.phase, "over");
    assert_eq!(state.worked_seconds, 40 * 60);
    // A stopped session isn't ended again by the daemon.
    let result = session::tick(&pool, at(4, 16, 0)).await.unwrap();
    assert!(result.ended.is_empty());

    // It cost 50 points, once: a second stop is refused and takes nothing.
    assert_eq!(points::balance(&pool).await.unwrap(), -50);
    assert!(
        session::emergency_stop(&pool, &item.id, start + minutes(41))
            .await
            .is_err()
    );
    assert_eq!(points::balance(&pool).await.unwrap(), -50);
    let lines = points::recent(&pool, 10).await.unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].reason, "emergency");
    assert_eq!(lines[0].session_id.as_deref(), Some(item.id.as_str()));
    let per_session = points::for_sessions(&pool, std::slice::from_ref(&item.id))
        .await
        .unwrap();
    assert_eq!(per_session.get(&item.id), Some(&-50));
}

fn seconds(count: i64) -> Duration {
    Duration::seconds(count)
}

/// A session running since Wed 13:00, and the emergency stop of a fresh daemon.
async fn running_session(pool: &Pool) -> (StudySession, EmergencyStop) {
    let item = wednesday_session(pool).await;
    session::start(pool, &item.id, at(4, 13, 0), None)
        .await
        .unwrap();
    (item, EmergencyStop::default())
}

#[tokio::test]
async fn the_emergency_stop_waits_two_minutes() {
    let pool = empty_database().await;
    let (item, mut stop) = running_session(&pool).await;
    let opened = at(4, 14, 0);

    let first = stop.keep_open(&pool, opened).await.unwrap();
    assert!(!first.stopped);
    assert_eq!(first.penalty_points, 50);
    assert_eq!(
        DateTime::parse_from_rfc3339(&first.stops_at).unwrap(),
        opened + seconds(120)
    );
    // Checking in every 2 seconds keeps the same stop going.
    let mut now = opened;
    while now < opened + seconds(118) {
        now += seconds(2);
        let answer = stop.keep_open(&pool, now).await.unwrap();
        assert!(!answer.stopped, "stopped early at {now}");
        assert_eq!(answer.started_at, first.started_at);
        assert_eq!(stop.check(&pool, now).await.unwrap(), Checked::Nothing);
    }
    assert_eq!(
        session::get(&pool, &item.id).await.unwrap().status,
        "running"
    );

    // At 2:00 the check-in stops it.
    let last = stop.keep_open(&pool, opened + seconds(120)).await.unwrap();
    assert!(last.stopped);
    assert_eq!(
        session::get(&pool, &item.id).await.unwrap().status,
        "stopped"
    );
    assert_eq!(points::balance(&pool).await.unwrap(), -50);
    assert!(stop.status(opened + seconds(121)).is_none());
}

#[tokio::test]
async fn the_daemon_stops_it_without_a_last_check_in() {
    let pool = empty_database().await;
    let (item, mut stop) = running_session(&pool).await;
    let opened = at(4, 14, 0);
    // Check-ins every 2 seconds, the last one at 1:56.
    for second in (0..=116).step_by(2) {
        stop.keep_open(&pool, opened + seconds(second))
            .await
            .unwrap();
    }
    assert_eq!(
        stop.check(&pool, opened + seconds(121)).await.unwrap(),
        Checked::Stopped(item.id.clone())
    );
    // The app's next check-in still hears that it stopped, once.
    let late = stop.keep_open(&pool, opened + seconds(122)).await.unwrap();
    assert!(late.stopped);
    assert!(stop.keep_open(&pool, opened + seconds(124)).await.is_err());
    assert_eq!(points::balance(&pool).await.unwrap(), -50);
    assert_eq!(
        session::get(&pool, &item.id).await.unwrap().status,
        "stopped"
    );
}

#[tokio::test]
async fn closing_the_stop_starts_the_wait_again() {
    let pool = empty_database().await;
    let (item, mut stop) = running_session(&pool).await;
    let opened = at(4, 14, 0);

    // "Keep studying" closes it; opening again starts from 2:00.
    stop.keep_open(&pool, opened).await.unwrap();
    assert!(stop.cancel());
    assert!(!stop.cancel());
    let again = stop.keep_open(&pool, opened + seconds(100)).await.unwrap();
    assert_eq!(
        DateTime::parse_from_rfc3339(&again.stops_at).unwrap(),
        opened + seconds(220)
    );

    // Leaving the page: no check-ins for more than 10 seconds drops it.
    assert_eq!(
        stop.check(&pool, opened + seconds(111)).await.unwrap(),
        Checked::Lapsed
    );
    assert!(stop.status(opened + seconds(111)).is_none());
    // Coming back much later doesn't stop it at once: the wait starts again.
    let later = stop.keep_open(&pool, opened + seconds(300)).await.unwrap();
    assert!(!later.stopped);
    assert_eq!(
        DateTime::parse_from_rfc3339(&later.stops_at).unwrap(),
        opened + seconds(420)
    );
    assert_eq!(
        session::get(&pool, &item.id).await.unwrap().status,
        "running"
    );
    assert_eq!(points::balance(&pool).await.unwrap(), 0);
}

#[tokio::test]
async fn the_stop_needs_a_running_session() {
    let pool = empty_database().await;
    let (item, mut stop) = running_session(&pool).await;
    stop.keep_open(&pool, at(4, 15, 30) - seconds(5))
        .await
        .unwrap();
    // The session reaches its planned end while the stop is open: no penalty.
    session::tick(&pool, at(4, 15, 30)).await.unwrap();
    assert_eq!(
        stop.check(&pool, at(4, 15, 30)).await.unwrap(),
        Checked::Nothing
    );
    assert!(stop.keep_open(&pool, at(4, 15, 31)).await.is_err());
    assert_eq!(session::get(&pool, &item.id).await.unwrap().status, "done");
    assert_eq!(points::balance(&pool).await.unwrap(), 0);
}

#[tokio::test]
async fn next_is_the_first_planned_session() {
    let pool = empty_database().await;
    assert!(session::next(&pool, monday()).await.unwrap().is_none());
    let item = wednesday_session(&pool).await;
    session::plan(
        &pool,
        &SessionDetails::default(),
        at(5, 9, 0),
        at(5, 10, 0),
        monday(),
    )
    .await
    .unwrap();
    assert_eq!(
        session::next(&pool, monday()).await.unwrap().unwrap().id,
        item.id
    );
}
