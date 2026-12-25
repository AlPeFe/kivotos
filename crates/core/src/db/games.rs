//! Game & mod repository methods.

use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};
use time::OffsetDateTime;

use crate::db::fmt_ts;
use crate::db::parse_ts;
use crate::db::Database;
use crate::domain::{Game, ItemKind};
use crate::mods;
use crate::platform::{ARCHIVE_UNKNOWN, CONSOLE_CD};

/// Filter for games vs mods queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KindFilter {
    #[default]
    GamesOnly,
    ModsOnly,
    All,
}

impl KindFilter {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "game" | "games" => Some(Self::GamesOnly),
            "mod" | "mods" => Some(Self::ModsOnly),
            "all" | "any" => Some(Self::All),
            _ => None,
        }
    }

    fn sql_predicate(self) -> Option<&'static str> {
        match self {
            KindFilter::GamesOnly => Some("COALESCE(g.item_kind_override, g.item_kind) = 'game'"),
            KindFilter::ModsOnly => Some("COALESCE(g.item_kind_override, g.item_kind) = 'mod'"),
            KindFilter::All => None,
        }
    }
}

const SELECT_GAME_COLS: &str = "g.id, g.source_id, g.relative_path, g.file_name,
                g.display_title, g.extension, g.size_bytes, g.platform_id,
                g.platform_override, g.last_downloaded_at, g.discovered_at,
                g.item_kind, g.item_kind_override, g.mod_type,
                g.parent_game_id, g.parent_game_locked";

fn row_to_game(row: &rusqlite::Row<'_>) -> rusqlite::Result<Game> {
    let added: String = row.get("discovered_at")?;
    let last_dl: Option<String> = row.get("last_downloaded_at")?;
    let kind_str: String = row.get("item_kind")?;
    let kind_override_str: Option<String> = row.get("item_kind_override")?;
    let locked: i64 = row.get("parent_game_locked")?;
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
        item_kind: ItemKind::parse(&kind_str).unwrap_or(ItemKind::Game),
        item_kind_override: kind_override_str.as_deref().and_then(ItemKind::parse),
        mod_type: row.get("mod_type")?,
        parent_game_id: row.get("parent_game_id")?,
        parent_game_locked: locked != 0,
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
    pub item_kind: ItemKind,
    pub mod_type: Option<&'a str>,
}

