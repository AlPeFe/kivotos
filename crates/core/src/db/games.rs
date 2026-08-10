//! Game repository methods.

use anyhow::{Context, Result};
use rusqlite::OptionalExtension;
use time::OffsetDateTime;

use crate::db::fmt_ts;
use crate::db::parse_ts;
use crate::db::Database;
use crate::domain::Game;

fn row_to_game(row: &rusqlite::Row<'_>) -> rusqlite::Result<Game> {
    let added: String = row.get("discovered_at")?;
    let last_dl: Option<String> = row.get("last_downloaded_at")?;
    Ok(Game {
        id: row.get("id")?,
        source_id: row.get("source_id")?,
        relative_path: row.get("relative_path")?,
        file_name: row.get("file_name")?,
        display_title: row.get("display_title")?,
        extension: row.get("extension")?,
        size_bytes: row.get("size_bytes")?,
        platform_id: row.get("platform_id")?,
        platform_override: row.get("platform_override")?,
        last_downloaded_at: last_dl.and_then(|s| parse_ts(&s)),
        discovered_at: parse_ts(&added).unwrap_or_else(OffsetDateTime::now_utc),
    })
}

/// One row to be upserted by [`upsert_many`].
pub struct UpsertGame<'a> {
    pub relative_path: &'a str,
    pub file_name: &'a str,
    pub display_title: &'a str,
    pub extension: &'a str,
    pub size_bytes: i64,
    pub platform_id: i64,
}

