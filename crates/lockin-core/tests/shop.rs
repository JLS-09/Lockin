//! Tests for the shop: buying, using, and what you unlock.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use lockin_core::db::{self, Pool};
use lockin_core::i18n::{Language, Texts};
use lockin_core::model::ShopItem;
use lockin_core::{activity, points, session, shop};

/// Noon on a day in 2099 or 2100.
fn noon(year: i32, month: u32, day: u32) -> DateTime<Utc> {
    session::local_time(
        NaiveDate::from_ymd_opt(year, month, day).unwrap(),
        NaiveTime::from_hms_opt(12, 0, 0).unwrap(),
    )
    .unwrap()
}

fn now() -> DateTime<Utc> {
    noon(2099, 11, 4)
}

async fn with_points(amount: i64) -> Pool {
    let pool = db::open_in_memory().await.unwrap();
    points::add(&pool, amount, "test", None, now())
        .await
        .unwrap();
    pool
}

async fn item(pool: &Pool, id: &str) -> ShopItem {
    let status = shop::status(pool, now()).await.unwrap();
    status.items.into_iter().find(|x| x.item.id == id).unwrap()
}

#[test]
fn every_item_makes_sense() {
    let catalog = shop::catalog().unwrap();
    for item in &catalog {
        // Either for sale, or got in another way.
        assert_eq!(item.price > 0, item.unlock.is_none(), "{}", item.id);
        // Every kind has something in use from the start.
        assert!(
            catalog
                .iter()
                .any(|x| x.kind == item.kind && x.unlock.as_deref() == Some("start")),
            "nothing to start with for {}",
            item.kind
        );
        for language in [Language::En, Language::Nl] {
            for what in ["name", "desc"] {
                let key = format!("shop.item.{}.{what}", item.id);
                assert_ne!(Texts::new(language).t(&key, &[]), key, "no text for {key}");
            }
        }
        let same = catalog.iter().filter(|other| other.id == item.id).count();
        assert_eq!(same, 1, "{} is there twice", item.id);
    }
}

#[tokio::test]
async fn you_start_with_the_dark_theme() {
    let pool = with_points(0).await;
    let dark = item(&pool, "dark").await;
    assert!(dark.owned && dark.active);
    assert!(!item(&pool, "paper").await.owned);
}

#[tokio::test]
async fn buying_costs_points_once() {
    let pool = with_points(1400).await;
    shop::buy(&pool, "paper", now()).await.unwrap();
    assert_eq!(points::balance(&pool).await.unwrap(), 800);
    let paper = item(&pool, "paper").await;
    assert!(paper.owned && !paper.active);

    // Not twice, not without enough points, and not what isn't for sale.
    assert!(shop::buy(&pool, "paper", now()).await.is_err());
    let error = shop::buy(&pool, "retro", now()).await.unwrap_err();
    assert!(error.to_string().contains("100 more"));
    assert!(shop::buy(&pool, "evergreen", now()).await.is_err());
    assert!(shop::buy(&pool, "dark", now()).await.is_err());
    assert!(shop::buy(&pool, "nothing", now()).await.is_err());
    assert_eq!(points::balance(&pool).await.unwrap(), 800);
    assert!(!item(&pool, "retro").await.owned);
}

#[tokio::test]
async fn exactly_enough_is_enough() {
    let pool = with_points(600).await;
    shop::buy(&pool, "paper", now()).await.unwrap();
    assert_eq!(points::balance(&pool).await.unwrap(), 0);
    // A penalty takes you below zero, but never takes the item.
    points::add(&pool, -50, "test", None, now()).await.unwrap();
    assert!(item(&pool, "paper").await.owned);
}

#[tokio::test]
async fn one_theme_is_in_use() {
    let pool = with_points(4000).await;
    assert!(shop::use_item(&pool, "paper").await.is_err());
    shop::buy(&pool, "paper", now()).await.unwrap();
    shop::buy(&pool, "retro", now()).await.unwrap();
    shop::use_item(&pool, "paper").await.unwrap();
    shop::use_item(&pool, "retro").await.unwrap();
    assert!(item(&pool, "retro").await.active);
    assert!(!item(&pool, "paper").await.active);
    assert!(!item(&pool, "dark").await.active);
    shop::use_item(&pool, "dark").await.unwrap();
    assert!(item(&pool, "dark").await.active);
    assert!(!item(&pool, "retro").await.active);
}

#[tokio::test]
async fn each_kind_has_its_own_choice() {
    let pool = with_points(4000).await;
    shop::buy(&pool, "paper", now()).await.unwrap();
    shop::buy(&pool, "otter", now()).await.unwrap();
    shop::buy(&pool, "beanie", now()).await.unwrap();
    for id in ["paper", "otter", "beanie"] {
        shop::use_item(&pool, id).await.unwrap();
    }
    for id in ["paper", "otter", "beanie", "coat-orange"] {
        assert!(item(&pool, id).await.active, "{id}");
    }
    assert!(!item(&pool, "no-pet").await.active);
}

#[tokio::test]
async fn confetti_and_pixel_corners_go_together() {
    let pool = with_points(1200).await;
    for id in ["confetti", "pixel"] {
        shop::buy(&pool, id, now()).await.unwrap();
        shop::use_item(&pool, id).await.unwrap();
    }
    assert!(item(&pool, "confetti").await.active);
    assert!(item(&pool, "pixel").await.active);
    assert!(!item(&pool, "round").await.active);
}

