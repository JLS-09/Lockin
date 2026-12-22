//! Ids that every computer works out the same way (phase 5, step 5).
//!
//! Most rows get a random id (`new_id`). But some things are made by each
//! computer on its own: a class from the TimeEdit feed, its course, the
//! template activity on it, the start of a study session that two daemons
//! both run. With random ids, two computers would hold the same class twice,
//! under two ids, and the sync couldn't tell they're one class.
//!
//! So those rows get an id worked out from what they are (`stable_id`): a
//! class from its iCal UID, a course from its code, and so on. Two computers
//! then make the same id, and the sync merges them like any other row (the
//! later change wins).
//!
//! Databases from before this had random ids for these rows. `make_ids_stable`
//! converts them once, before the first sync after the update: each row moves
//! to its stable id (the rows pointing at it move along), and the old row is
//! retired (soft-deleted, so other computers drop it too). Rows that turn out
//! to be the same thing (the same course twice) become one.

use anyhow::Result;
use sqlx::SqlitePool;

use crate::now_text;

/// The namespace of Lockin's stable ids (a fixed, random UUID).
const NAMESPACE: uuid::Uuid = uuid::Uuid::from_u128(0x6c6f636b_696e_4f00_9a1d_5f3c2e8b7a10);

/// The id of the `kind` of thing with this `key`, the same on every computer:
/// e.g. `stable_id("class", ical_uid)`. A UUID (version 5), like other ids.
pub fn stable_id(kind: &str, key: &str) -> String {
    uuid::Uuid::new_v5(&NAMESPACE, format!("{kind}:{key}").as_bytes()).to_string()
}

/// One kind of row that gets a stable id, for `make_ids_stable`.
struct Stable {
    table: &'static str,
    /// The `kind` for `stable_id`.
    kind: &'static str,
    /// SQL for the key, from the row's columns; rows where it's NULL are left alone.
    key: &'static str,
    /// Which row keeps the id when there are several of one thing: the first.
    order: &'static str,
    /// The rows pointing at this table: (table, column).
    children: &'static [(&'static str, &'static str)],
    /// A UNIQUE column (or the first column of a UNIQUE pair) the retired row
    /// must give up, and the SQL for what it gets instead. The copy keeps the
    /// original value.
    unique: Option<(&'static str, &'static str)>,
}

