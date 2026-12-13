//! SQLite-backed catalog storage.
//!
//! `Database` wraps an SQLite connection guarded by a `Mutex` and exposes
//! repository-style methods grouped by domain aggregate (`sources`, `games`,
//! `platforms`).

pub mod games;
pub mod metadata;
pub mod platforms;
pub mod settings;
pub mod sources;
pub mod tokens;

mod embedded {
    use refinery::embed_migrations;
    // Path is relative to CARGO_MANIFEST_DIR (the crate root).
    embed_migrations!("src/db/migrations");
}

pub(crate) use embedded::migrations;

use std::sync::Arc;

use anyhow::{Context, Result};
use parking_lot::Mutex;
use rusqlite::Connection;
use time::OffsetDateTime;

/// Parse an RFC-3339 timestamp stored in SQLite.
pub fn parse_ts(s: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).ok()
}

/// Format a timestamp for storage in SQLite.
pub fn fmt_ts(t: OffsetDateTime) -> String {
    t.format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}

/// Wrapper around an SQLite connection guarded by a `Mutex`.
///
/// We use a single connection because kivotos is read-heavy with rare writes
/// (only on scans and completed downloads). If contention ever becomes a
/// problem, swap the inner type for an `r2d2` pool without touching call sites.
#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    /// Open (or create) the database at `path`, run migrations, and seed
    /// the static platform catalog.
    pub fn open(path: &std::path::Path) -> Result<Self> {
        let mut conn = Connection::open(path)
            .with_context(|| format!("opening sqlite db at {}", path.display()))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;\n\
             PRAGMA synchronous = NORMAL;\n\
             PRAGMA foreign_keys = ON;",
        )?;

        migrations::runner()
            .run(&mut conn)
            .context("running migrations")?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.seed_platforms()?;
        Ok(db)
    }

    /// Open an in-memory database (used by tests).
    pub fn open_in_memory() -> Result<Self> {
        let mut conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        migrations::runner()
            .run(&mut conn)
            .context("running migrations")?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.seed_platforms()?;
        Ok(db)
    }

    /// Acquire the connection lock and run a closure with mutable access.
    ///
    /// All repository methods go through this helper so locking discipline
    /// stays in one place.
    pub fn with_conn<F, T>(&self, f: F) -> T
    where
        F: FnOnce(&mut Connection) -> T,
    {
        let mut guard = self.conn.lock();
        f(&mut guard)
    }

    /// Idempotently upsert the static `PLATFORM_SPECS` catalog into the
    /// `platforms` table.
    fn seed_platforms(&self) -> Result<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            for p in crate::platform::PLATFORM_SPECS {
                tx.execute(
                    "INSERT INTO platforms (key, display_name, color)
                     VALUES (?1, ?2, ?3)
                     ON CONFLICT(key) DO UPDATE SET
                       display_name = excluded.display_name,
                       color = excluded.color",
                    rusqlite::params![p.key, p.display_name, p.color],
                )?;
            }
            tx.commit()?;
            Ok::<(), rusqlite::Error>(())
        })?;
        Ok(())
    }
}
