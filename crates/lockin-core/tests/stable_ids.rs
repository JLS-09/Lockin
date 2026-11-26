//! Stable ids (`lockin_core::ids`): rows that each computer makes on its own
//! get the same id everywhere, and databases from before get converted once.

use chrono::{Duration, Utc};
use lockin_core::apps::InstalledApp;
use lockin_core::db::{self, Pool};
use lockin_core::ids::{self, stable_id};
use lockin_core::model::SessionDetails;
use lockin_core::{activity, block, session, timeedit};

const SAMPLE: &str = include_str!("fixtures/timeedit_sample.ics");

async fn count(pool: &Pool, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

async fn exec(pool: &Pool, sql: &str) {
    sqlx::query(sql).execute(pool).await.unwrap();
}

/// A database the way Lockin made it before stable ids: random ids.
async fn old_style_database() -> Pool {
    let pool = db::open_in_memory().await.unwrap();
    exec(
        &pool,
        "INSERT INTO course (id, name, code, updated_at) VALUES
        ('old-c1', 'Signalen en systemen', 'E702010A', '2099-11-01T10:00:00Z')",
    )
    .await;
    exec(
        &pool,
        "INSERT INTO calendar_source (id, kind, url, updated_at) VALUES
        ('old-f1', 'timeedit', 'https://example.test/te.ics', '2099-11-01T10:00:00Z')",
    )
    .await;
    exec(&pool, "INSERT INTO class_block (id, source_id, ical_uid, course_id, kind, title,
                 start_at, end_at, updated_at) VALUES
        ('old-b1', 'old-f1', 'uid-1', 'old-c1', 'werkcollege', 'E702010A. Signalen en systemen, werkcollege',
         '2099-11-10T12:30:00Z', '2099-11-10T14:30:00Z', '2099-11-01T10:00:00Z')").await;
    exec(
        &pool,
        "INSERT INTO activity_template (id, course_id, kind, title, updated_at) VALUES
        ('old-t1', 'old-c1', 'werkcollege', 'Exercises', '2099-11-01T10:00:00Z')",
    )
    .await;
    exec(&pool, "INSERT INTO activity (id, block_id, template_id, course_id, title, done, done_at, updated_at) VALUES
        ('old-a1', 'old-b1', 'old-t1', 'old-c1', 'Exercises', 1, '2099-11-10T16:00:00Z', '2099-11-10T16:00:00Z'),
        ('old-a2', 'old-b1', NULL, 'old-c1', 'Ask about the FFT', 0, NULL, '2099-11-10T16:00:00Z')").await;
    pool
}

#[tokio::test]
async fn old_ids_become_stable_once() {
    let pool = old_style_database().await;
    let moved = ids::make_ids_stable(&pool).await.unwrap();
    assert!(moved > 0);

    let course = stable_id("course", "E702010A");
    let class = stable_id("class", "uid-1");
    let template = stable_id("template", &format!("{course}:werkcollege:Exercises"));
    let exercises = stable_id("activity", &format!("{template}:{class}"));

    // One live course, class, feed and template, at their stable ids.
    assert_eq!(
        count(&pool, "SELECT COUNT(*) FROM course WHERE deleted = 0").await,
        1
    );
    assert_eq!(
        count(
            &pool,
            &format!("SELECT COUNT(*) FROM course WHERE id = '{course}' AND deleted = 0")
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            &format!(
                "SELECT COUNT(*) FROM class_block WHERE id = '{class}' AND ical_uid = 'uid-1'
             AND course_id = '{course}' AND source_id = '{}' AND deleted = 0",
                stable_id("feed", "https://example.test/te.ics")
            )
        )
        .await,
        1
    );
    // The template activity kept its check-off; the hand-made one points at the new class.
    assert_eq!(
        count(
            &pool,
            &format!("SELECT done FROM activity WHERE id = '{exercises}'")
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            &format!(
                "SELECT COUNT(*) FROM activity WHERE id = 'old-a2' AND block_id = '{class}'
             AND course_id = '{course}' AND deleted = 0"
            )
        )
        .await,
        1
    );

    // The old rows are retired: deleted, giving up their unique values, and
    // newer (so the cloud and other computers drop them too).
    assert_eq!(
        count(&pool, "SELECT COUNT(*) FROM class_block WHERE id = 'old-b1' AND deleted = 1 AND ical_uid IS NULL").await,
        1
    );
    assert_eq!(
        count(&pool, "SELECT COUNT(*) FROM calendar_source WHERE id = 'old-f1' AND deleted = 1 AND url = 'replaced:old-f1'").await,
        1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*) FROM course WHERE id = 'old-c1' AND deleted = 1 AND code IS NULL"
        )
        .await,
        1
    );

    // The copies keep their own updated_at, so the later change still wins.
    assert_eq!(
        sqlx::query_scalar::<_, String>(&format!(
            "SELECT updated_at FROM activity WHERE id = '{exercises}'"
        ))
        .fetch_one(&pool)
        .await
        .unwrap(),
        "2099-11-10T16:00:00Z"
    );

    // Running it again changes nothing.
    assert_eq!(ids::make_ids_stable(&pool).await.unwrap(), 0);
}

