//! The shop: spend points on cosmetic things. Never on breaks or unblocking.
//!
//! What's for sale is in `shop.json` (id, kind, price, or how it's unlocked).
//! Names and descriptions are in the translation files (`shop.item.<id>.name`),
//! and what a theme looks like is in the app's `themes.css`. What you own is in
//! `owned_item`, and what you paid is a line in the points ledger.
//!
//! You never lose what you own, also when a penalty takes you below zero.

use std::collections::{BTreeMap, HashMap};

use anyhow::{Result, bail};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use sqlx::sqlite::SqlitePool;

use crate::ids::stable_id;
use crate::model::{CatalogItem, ShopItem, ShopStatus};
use crate::{activity, now_text, points, session, stats, streak};

const CATALOG: &str = include_str!("../shop.json");

/// `unlock` in shop.json: yours from the start. The first one of its kind is in
/// use until you choose something else.
const UNLOCK_START: &str = "start";
/// `unlock` in shop.json: a semester in which every week of every course is green.
const UNLOCK_GREEN_SEMESTER: &str = "greenSemester";
/// `unlock` in shop.json: a streak of this many days, once.
const UNLOCK_STREAK: &str = "streak30";
const UNLOCK_STREAK_DAYS: i64 = 30;
/// A semester needs classes in at least this many weeks to count as fully
/// green, so a schedule that holds only a few weeks doesn't unlock anything.
const GREEN_SEMESTER_WEEKS: usize = 6;

/// Everything in the shop, in the order it's shown.
pub fn catalog() -> Result<Vec<CatalogItem>> {
    Ok(serde_json::from_str(CATALOG)?)
}

fn find(id: &str) -> Result<CatalogItem> {
    match catalog()?.into_iter().find(|item| item.id == id) {
        Some(item) => Ok(item),
        None => bail!("there's no {id} in the shop"),
    }
}

/// The shop as the app shows it: your points, and every item with whether you
/// own it and use it. Something you've just earned is unlocked first.
pub async fn status(pool: &SqlitePool, now: DateTime<Utc>) -> Result<ShopStatus> {
    unlock_earned(pool, now).await?;
    let owned = owned(pool).await?;
    let mut items: Vec<ShopItem> = catalog()?
        .into_iter()
        .map(|item| ShopItem {
            owned: item.unlock.as_deref() == Some(UNLOCK_START) || owned.contains_key(&item.id),
            active: owned.get(&item.id).copied().unwrap_or(false),
            item,
        })
        .collect();

    // Without a choice, the first one you have from the start is in use.
    let kinds: Vec<String> = items.iter().map(|x| x.item.kind.clone()).collect();
    for kind in kinds {
        if !items.iter().any(|x| x.item.kind == kind && x.active)
            && let Some(first) = items
                .iter_mut()
                .find(|x| x.item.kind == kind && x.item.unlock.as_deref() == Some(UNLOCK_START))
        {
            first.active = true;
        }
    }
    Ok(ShopStatus {
        balance: points::balance(pool).await?,
        items,
    })
}

/// Unlock what isn't for sale and you've earned by now. Yours from then on, also
/// when the streak ends or an activity is unchecked later.
async fn unlock_earned(pool: &SqlitePool, now: DateTime<Utc>) -> Result<()> {
    let owned = owned(pool).await?;
    for item in catalog()? {
        if owned.contains_key(&item.id) {
            continue;
        }
        let earned = match item.unlock.as_deref() {
            Some(UNLOCK_GREEN_SEMESTER) => green_semester(pool, now).await?,
            Some(UNLOCK_STREAK) => streak::streak(pool, now).await?.best >= UNLOCK_STREAK_DAYS,
            _ => false,
        };
        if earned {
            add_owned(pool, &item.id, now).await?;
        }
    }
    Ok(())
}

/// The items you own, with whether each is in use. When two computers chose
/// something else at the same time, both can be in use here: `ORDER BY` puts the
/// last choice at the end, and `use_item` tidies up at the next choice.
async fn owned(pool: &SqlitePool) -> Result<HashMap<String, bool>> {
    let rows: Vec<(String, bool)> = sqlx::query_as(
        "SELECT item_id, active FROM owned_item WHERE deleted = 0 ORDER BY updated_at, id",
    )
    .fetch_all(pool)
    .await?;
    let kinds: HashMap<String, String> = catalog()?
        .into_iter()
        .map(|item| (item.id, item.kind))
        .collect();
    let mut found = HashMap::new();
    let mut in_use: HashMap<String, String> = HashMap::new();
    for (id, active) in rows {
        if active && let Some(kind) = kinds.get(&id) {
            // A later choice of the same kind takes over.
            if let Some(before) = in_use.insert(kind.clone(), id.clone()) {
                found.insert(before, false);
            }
        }
        found.insert(id, active);
    }
    Ok(found)
}