/// Upsert a batch of games/mods for a given source.
///
/// On conflict (`source_id`, `relative_path`), updates everything **except**
/// user-controlled fields (`last_downloaded_at`, `platform_override`,
/// `item_kind_override`, `parent_game_id`, `parent_game_locked`).
pub fn upsert_many(db: &Database, source_id: i64, batch: &[UpsertGame<'_>]) -> Result<()> {
    let now = fmt_ts(OffsetDateTime::now_utc());
    db.with_conn(|conn| {
        let tx = conn.transaction()?;
        for g in batch {
            tx.execute(
                "INSERT INTO games
                   (source_id, relative_path, file_name, display_title,
                    extension, size_bytes, platform_id, discovered_at,
                    item_kind, mod_type)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(source_id, relative_path) DO UPDATE SET
                   file_name       = excluded.file_name,
                   display_title   = excluded.display_title,
                   extension       = excluded.extension,
                   size_bytes      = excluded.size_bytes,
                   platform_id     = excluded.platform_id,
                   item_kind       = excluded.item_kind,
                   mod_type        = excluded.mod_type",
                rusqlite::params![
                    source_id,
                    g.relative_path,
                    g.file_name,
                    g.display_title,
                    g.extension,
                    g.size_bytes,
                    g.platform_id,
                    now,
                    g.item_kind.as_str(),
                    g.mod_type,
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
        let placeholders = keep.iter().map(|_| "?").collect::<Vec<_>>().join(",");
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

/// Unified filtered listing for games and/or mods.
pub fn list_filtered(
    db: &Database,
    platform_id: Option<i64>,
    kind: KindFilter,
    parent_game_id: Option<i64>,
    q: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<Game>, i64)> {
    let offset = ((page.max(1) - 1) * page_size).max(0);
    db.with_conn(|conn| {
        let mut clauses: Vec<String> = Vec::new();
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(pid) = platform_id {
            params.push(Box::new(pid));
            clauses.push(format!(
                "COALESCE(g.platform_override, g.platform_id) = ?{}",
                params.len()
            ));
        }
        if let Some(pred) = kind.sql_predicate() {
            clauses.push(pred.to_string());
        }
        if let Some(parent_id) = parent_game_id {
            params.push(Box::new(parent_id));
            clauses.push(format!("g.parent_game_id = ?{}", params.len()));
        }
        if let Some(q) = q {
            if !q.trim().is_empty() {
                params.push(Box::new(format!("%{}%", q.trim().to_lowercase())));
                clauses.push(format!(
                    "(LOWER(g.display_title) LIKE ?{0} OR LOWER(g.file_name) LIKE ?{0})",
                    params.len()
                ));
            }
        }

        let where_clause = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };

        run_list_query(conn, &where_clause, params, page_size, offset)
    })
}

/// List games for a platform (effective platform) with pagination.
pub fn list_by_platform(
    db: &Database,
    platform_id: i64,
    q: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<Game>, i64)> {
    list_filtered(
        db,
        Some(platform_id),
        KindFilter::GamesOnly,
        None,
        q,
        page,
        page_size,
    )
}

/// List items across **all** platforms with optional title search (all kinds).
pub fn list_all(
    db: &Database,
    q: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<Game>, i64)> {
    list_filtered(db, None, KindFilter::All, None, q, page, page_size)
}

/// Build the SQL fragment for "display title matches any of these LIKE
/// patterns" plus optional kind and search query filters.
fn title_pattern_clause(
    patterns: &[&str],
    kind: KindFilter,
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
    if let Some(pred) = kind.sql_predicate() {
        out.push_str(" AND ");
        out.push_str(pred);
    }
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

/// Count base games whose title matches any of the given `LIKE` patterns.
pub fn count_by_title_patterns(db: &Database, patterns: &[&str]) -> Result<i64> {
    if patterns.is_empty() {
        return Ok(0);
    }
    let (where_clause, params) = title_pattern_clause(patterns, KindFilter::GamesOnly, None);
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

/// List items whose title matches any of the given `LIKE` patterns
/// (a virtual collection such as Pokémon), filtered by `kind`.
pub fn list_by_title_patterns_filtered(
    db: &Database,
    patterns: &[&str],
    kind: KindFilter,
    q: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<Game>, i64)> {
    if patterns.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let offset = ((page.max(1) - 1) * page_size).max(0);
    db.with_conn(|conn| {
        let (where_clause, params) = title_pattern_clause(patterns, kind, q);
        run_list_query(conn, &where_clause, params, page_size, offset)
    })
}

/// List base games matching title patterns (backwards-compatible helper).
pub fn list_by_title_patterns(
    db: &Database,
    patterns: &[&str],
    q: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<Game>, i64)> {
    list_by_title_patterns_filtered(db, patterns, KindFilter::GamesOnly, q, page, page_size)
}

/// Count all indexed mods across the library.
pub fn count_mods(db: &Database) -> Result<i64> {
    let n = db.with_conn(|conn| {
        conn.query_row(
            "SELECT COUNT(*) FROM games WHERE COALESCE(item_kind_override, item_kind) = 'mod'",
            [],
            |row| row.get(0),
        )
    })?;
    Ok(n)
}

/// List all mods linked to a specific base game, sorted by title.
pub fn list_mods_for_game(db: &Database, parent_game_id: i64) -> Result<Vec<Game>> {
    db.with_conn(|conn| {
        let sql = format!(
            "SELECT {SELECT_GAME_COLS}
             FROM games g
             WHERE g.parent_game_id = ?1
               AND COALESCE(g.item_kind_override, g.item_kind) = 'mod'
             ORDER BY g.display_title COLLATE NOCASE"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params![parent_game_id], row_to_game)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok::<Vec<Game>, rusqlite::Error>(out)
    })
    .map_err(Into::into)
}

/// Batch-count how many mods are linked to each game in `game_ids`.
pub fn mod_counts_by_parent(db: &Database, game_ids: &[i64]) -> Result<HashMap<i64, i64>> {
    if game_ids.is_empty() {
        return Ok(HashMap::new());
    }
    db.with_conn(|conn| {
        let placeholders = game_ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
        let sql = format!(
            "SELECT parent_game_id, COUNT(*)
             FROM games
             WHERE parent_game_id IN ({placeholders})
               AND COALESCE(item_kind_override, item_kind) = 'mod'
             GROUP BY parent_game_id"
        );
        let mut stmt = conn.prepare(&sql)?;
        let params: Vec<&dyn rusqlite::ToSql> =
            game_ids.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(rusqlite::params_from_iter(params), |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })?;
        let mut out = HashMap::new();
        for r in rows {
            let (pid, cnt) = r?;
            out.insert(pid, cnt);
        }
        Ok::<HashMap<i64, i64>, rusqlite::Error>(out)
    })
    .map_err(Into::into)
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
        "SELECT {SELECT_GAME_COLS}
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

/// Look up a single game/mod by id.
pub fn get(db: &Database, id: i64) -> Result<Option<Game>> {
    let row = db.with_conn(|conn| {
        let sql = format!("SELECT {SELECT_GAME_COLS} FROM games g WHERE g.id = ?1");
        conn.query_row(&sql, rusqlite::params![id], row_to_game)
            .optional()
    })?;
    Ok(row)
}

/// List all indexed games/mods matching `kind` without pagination, for sync
/// folder discovery and manifest generation.
pub fn list_all_for_sync(db: &Database, kind: KindFilter) -> Result<Vec<Game>> {
    db.with_conn(|conn| {
        let where_clause = match kind.sql_predicate() {
            Some(pred) => format!("WHERE {pred}"),
            None => String::new(),
        };
        let sql = format!(
            "SELECT {SELECT_GAME_COLS}
             FROM games g
             {where_clause}
             ORDER BY g.source_id, g.relative_path COLLATE NOCASE"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], row_to_game)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok::<Vec<Game>, rusqlite::Error>(out)
    })
    .map_err(Into::into)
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

/// Update manual game/mod classification and/or parent-game link.
///
/// - When `update_kind` is true, sets `item_kind_override` (`Some` = forced kind,
///   `None` = revert to auto-detected kind). If the resulting effective kind is
///   `Game`, clears any `parent_game_id`.
/// - When `update_parent` is true, sets `parent_game_id` and marks
///   `parent_game_locked = 1` so future rescans preserve the user's choice.
///   Setting `parent_game_id = Some(_)` also promotes the item to `Mod` if
///   `update_kind` was not explicitly set to `Game`.
pub fn set_classification(
    db: &Database,
    id: i64,
    update_kind: bool,
    item_kind_override: Option<ItemKind>,
    update_parent: bool,
    parent_game_id: Option<i64>,
) -> Result<()> {
    if let Some(pid) = parent_game_id {
        if pid == id {
            anyhow::bail!("a game cannot be linked as a mod of itself");
        }
    }

    db.with_conn(|conn| {
        let tx = conn.transaction()?;
        if update_kind {
            let kind_str = item_kind_override.map(|k| k.as_str());
            tx.execute(
                "UPDATE games SET item_kind_override = ?1 WHERE id = ?2",
                rusqlite::params![kind_str, id],
            )?;
            if item_kind_override == Some(ItemKind::Game) {
                tx.execute(
                    "UPDATE games SET parent_game_id = NULL, parent_game_locked = 1 WHERE id = ?1",
                    rusqlite::params![id],
                )?;
            }
        }
        if update_parent {
            tx.execute(
                "UPDATE games SET parent_game_id = ?1, parent_game_locked = 1 WHERE id = ?2",
                rusqlite::params![parent_game_id, id],
            )?;
            if parent_game_id.is_some() && !update_kind {
                // Ensure the linked child is classified as a mod.
                tx.execute(
                    "UPDATE games
                     SET item_kind_override = 'mod',
                         mod_type = COALESCE(mod_type, 'mod')
                     WHERE id = ?1
                       AND COALESCE(item_kind_override, item_kind) != 'mod'",
                    rusqlite::params![id],
                )?;
            }
        }
        tx.commit()?;
        Ok::<(), rusqlite::Error>(())
    })?;
    Ok(())
}

/// Automatically link all unlocked mods (`parent_game_locked = 0`) to their
/// best-matching base video game in the catalog. Returns the number of linked
/// mods.
pub fn auto_link_mods(db: &Database) -> Result<usize> {
    let generic_ids: Vec<i64> = [ARCHIVE_UNKNOWN.as_str(), CONSOLE_CD.as_str()]
        .iter()
        .filter_map(|k| crate::db::platforms::id_by_key(db, k).ok().flatten())
        .collect();

    db.with_conn(|conn| {
        let sql = format!("SELECT {SELECT_GAME_COLS} FROM games g");
        let mut stmt = conn.prepare(&sql)?;
        let all: Vec<Game> = stmt
            .query_map([], row_to_game)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);

        let base_games: Vec<Game> = all
            .iter()
            .filter(|g| g.effective_kind() == ItemKind::Game)
            .cloned()
            .collect();

        let mut updates: Vec<(i64, Option<i64>)> = Vec::new();
        for item in &all {
            if item.parent_game_locked || item.effective_kind() != ItemKind::Mod {
                continue;
            }
            let inferred = mods::infer_parent_game_id(item, &base_games, &generic_ids);
            if inferred != item.parent_game_id {
                updates.push((item.id, inferred));
            }
        }

        let linked_count = updates.iter().filter(|(_, p)| p.is_some()).count();
        if !updates.is_empty() {
            let tx = conn.transaction()?;
            for (mod_id, parent_id) in updates {
                tx.execute(
                    "UPDATE games SET parent_game_id = ?1 WHERE id = ?2",
                    rusqlite::params![parent_id, mod_id],
                )?;
            }
            tx.commit()?;
        }
        Ok::<usize, rusqlite::Error>(linked_count)
    })
    .map_err(Into::into)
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