/// Parents before the rows whose key uses their id (an activity's key uses its
/// template's and class's ids).
const STABLE: &[Stable] = &[
    Stable {
        table: "course",
        kind: "course",
        key: "code",
        order: "deleted, updated_at DESC",
        children: &[
            ("class_block", "course_id"),
            ("activity", "course_id"),
            ("activity_template", "course_id"),
            ("deadline", "course_id"),
            ("session_series", "course_id"),
            ("study_session", "course_id"),
        ],
        unique: Some(("code", "NULL")),
    },
    Stable {
        table: "calendar_source",
        kind: "feed",
        // Not a link that arrived encrypted (its id is stable already), nor a retired one.
        key: "CASE WHEN url LIKE 'enc1:%' OR url LIKE 'replaced:%' THEN NULL ELSE url END",
        order: "deleted, updated_at DESC",
        children: &[
            ("class_block", "source_id"),
            ("deadline", "source_id"),
            ("filter_rule", "source_id"),
        ],
        unique: Some(("url", "'replaced:' || id")),
    },
    Stable {
        table: "block_profile",
        kind: "profile",
        key: "lower(name)",
        order: "deleted, updated_at DESC",
        children: &[
            ("block_app", "profile_id"),
            ("block_site", "profile_id"),
            ("session_series", "profile_id"),
            ("study_session", "profile_id"),
        ],
        unique: None,
    },
    Stable {
        table: "activity_template",
        kind: "template",
        key: "course_id || ':' || COALESCE(kind, '') || ':' || title",
        order: "deleted, updated_at DESC",
        children: &[("activity", "template_id")],
        unique: None,
    },
    Stable {
        table: "class_block",
        kind: "class",
        key: "ical_uid",
        order: "deleted, updated_at DESC",
        children: &[("activity", "block_id")],
        unique: Some(("ical_uid", "NULL")),
    },
    Stable {
        table: "deadline",
        kind: "deadline",
        key: "ical_uid",
        order: "deleted, updated_at DESC",
        children: &[],
        unique: Some(("ical_uid", "NULL")),
    },
    Stable {
        table: "filter_rule",
        kind: "rule",
        key: "COALESCE(source_id, '') || ':' || field || ':' || lower(pattern)",
        order: "deleted, updated_at DESC",
        children: &[],
        unique: None,
    },
    Stable {
        table: "block_app",
        kind: "app",
        key: "profile_id || ':' || app_id",
        order: "deleted, updated_at DESC",
        children: &[],
        unique: None,
    },
    Stable {
        table: "block_site",
        kind: "site",
        key: "profile_id || ':' || domain",
        order: "deleted, updated_at DESC",
        children: &[],
        unique: None,
    },
    Stable {
        table: "activity",
        kind: "activity",
        // Only activities made by a template; NULL (left alone) for the rest.
        key: "template_id || ':' || block_id",
        // A done one keeps the id over an open copy.
        order: "deleted, done DESC, updated_at DESC",
        children: &[],
        // UNIQUE (template_id, block_id): the retired copy stops being a template's.
        unique: Some(("template_id", "NULL")),
    },
    Stable {
        table: "session_event",
        kind: "event",
        key: "CASE WHEN kind IN ('start', 'end', 'emergency') THEN session_id || ':' || kind END",
        order: "deleted, at",
        children: &[],
        unique: None,
    },
    Stable {
        table: "points_ledger",
        kind: "points",
        // Not the study lines: every computer writes its own (points.rs).
        key: "CASE WHEN reason != 'study' THEN session_id || ':' || reason END",
        order: "deleted, at",
        children: &[],
        unique: None,
    },
    Stable {
        table: "owned_item",
        kind: "owned",
        key: "item_id",
        order: "deleted, updated_at DESC",
        children: &[],
        unique: None,
    },
];

