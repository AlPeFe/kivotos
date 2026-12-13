//! Read-side platform repository methods.

use anyhow::Result;
use rusqlite::OptionalExtension;

use crate::db::Database;
use crate::domain::Platform;

/// List all platforms, sorted by display name. Does not include counts.
pub fn list(db: &Database) -> Result<Vec<Platform>> {
    let rows = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, key, display_name, color FROM platforms ORDER BY display_name",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Platform {
                id: row.get(0)?,
                key: row.get(1)?,
                display_name: row.get(2)?,
                color: row.get(3)?,
                game_count: None,
                mod_count: None,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })?;
    Ok(rows)
}

/// List platforms that have at least one indexed game or mod, along with
/// separate `game_count` and `mod_count`, sorted by display name.
pub fn list_with_counts(db: &Database) -> Result<Vec<Platform>> {
    let rows = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT p.id, p.key, p.display_name, p.color,
                    SUM(CASE WHEN COALESCE(g.item_kind_override, g.item_kind) = 'game' THEN 1 ELSE 0 END) AS n_games,
                    SUM(CASE WHEN COALESCE(g.item_kind_override, g.item_kind) = 'mod' THEN 1 ELSE 0 END) AS n_mods
             FROM platforms p
             JOIN games g ON COALESCE(g.platform_override, g.platform_id) = p.id
             GROUP BY p.id
             ORDER BY p.display_name",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Platform {
                id: row.get(0)?,
                key: row.get(1)?,
                display_name: row.get(2)?,
                color: row.get(3)?,
                game_count: Some(row.get(4)?),
                mod_count: Some(row.get(5)?),
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })?;
    Ok(rows)
}

/// Look up a platform id by its key string.
pub fn id_by_key(db: &Database, key: &str) -> Result<Option<i64>> {
    let row = db.with_conn(|conn| {
        conn.query_row(
            "SELECT id FROM platforms WHERE key = ?1",
            rusqlite::params![key],
            |row| row.get::<_, i64>(0),
        )
        .optional()
    })?;
    Ok(row)
}

/// Find a platform row by id.
pub fn get(db: &Database, id: i64) -> Result<Option<Platform>> {
    let row = db.with_conn(|conn| {
        conn.query_row(
            "SELECT id, key, display_name, color FROM platforms WHERE id = ?1",
            rusqlite::params![id],
            |row| {
                Ok(Platform {
                    id: row.get(0)?,
                    key: row.get(1)?,
                    display_name: row.get(2)?,
                    color: row.get(3)?,
                    game_count: None,
                    mod_count: None,
                })
            },
        )
        .optional()
    })?;
    Ok(row)
}