#[tokio::test]
async fn free_things_can_be_chosen_too() {
    let pool = with_points(400).await;
    // You start without a pet. The cat costs points, its coats don't.
    assert!(item(&pool, "no-pet").await.active);
    assert!(shop::use_item(&pool, "cat").await.is_err());
    shop::buy(&pool, "cat", now()).await.unwrap();
    shop::use_item(&pool, "cat").await.unwrap();
    assert!(item(&pool, "cat").await.active);
    assert!(!item(&pool, "no-pet").await.active);
    shop::use_item(&pool, "coat-black").await.unwrap();
    assert!(item(&pool, "coat-black").await.active);
    assert!(!item(&pool, "coat-orange").await.active);
    // And back to what you started with.
    shop::use_item(&pool, "no-pet").await.unwrap();
    shop::use_item(&pool, "coat-orange").await.unwrap();
    assert!(item(&pool, "no-pet").await.active);
    assert!(!item(&pool, "cat").await.active);
    assert!(item(&pool, "coat-orange").await.active);
    assert_eq!(points::balance(&pool).await.unwrap(), 0);
}

/// Completed sessions of an hour on this many days in a row, from 1 Oct 2099.
async fn study_days(pool: &Pool, days: i64) {
    for day in 0..days {
        let start = noon(2099, 10, 1) + Duration::days(day);
        let end = start + Duration::hours(1);
        let id = session::plan(
            pool,
            &Default::default(),
            start,
            end,
            start - Duration::hours(1),
        )
        .await
        .unwrap();
        session::start(pool, &id, start, None).await.unwrap();
        session::finish(pool, &id, end).await.unwrap();
        points::add(pool, 60, points::REASON_STUDY, Some(&id), end)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn a_streak_of_thirty_days_unlocks_the_owl() {
    let pool = db::open_in_memory().await.unwrap();
    study_days(&pool, 29).await;
    assert!(!item(&pool, "owl").await.owned);
    let pool = db::open_in_memory().await.unwrap();
    study_days(&pool, 30).await;
    assert!(item(&pool, "owl").await.owned);
}

#[tokio::test]
async fn the_last_choice_of_two_computers_wins() {
    let pool = with_points(4000).await;
    shop::buy(&pool, "paper", now()).await.unwrap();
    shop::buy(&pool, "retro", now()).await.unwrap();
    // The sync brought a choice from another computer next to the one made here.
    sqlx::query(
        "UPDATE owned_item SET active = 1,
           updated_at = CASE item_id WHEN 'paper' THEN '2099-02-01T00:00:00Z'
                                     ELSE '2099-01-01T00:00:00Z' END",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert!(item(&pool, "paper").await.active);
    assert!(!item(&pool, "retro").await.active);
}

/// A course with a class and one activity in each of these weeks from Mon 2
/// Nov 2099 on. Returns the activities.
async fn semester(pool: &Pool, weeks: i64) -> Vec<String> {
    sqlx::query(
        "INSERT INTO course (id, name, code, updated_at)
         VALUES ('c1', 'Databanken', 'E1', '2099-11-01T00:00:00Z')",
    )
    .execute(pool)
    .await
    .unwrap();
    let mut activities = Vec::new();
    for week in 0..weeks {
        let start = noon(2099, 11, 3) + Duration::days(7 * week);
        let id = format!("b{week}");
        sqlx::query(
            "INSERT INTO class_block (id, course_id, title, start_at, end_at, updated_at)
             VALUES (?, 'c1', 'Les', ?, ?, '2099-11-01T00:00:00Z')",
        )
        .bind(&id)
        .bind(start.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
        .bind((start + Duration::hours(1)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
        .execute(pool)
        .await
        .unwrap();
        activities.push(activity::add_to_block(pool, &id, "Review").await.unwrap());
    }
    activities
}

#[tokio::test]
async fn a_fully_green_semester_unlocks_evergreen() {
    let pool = with_points(0).await;
    let activities = semester(&pool, 8).await;
    let after = noon(2100, 1, 20);
    for id in &activities[1..] {
        activity::set_done(&pool, id, true).await.unwrap();
    }
    assert!(!shop::green_semester(&pool, after).await.unwrap());
    activity::set_done(&pool, &activities[0], true)
        .await
        .unwrap();
    // Not while there are still classes to come.
    assert!(
        !shop::green_semester(&pool, noon(2099, 12, 10))
            .await
            .unwrap()
    );
    assert!(shop::green_semester(&pool, after).await.unwrap());

    shop::status(&pool, after).await.unwrap();
    assert!(item(&pool, "evergreen").await.owned);
    // Yours to keep, whatever happens to the semester later.
    activity::set_done(&pool, &activities[0], false)
        .await
        .unwrap();
    assert!(item(&pool, "evergreen").await.owned);
    assert_eq!(points::balance(&pool).await.unwrap(), 0);
}

#[tokio::test]
async fn a_few_weeks_or_empty_weeks_are_no_green_semester() {
    let pool = with_points(0).await;
    for id in semester(&pool, 5).await {
        activity::set_done(&pool, &id, true).await.unwrap();
    }
    assert!(
        !shop::green_semester(&pool, noon(2100, 1, 20))
            .await
            .unwrap()
    );

    let pool = with_points(0).await;
    let activities = semester(&pool, 8).await;
    for id in &activities[1..] {
        activity::set_done(&pool, id, true).await.unwrap();
    }
    // A week with a class but nothing to check off isn't green.
    activity::remove(&pool, &activities[0]).await.unwrap();
    assert!(
        !shop::green_semester(&pool, noon(2100, 1, 20))
            .await
            .unwrap()
    );
}