/// Upsert a batch of games for a given source.
///
/// On conflict (`source_id`, `relative_path`), updates everything **except**
/// `last_downloaded_at` and `platform_override` (those are user-controlled
/// and must survive rescans).
pub fn upsert_many(db: &Database, source_id: i64, batch: &[UpsertGame<'_>]) -> Result<()> {
    let now = fmt_ts(OffsetDateTime::now_utc());
    db.with_conn(|conn| {
        let tx = conn.transaction()?;
        for g in batch {
            tx.execute(
                "INSERT INTO games
                   (source_id, relative_path, file_name, display_title,
                    extension, size_bytes, platform_id, discovered_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(source_id, relative_path) DO UPDATE SET
                   file_name       = excluded.file_name,
                   display_title   = excluded.display_title,
                   extension       = excluded.extension,
                   size_bytes      = excluded.size_bytes,
                   platform_id     = excluded.platform_id",
                rusqlite::params![
                    source_id,
                    g.relative_path,
                    g.file_name,
                    g.display_title,
                    g.extension,
                    g.size_bytes,
                    g.platform_id,
                    now,
                ],
            )?;
        }
        tx.commit()?;
        Ok::<(), rusqlite::Error>(())
    })?;
    Ok(())
}

/// Delete games of a source whose `relative_path` is not in `keep`.
pub fn delete_missing(db: &Database, source_id: i64, keep: &[&str]) -> Result<usize> {
    let deleted = db.with_conn(|conn| {
        let tx = conn.transaction()?;
        // Build a virtual table of kept paths via parameter binding.
        let placeholders = keep
            .iter()
            .map(|_| "?")
            .collect::<Vec<_>>()
            .join(",");
        let sql = if keep.is_empty() {
            "DELETE FROM games WHERE source_id = ?1".to_string()
        } else {
            format!(
                "DELETE FROM games WHERE source_id = ?1 AND relative_path NOT IN ({placeholders})"
            )
        };

        let mut params: Vec<&dyn rusqlite::ToSql> = Vec::with_capacity(1 + keep.len());
        params.push(&source_id);
        for s in keep {
            params.push(s);
        }

        let n = tx.execute(&sql, rusqlite::params_from_iter(params.iter()))?;
        tx.commit()?;
        Ok::<usize, rusqlite::Error>(n)
    })?;
    Ok(deleted)
}

/// List games for a platform (effective platform) with pagination.
///
/// Page is 1-indexed. `q` is matched case-insensitively against
/// `display_title` when provided.
pub fn list_by_platform(
    db: &Database,
    platform_id: i64,
    q: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<Game>, i64)> {
    let offset = ((page.max(1) - 1) * page_size).max(0);
    db.with_conn(|conn| {
        let (where_clause, params): (_, Vec<Box<dyn rusqlite::ToSql>>) = match q {
            Some(q) if !q.trim().is_empty() => (
                "WHERE COALESCE(g.platform_override, g.platform_id) = ?1 \
                 AND LOWER(g.display_title) LIKE ?2",
                vec![
                    Box::new(platform_id) as Box<dyn rusqlite::ToSql>,
                    Box::new(format!("%{}%", q.trim().to_lowercase())),
                ],
            ),
            _ => (
                "WHERE COALESCE(g.platform_override, g.platform_id) = ?1",
                vec![Box::new(platform_id) as Box<dyn rusqlite::ToSql>],
            ),
        };
        run_list_query(conn, where_clause, params, page_size, offset)
    })
}

/// List games across **all** platforms with optional title search.
pub fn list_all(
    db: &Database,
    q: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<Game>, i64)> {
    let offset = ((page.max(1) - 1) * page_size).max(0);
    db.with_conn(|conn| {
        let (where_clause, params): (_, Vec<Box<dyn rusqlite::ToSql>>) = match q {
            Some(q) if !q.trim().is_empty() => (
                "WHERE LOWER(g.display_title) LIKE ?1",
                vec![
                    Box::new(format!("%{}%", q.trim().to_lowercase()))
                        as Box<dyn rusqlite::ToSql>,
                ],
            ),
            _ => ("", vec![]),
        };
        run_list_query(conn, where_clause, params, page_size, offset)
    })
}

/// Build the SQL fragment for "display title matches any of these LIKE
/// patterns" plus a parameter vector. Patterns are matched case-insensitively
/// via `LOWER(display_title)`. Returns `(clause, params)`; the clause includes
/// the leading `WHERE ` when non-empty.
fn title_pattern_clause(
    patterns: &[&str],
    q: Option<&str>,
) -> (String, Vec<Box<dyn rusqlite::ToSql>>) {
    let mut out = String::from("WHERE (");
    let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::with_capacity(patterns.len() + 1);
    for (i, pat) in patterns.iter().enumerate() {
        if i > 0 {
            out.push_str(" OR ");
        }
        out.push_str(&format!("LOWER(g.display_title) LIKE ?{}", i + 1));
        params.push(Box::new(pat.to_string()) as Box<dyn rusqlite::ToSql>);
    }
    out.push(')');
    if let Some(q) = q {
        if !q.trim().is_empty() {
            out.push_str(&format!(
                " AND LOWER(g.display_title) LIKE ?{}",
                params.len() + 1
            ));
            params.push(Box::new(format!("%{}%", q.trim().to_lowercase())));
        }
    }
    (out, params)
}

/// Count games whose title matches any of the given `LIKE` patterns.
/// Used to populate virtual collection shelves (e.g. Pokémon).
pub fn count_by_title_patterns(db: &Database, patterns: &[&str]) -> Result<i64> {
    if patterns.is_empty() {
        return Ok(0);
    }
    let (where_clause, params) = title_pattern_clause(patterns, None);
    db.with_conn(|conn| {
        let sql = format!("SELECT COUNT(*) FROM games g {where_clause}");
        let total: i64 = conn.query_row(
            &sql,
            rusqlite::params_from_iter(params.iter()),
            |row| row.get(0),
        )?;
        Ok::<i64, rusqlite::Error>(total)
    })
    .map_err(Into::into)
}

/// List games whose title matches any of the given `LIKE` patterns
/// (a virtual collection such as Pokémon), with pagination and an optional
/// extra title search scoped to that collection.
pub fn list_by_title_patterns(
    db: &Database,
    patterns: &[&str],
    q: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<Game>, i64)> {
    if patterns.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let offset = ((page.max(1) - 1) * page_size).max(0);
    db.with_conn(|conn| {
        let (where_clause, params) = title_pattern_clause(patterns, q);
        run_list_query(conn, &where_clause, params, page_size, offset)
    })
}

fn run_list_query(
    conn: &mut Connection,
    where_clause: &str,
    params: Vec<Box<dyn rusqlite::ToSql>>,
    page_size: i64,
    offset: i64,
) -> Result<(Vec<Game>, i64)> {
    let count_sql = format!("SELECT COUNT(*) FROM games g {where_clause}");
    let total: i64 = conn
        .query_row(&count_sql, rusqlite::params_from_iter(params.iter()), |row| {
            row.get(0)
        })
        .context("count games")?;

    let mut list_params: Vec<Box<dyn rusqlite::ToSql>> = params;
    list_params.push(Box::new(page_size));
    list_params.push(Box::new(offset));
    let list_sql = format!(
        "SELECT g.id, g.source_id, g.relative_path, g.file_name,
                g.display_title, g.extension, g.size_bytes, g.platform_id,
                g.platform_override, g.last_downloaded_at, g.discovered_at
         FROM games g
         {where_clause}
         ORDER BY g.display_title COLLATE NOCASE
         LIMIT ?{} OFFSET ?{}",
        list_params.len() - 1,
        list_params.len()
    );

    let mut stmt = conn.prepare(&list_sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(list_params.iter()), row_to_game)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok((out, total))
}

use rusqlite::Connection;

/// Look up a single game by id.
pub fn get(db: &Database, id: i64) -> Result<Option<Game>> {
    let row = db.with_conn(|conn| {
        conn.query_row(
            "SELECT id, source_id, relative_path, file_name, display_title,
                    extension, size_bytes, platform_id, platform_override,
                    last_downloaded_at, discovered_at
             FROM games WHERE id = ?1",
            rusqlite::params![id],
            row_to_game,
        )
        .optional()
    })?;
    Ok(row)
}

/// Set or clear (`None`) the manual platform override for a game.
pub fn set_platform_override(db: &Database, id: i64, platform_id: Option<i64>) -> Result<()> {
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE games SET platform_override = ?1 WHERE id = ?2",
            rusqlite::params![platform_id, id],
        )?;
        Ok::<(), rusqlite::Error>(())
    })?;
    Ok(())
}

/// Mark a game as downloaded now.
pub fn touch_downloaded(db: &Database, id: i64) -> Result<()> {
    let now = fmt_ts(OffsetDateTime::now_utc());
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE games SET last_downloaded_at = ?1 WHERE id = ?2",
            rusqlite::params![now, id],
        )?;
        Ok::<(), rusqlite::Error>(())
    })?;
    Ok(())
}
