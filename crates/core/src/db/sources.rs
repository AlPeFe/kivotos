//! Source repository methods.

use std::path::PathBuf;

use anyhow::Result;
use rusqlite::OptionalExtension;
use time::OffsetDateTime;

use crate::db::fmt_ts;
use crate::db::parse_ts;
use crate::db::Database;
use crate::domain::{Source, SourceKind};

fn row_to_source(row: &rusqlite::Row<'_>) -> rusqlite::Result<Source> {
    let kind_str: String = row.get("kind")?;
    let kind = SourceKind::parse(&kind_str).unwrap_or(SourceKind::Local);
    let added: String = row.get("added_at")?;
    let last_scan: Option<String> = row.get("last_scan_at")?;
    Ok(Source {
        id: row.get("id")?,
        kind,
        path: PathBuf::from(row.get::<_, String>("path")?),
        label: row.get("label")?,
        added_at: parse_ts(&added).unwrap_or_else(OffsetDateTime::now_utc),
        last_scan_at: last_scan.and_then(|s| parse_ts(&s)),
    })
}

/// Add a source. Returns the inserted row id.
///
/// Fails if `path` already exists (UNIQUE constraint).
pub fn add(
    db: &Database,
    kind: SourceKind,
    path: &PathBuf,
    label: &Option<String>,
) -> Result<i64> {
    let path_str = path.to_string_lossy();
    let now = fmt_ts(OffsetDateTime::now_utc());
    let id = db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO sources (kind, path, label, added_at) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![kind.as_str(), path_str.as_ref(), label, now],
        )?;
        Ok::<i64, rusqlite::Error>(conn.last_insert_rowid())
    })?;
    Ok(id)
}

/// List all sources, oldest first.
pub fn list(db: &Database) -> Result<Vec<Source>> {
    let rows = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, kind, path, label, added_at, last_scan_at FROM sources ORDER BY added_at",
        )?;
        let rows = stmt.query_map([], row_to_source)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })?;
    Ok(rows)
}

/// Look up a source by id.
pub fn get(db: &Database, id: i64) -> Result<Option<Source>> {
    let row = db.with_conn(|conn| {
        conn.query_row(
            "SELECT id, kind, path, label, added_at, last_scan_at FROM sources WHERE id = ?1",
            rusqlite::params![id],
            row_to_source,
        )
        .optional()
    })?;
    Ok(row)
}

/// Remove a source. Cascades to its games (`ON DELETE CASCADE`).
pub fn remove(db: &Database, id: i64) -> Result<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM sources WHERE id = ?1", rusqlite::params![id])?;
        Ok::<(), rusqlite::Error>(())
    })?;
    Ok(())
}

/// Record the time at which a source finished scanning.
pub fn touch_scan(db: &Database, id: i64) -> Result<()> {
    let now = fmt_ts(OffsetDateTime::now_utc());
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE sources SET last_scan_at = ?1 WHERE id = ?2",
            rusqlite::params![now, id],
        )?;
        Ok::<(), rusqlite::Error>(())
    })?;
    Ok(())
}
