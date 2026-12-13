//! Remote access token repository (SHA-256 hashed Bearer tokens, revocable per device).

use anyhow::Result;
use rusqlite::OptionalExtension;
use serde::Serialize;
use time::OffsetDateTime;

use crate::db::{Database, fmt_ts, parse_ts};

/// A paired/logged-in client device token (never stores raw token).
#[derive(Debug, Clone, Serialize)]
pub struct AccessToken {
    pub id: i64,
    pub name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_used_at: Option<OffsetDateTime>,
}

/// Insert a new token hash for `name` and return its row id.
pub fn insert(db: &Database, name: &str, token_hash: &str) -> Result<i64> {
    let now = fmt_ts(OffsetDateTime::now_utc());
    let id = db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO access_tokens (name, token_hash, created_at, last_used_at)
             VALUES (?1, ?2, ?3, ?3)",
            rusqlite::params![name, token_hash, now],
        )?;
        Ok::<i64, rusqlite::Error>(conn.last_insert_rowid())
    })?;
    Ok(id)
}

/// Verify a token hash; if found, update `last_used_at` and return `true`.
pub fn verify_and_touch(db: &Database, token_hash: &str) -> Result<bool> {
    let now = fmt_ts(OffsetDateTime::now_utc());
    let found = db.with_conn(|conn| {
        let id: Option<i64> = conn
            .query_row(
                "SELECT id FROM access_tokens WHERE token_hash = ?1",
                rusqlite::params![token_hash],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = id {
            conn.execute(
                "UPDATE access_tokens SET last_used_at = ?1 WHERE id = ?2",
                rusqlite::params![now, id],
            )?;
            Ok::<bool, rusqlite::Error>(true)
        } else {
            Ok::<bool, rusqlite::Error>(false)
        }
    })?;
    Ok(found)
}

/// List all active access tokens (ordered newest first).
pub fn list(db: &Database) -> Result<Vec<AccessToken>> {
    let rows = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, name, created_at, last_used_at
             FROM access_tokens
             ORDER BY id DESC",
        )?;
        let iter = stmt.query_map([], |row| {
            let created: String = row.get(2)?;
            let last_used: Option<String> = row.get(3)?;
            Ok(AccessToken {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: parse_ts(&created).unwrap_or_else(OffsetDateTime::now_utc),
                last_used_at: last_used.and_then(|s| parse_ts(&s)),
            })
        })?;
        iter.collect::<rusqlite::Result<Vec<_>>>()
    })?;
    Ok(rows)
}

/// Revoke a single token by id.
pub fn revoke(db: &Database, id: i64) -> Result<bool> {
    let n = db.with_conn(|conn| {
        conn.execute(
            "DELETE FROM access_tokens WHERE id = ?1",
            rusqlite::params![id],
        )
    })?;
    Ok(n > 0)
}

/// Revoke all tokens (e.g. when access password is changed or cleared).
pub fn revoke_all(db: &Database) -> Result<usize> {
    let n = db.with_conn(|conn| conn.execute("DELETE FROM access_tokens", []))?;
    Ok(n)
}