/// Give every row that should have a stable id its stable id (see the top of
/// this file). Safe to run again: rows that have it already are left alone.
/// Returns how many rows moved or were merged.
pub async fn make_ids_stable(pool: &SqlitePool) -> Result<u32> {
    let mut changed = 0;
    let now = now_text();
    let mut transaction = pool.begin().await?;
    for stable in STABLE {
        let table = stable.table;
        let sql = format!(
            "SELECT id, {key}, deleted FROM {table} WHERE {key} IS NOT NULL ORDER BY {order}",
            key = stable.key,
            order = stable.order
        );
        let rows: Vec<(String, String, bool)> =
            sqlx::query_as(&sql).fetch_all(&mut *transaction).await?;
        let columns: Vec<String> =
            sqlx::query_scalar("SELECT name FROM pragma_table_info(?) ORDER BY cid")
                .bind(table)
                .fetch_all(&mut *transaction)
                .await?;

        for (id, key, deleted) in rows {
            let wanted = stable_id(stable.kind, &key);
            if id == wanted {
                continue;
            }
            // The row at the stable id, if there is one: (deleted, updated_at).
            let holder: Option<(bool, String)> = sqlx::query_as(&format!(
                "SELECT deleted, updated_at FROM {table} WHERE id = ?"
            ))
            .bind(&wanted)
            .fetch_optional(&mut *transaction)
            .await?;
            let taken = holder.is_some();
            // A live row whose stable id belongs to a retired one (e.g. a new
            // profile with the name a renamed one had): it takes that row over.
            let revive = !deleted && holder.as_ref().is_some_and(|(gone, _)| *gone);

            // A deleted copy of something that has its stable row already (a row
            // retired before): only make sure nothing points at it any more.
            if taken && deleted {
                for (child, column) in stable.children {
                    sqlx::query(&format!(
                        "UPDATE {child} SET {column} = ? WHERE {column} = ?"
                    ))
                    .bind(&wanted)
                    .bind(&id)
                    .execute(&mut *transaction)
                    .await?;
                }
                continue;
            }

            // The old row gives up its unique value first, so the copy can have it.
            let mut unique_value: Option<String> = None;
            if let Some((column, instead)) = stable.unique {
                unique_value =
                    sqlx::query_scalar(&format!("SELECT {column} FROM {table} WHERE id = ?"))
                        .bind(&id)
                        .fetch_one(&mut *transaction)
                        .await?;
                sqlx::query(&format!(
                    "UPDATE {table} SET {column} = {instead} WHERE id = ?"
                ))
                .bind(&id)
                .execute(&mut *transaction)
                .await?;
            }
            if !taken || revive {
                // A copy under the stable id, with the same content and the same
                // updated_at (so the later change still wins between computers).
                // A unique column gets its value back: the old row just gave it up.
                let unique = stable.unique.map(|(column, _)| column);
                let mut values = Vec::new();
                let mut binds = Vec::new();
                for column in &columns {
                    if column == "id" {
                        values.push("?");
                        binds.push(Some(wanted.clone()));
                    } else if Some(column.as_str()) == unique {
                        values.push("?");
                        binds.push(unique_value.clone());
                    } else {
                        values.push(column.as_str());
                    }
                }
                if revive {
                    // Into the retired row: all its columns from this one, and a
                    // time later than its retirement, so this version wins.
                    let sql = format!(
                        "UPDATE {table} SET ({}) = (SELECT {} FROM {table} WHERE id = ?)
                         WHERE id = ?",
                        columns.join(", "),
                        values.join(", ")
                    );
                    let mut copy = sqlx::query(&sql);
                    for value in binds {
                        copy = copy.bind(value);
                    }
                    copy.bind(&id)
                        .bind(&wanted)
                        .execute(&mut *transaction)
                        .await?;
                    let retired_at = holder.map(|(_, at)| at).unwrap_or_default();
                    sqlx::query(&format!(
                        "UPDATE {table} SET updated_at = MAX(?, ?, updated_at) WHERE id = ?"
                    ))
                    .bind(&now)
                    .bind(&retired_at)
                    .bind(&wanted)
                    .execute(&mut *transaction)
                    .await?;
                } else {
                    let sql = format!(
                        "INSERT INTO {table} ({}) SELECT {} FROM {table} WHERE id = ?",
                        columns.join(", "),
                        values.join(", ")
                    );
                    let mut copy = sqlx::query(&sql);
                    for value in binds {
                        copy = copy.bind(value);
                    }
                    copy.bind(&id).execute(&mut *transaction).await?;
                }
            }
            // Whatever pointed at the old row points at the stable one now.
            for (child, column) in stable.children {
                sqlx::query(&format!(
                    "UPDATE {child} SET {column} = ? WHERE {column} = ?"
                ))
                .bind(&wanted)
                .bind(&id)
                .execute(&mut *transaction)
                .await?;
            }
            // The old row is retired: deleted, and newer (now, or its own time
            // when that's later, as with a clock that's off), so the cloud and
            // other computers drop it too.
            sqlx::query(&format!(
                "UPDATE {table} SET deleted = 1, updated_at = MAX(?, updated_at) WHERE id = ?"
            ))
            .bind(&now)
            .bind(&id)
            .execute(&mut *transaction)
            .await?;
            changed += 1;
        }
    }
    transaction.commit().await?;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_thing_gets_the_same_id() {
        let a = stable_id("class", "sample-1@timeedit");
        assert_eq!(a, stable_id("class", "sample-1@timeedit"));
        assert_ne!(a, stable_id("class", "sample-2@timeedit"));
        assert_ne!(a, stable_id("deadline", "sample-1@timeedit"));
        assert_eq!(a.len(), 36, "a UUID like the other ids");
    }
}
