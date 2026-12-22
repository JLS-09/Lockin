//! Tests for the shop: buying, using, and unlocking the Evergreen theme.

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
    let pool = with_points(700).await;
    shop::buy(&pool, "paper", now()).await.unwrap();
    assert_eq!(points::balance(&pool).await.unwrap(), 400);
    let paper = item(&pool, "paper").await;
    assert!(paper.owned && !paper.active);

    // Not twice, not without enough points, and not what isn't for sale.
    assert!(shop::buy(&pool, "paper", now()).await.is_err());
    let error = shop::buy(&pool, "retro", now()).await.unwrap_err();
    assert!(error.to_string().contains("50 more"));
    assert!(shop::buy(&pool, "evergreen", now()).await.is_err());
    assert!(shop::buy(&pool, "dark", now()).await.is_err());
    assert!(shop::buy(&pool, "nothing", now()).await.is_err());
    assert_eq!(points::balance(&pool).await.unwrap(), 400);
    assert!(!item(&pool, "retro").await.owned);
}

#[tokio::test]
async fn exactly_enough_is_enough() {
    let pool = with_points(300).await;
    shop::buy(&pool, "paper", now()).await.unwrap();
    assert_eq!(points::balance(&pool).await.unwrap(), 0);
    // A penalty takes you below zero, but never takes the item.
    points::add(&pool, -50, "test", None, now()).await.unwrap();
    assert!(item(&pool, "paper").await.owned);
}

#[tokio::test]
async fn one_theme_is_in_use() {
    let pool = with_points(2000).await;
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
async fn the_last_choice_of_two_computers_wins() {
    let pool = with_points(2000).await;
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