async fn add_owned(pool: &SqlitePool, item_id: &str, now: DateTime<Utc>) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO owned_item (id, item_id, bought_at, updated_at)
         VALUES (?, ?, ?, ?)",
    )
    .bind(stable_id("owned", item_id))
    .bind(item_id)
    .bind(now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
    .bind(now_text())
    .execute(pool)
    .await?;
    Ok(())
}

/// Buy an item with your points.
pub async fn buy(pool: &SqlitePool, item_id: &str, now: DateTime<Utc>) -> Result<()> {
    let item = find(item_id)?;
    if item.unlock.is_some() {
        bail!("{item_id} isn't for sale");
    }
    if owned(pool).await?.contains_key(item_id) {
        bail!("you own this already");
    }

    // Paying and getting it happen together, or not at all.
    let mut transaction = pool.begin().await?;
    let at = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    // Both ids are the same on every computer: buying one thing on two
    // computers that are offline costs it once.
    sqlx::query(
        "INSERT OR IGNORE INTO points_ledger (id, at, points, reason, updated_at)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(stable_id("points", &format!("shop:{item_id}")))
    .bind(&at)
    .bind(-item.price)
    .bind(points::REASON_SHOP)
    .bind(now_text())
    .execute(&mut *transaction)
    .await?;
    sqlx::query("INSERT INTO owned_item (id, item_id, bought_at, updated_at) VALUES (?, ?, ?, ?)")
        .bind(stable_id("owned", item_id))
        .bind(item_id)
        .bind(&at)
        .bind(now_text())
        .execute(&mut *transaction)
        .await?;
    let left: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(points), 0) FROM points_counted")
        .fetch_one(&mut *transaction)
        .await?;
    if left < 0 {
        // Dropping the transaction takes both lines back.
        bail!("not enough points: {} more to go", -left);
    }
    transaction.commit().await?;
    Ok(())
}

/// Use an item you own, instead of the one of its kind in use now.
pub async fn use_item(pool: &SqlitePool, item_id: &str) -> Result<()> {
    let item = find(item_id)?;
    let from_the_start = item.unlock.as_deref() == Some(UNLOCK_START);
    if !from_the_start && !owned(pool).await?.contains_key(item_id) {
        bail!("you don't own this yet");
    }
    // The first one from the start needs no row: it's in use when nothing else
    // is. The others (a black coat) get theirs here, to remember the choice.
    let first = catalog()?
        .into_iter()
        .find(|x| x.kind == item.kind && x.unlock.as_deref() == Some(UNLOCK_START));
    if from_the_start && first.is_some_and(|first| first.id != item.id) {
        add_owned(pool, &item.id, Utc::now()).await?;
    }
    let mut transaction = pool.begin().await?;
    for other in catalog()? {
        if other.kind != item.kind {
            continue;
        }
        // Only rows that change (`updated_at` means "changed" for the sync).
        let active = other.id == item.id;
        sqlx::query(
            "UPDATE owned_item SET active = ?, updated_at = ? WHERE id = ? AND active != ?",
        )
        .bind(active)
        .bind(now_text())
        .bind(stable_id("owned", &other.id))
        .bind(active)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// True when a semester that's over was fully green, as on the Semester page:
/// every course has activities in every week it had classes, and all are done.
pub async fn green_semester(pool: &SqlitePool, now: DateTime<Utc>) -> Result<bool> {
    // The semester a week belongs to, judged by its Thursday like the Semester page.
    let semester = |week: &str| -> Result<NaiveDate> {
        Ok(session::semester_end(
            week.parse::<NaiveDate>()? + Duration::days(3),
        ))
    };
    let this_week = stats::monday_of(now.with_timezone(&chrono::Local).date_naive()).to_string();

    let mut progress = HashMap::new();
    for item in activity::progress(pool).await? {
        progress.insert((item.week, item.course_id), item.done == item.total);
    }
    // Per semester: its weeks with classes, and whether every cell is green.
    let mut semesters: BTreeMap<NaiveDate, (Vec<String>, bool)> = BTreeMap::new();
    for classes in activity::class_weeks(pool).await? {
        let (weeks, green) = semesters
            .entry(semester(&classes.week)?)
            .or_insert((Vec::new(), true));
        if !weeks.contains(&classes.week) {
            weeks.push(classes.week.clone());
        }
        let cell = progress.get(&(classes.week, classes.course_id));
        *green = *green && cell.copied().unwrap_or(false);
    }
    // Activities in a week without classes count too: an open one is a red cell.
    for ((week, _), done) in &progress {
        if let Some((_, green)) = semesters.get_mut(&semester(week)?) {
            *green = *green && *done;
        }
    }
    Ok(semesters.values().any(|(weeks, green)| {
        *green && weeks.len() >= GREEN_SEMESTER_WEEKS && weeks.iter().all(|week| *week < this_week)
    }))
}