#[tokio::test]
async fn things_made_here_get_stable_ids() {
    let pool = db::open_in_memory().await.unwrap();
    let source = db::add_timeedit_source(&pool, "https://example.test/te.ics")
        .await
        .unwrap();
    assert_eq!(source, stable_id("feed", "https://example.test/te.ics"));
    db::save_feed(&pool, &source, &timeedit::parse(SAMPLE).unwrap())
        .await
        .unwrap();
    let ids: Vec<(String, String)> = sqlx::query_as("SELECT id, ical_uid FROM class_block")
        .fetch_all(&pool)
        .await
        .unwrap();
    for (id, uid) in ids {
        assert_eq!(id, stable_id("class", &uid));
    }
    // Nothing to convert in a database made with stable ids.
    assert_eq!(ids::make_ids_stable(&pool).await.unwrap(), 0);
}

#[tokio::test]
async fn adding_a_removed_template_brings_its_activities_back() {
    let pool = db::open_in_memory().await.unwrap();
    let source = db::add_timeedit_source(&pool, "https://example.test/te.ics")
        .await
        .unwrap();
    db::save_feed(&pool, &source, &timeedit::parse(SAMPLE).unwrap())
        .await
        .unwrap();
    let course = stable_id("course", "E702010A");

    let made = activity::add_template(&pool, &course, None, "Review")
        .await
        .unwrap();
    assert!(made > 0);
    // The same template again: nothing new.
    assert_eq!(
        activity::add_template(&pool, &course, None, "Review")
            .await
            .unwrap(),
        0
    );

    let template = stable_id("template", &format!("{course}::Review"));
    activity::remove_template(&pool, &template).await.unwrap();
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*) FROM activity WHERE title = 'Review' AND deleted = 0"
        )
        .await,
        0
    );
    // Back, with the same activities (not new copies).
    assert_eq!(
        activity::add_template(&pool, &course, None, "Review")
            .await
            .unwrap(),
        made
    );
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*) FROM activity WHERE title = 'Review'"
        )
        .await,
        made as i64
    );
}

#[tokio::test]
async fn adding_a_removed_app_or_rule_brings_it_back() {
    let pool = db::open_in_memory().await.unwrap();
    let profile = block::add_profile(&pool, "Strict").await.unwrap();
    let discord = InstalledApp {
        id: "discord".to_string(),
        name: "Discord".to_string(),
        exec_names: vec!["discord".to_string()],
        flatpak_id: None,
    };
    let first = block::add_app(&pool, &profile, &discord).await.unwrap();
    block::remove_app(&pool, &first).await.unwrap();
    assert_eq!(
        block::add_app(&pool, &profile, &discord).await.unwrap(),
        first
    );
    assert_eq!(block::apps_of(&pool, &profile).await.unwrap().len(), 1);

    let site = block::add_site(&pool, &profile, "youtube.com")
        .await
        .unwrap();
    block::remove_site(&pool, &site).await.unwrap();
    assert_eq!(
        block::add_site(&pool, &profile, "https://www.YouTube.com/")
            .await
            .unwrap(),
        site
    );

    db::add_title_rule(&pool, "zelfstandig werk").await.unwrap();
    let rule = db::filter_rules(&pool).await.unwrap().remove(0).id;
    db::remove_rule(&pool, &rule).await.unwrap();
    db::add_title_rule(&pool, "Zelfstandig werk").await.unwrap();
    let rules = db::filter_rules(&pool).await.unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].id, rule);
}

/// Two daemons (two computers) both start the same session: one start line.
#[tokio::test]
async fn a_session_starts_once_in_the_log() {
    let pool = db::open_in_memory().await.unwrap();
    let now = Utc::now();
    let id = session::plan(
        &pool,
        &SessionDetails::default(),
        now + Duration::minutes(1),
        now + Duration::hours(1),
        now,
    )
    .await
    .unwrap();
    session::start(&pool, &id, now + Duration::minutes(1), None)
        .await
        .unwrap();
    // What the other computer's daemon wrote arrives through the sync with
    // the same id: written again here, it's still one line.
    let start = stable_id("event", &format!("{id}:start"));
    exec(
        &pool,
        &format!(
            "INSERT OR IGNORE INTO session_event (id, session_id, kind, at, updated_at)
         VALUES ('{start}', '{id}', 'start', '2099-01-01T00:00:00Z', '2099-01-01T00:00:00Z')"
        ),
    )
    .await;
    assert_eq!(
        count(
            &pool,
            &format!(
                "SELECT COUNT(*) FROM session_event WHERE session_id = '{id}' AND kind = 'start'"
            )
        )
        .await,
        1
    );
}

/// A renamed profile moves to the id of its new name; a new profile with the
/// old name then takes the old id back. Both stay.
#[tokio::test]
async fn a_new_profile_can_have_a_renamed_ones_old_name() {
    let pool = db::open_in_memory().await.unwrap();
    let strict = block::add_profile(&pool, "Strict").await.unwrap();
    ids::make_ids_stable(&pool).await.unwrap();
    block::rename_profile(&pool, &stable_id("profile", "strict"), "Focus")
        .await
        .unwrap();
    ids::make_ids_stable(&pool).await.unwrap();
    block::add_profile(&pool, "Strict").await.unwrap();
    ids::make_ids_stable(&pool).await.unwrap();

    let mut names: Vec<String> = block::profiles(&pool)
        .await
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();
    names.sort();
    assert_eq!(names, ["Focus", "Strict"]);
    assert_ne!(
        strict,
        stable_id("profile", "strict"),
        "made with a random id"
    );
    assert_eq!(ids::make_ids_stable(&pool).await.unwrap(), 0);
}
