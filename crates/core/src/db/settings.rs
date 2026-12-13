//! Key/value settings repository.
//!
//! Stores provider configuration (ScreenScraper credentials, SteamGridDB API
//! key, preferred region/language) in the `settings` table.

use anyhow::Result;
use time::OffsetDateTime;

use crate::db::fmt_ts;
use crate::db::Database;

/// Known setting keys.
pub mod keys {
    pub const SS_DEVID: &str = "screenscraper.devid";
    pub const SS_DEVPASSWORD: &str = "screenscraper.devpassword";
    pub const SS_SSID: &str = "screenscraper.ssid";
    pub const SS_SSPASSWORD: &str = "screenscraper.sspassword";
    pub const SS_REGION: &str = "screenscraper.region";
    pub const SS_LANGUE: &str = "screenscraper.langue";
    pub const SGDB_API_KEY: &str = "steamgriddb.api_key";

    pub const ARTWORK_PREFERENCE: &str = "metadata.artwork_preference";
    pub const AUTO_SCRAPE_ON_SCAN: &str = "metadata.auto_scrape_on_scan";
    pub const MD5_HASH_LIMIT_MB: &str = "metadata.md5_hash_limit_mb";

    pub const MODS_AUTO_DETECT: &str = "mods.auto_detect";
    pub const MODS_AUTO_LINK: &str = "mods.auto_link";
    pub const MODS_FOLDER_KEYWORDS: &str = "mods.folder_keywords";

    pub const SHOW_POKEMON_COLLECTION: &str = "library.show_pokemon_collection";
    pub const DEFAULT_VIEW_MODE: &str = "library.default_view_mode";

    pub const VAULT_ID: &str = "vault.id";
    pub const VAULT_NAME: &str = "vault.name";
    pub const VAULT_TAILSCALE_URL: &str = "vault.tailscale_url";
    pub const VAULT_PUBLIC_URL: &str = "vault.public_url";
    pub const AUTH_PASSWORD_HASH: &str = "auth.password_hash";
    pub const AUTH_REQUIRE_ON_LAN: &str = "auth.require_on_lan";
}

/// All settings keys, used for bulk read.
pub const ALL_KEYS: &[&str] = &[
    keys::SS_DEVID,
    keys::SS_DEVPASSWORD,
    keys::SS_SSID,
    keys::SS_SSPASSWORD,
    keys::SS_REGION,
    keys::SS_LANGUE,
    keys::SGDB_API_KEY,
    keys::ARTWORK_PREFERENCE,
    keys::AUTO_SCRAPE_ON_SCAN,
    keys::MD5_HASH_LIMIT_MB,
    keys::MODS_AUTO_DETECT,
    keys::MODS_AUTO_LINK,
    keys::MODS_FOLDER_KEYWORDS,
    keys::SHOW_POKEMON_COLLECTION,
    keys::DEFAULT_VIEW_MODE,
    keys::VAULT_ID,
    keys::VAULT_NAME,
    keys::VAULT_TAILSCALE_URL,
    keys::VAULT_PUBLIC_URL,
    keys::AUTH_PASSWORD_HASH,
    keys::AUTH_REQUIRE_ON_LAN,
];

/// Parse a boolean setting string (`"true"`/`"1"`/`"yes"` vs `"false"`/`"0"`/`"no"`).
pub fn parse_bool(raw: Option<&str>, default: bool) -> bool {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("true" | "1" | "yes" | "on") => true,
        Some("false" | "0" | "no" | "off") => false,
        _ => default,
    }
}

/// Get a boolean setting with a fallback default.
pub fn get_bool(db: &Database, key: &str, default: bool) -> Result<bool> {
    let val = get(db, key)?;
    Ok(parse_bool(val.as_deref(), default))
}

/// Set a single setting (upsert).
pub fn set(db: &Database, key: &str, value: &str) -> Result<()> {
    let now = fmt_ts(OffsetDateTime::now_utc());
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO settings (key, value, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value,
                                             updated_at = excluded.updated_at",
            rusqlite::params![key, value, now],
        )?;
        Ok::<(), rusqlite::Error>(())
    })?;
    Ok(())
}

/// Set several settings in one transaction.
pub fn set_many(db: &Database, entries: &[(&str, &str)]) -> Result<()> {
    let now = fmt_ts(OffsetDateTime::now_utc());
    db.with_conn(|conn| {
        let tx = conn.transaction()?;
        for (key, value) in entries {
            tx.execute(
                "INSERT INTO settings (key, value, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value,
                                                 updated_at = excluded.updated_at",
                rusqlite::params![key, value, now],
            )?;
        }
        tx.commit()?;
        Ok::<(), rusqlite::Error>(())
    })?;
    Ok(())
}

/// Get a single setting, or `None` if absent.
pub fn get(db: &Database, key: &str) -> Result<Option<String>> {
    let v = db.with_conn(|conn| {
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            rusqlite::params![key],
            |row| row.get::<_, String>(0),
        )
        .optional()
    })?;
    Ok(v)
}

/// Get a setting with a default when absent or blank.
pub fn get_or(db: &Database, key: &str, default: &str) -> Result<String> {
    Ok(get(db, key)?.filter(|v| !v.is_empty()).unwrap_or_else(|| default.to_string()))
}

/// Read all known settings into a `HashMap` (missing keys are absent).
pub fn get_all(db: &Database) -> Result<std::collections::HashMap<String, String>> {
    let mut out = std::collections::HashMap::new();
    db.with_conn(|conn| {
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for r in rows {
            let (k, v) = r?;
            out.insert(k, v);
        }
        Ok::<(), rusqlite::Error>(())
    })?;
    Ok(out)
}

use rusqlite::OptionalExtension;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        assert!(get(&db, keys::SS_DEVID).unwrap().is_none());
        set(&db, keys::SS_DEVID, "alex").unwrap();
        assert_eq!(get(&db, keys::SS_DEVID).unwrap().as_deref(), Some("alex"));
        // upsert overwrites
        set(&db, keys::SS_DEVID, "alex2").unwrap();
        assert_eq!(get(&db, keys::SS_DEVID).unwrap().as_deref(), Some("alex2"));
    }

    #[test]
    fn set_many_and_get_all() {
        let db = Database::open_in_memory().unwrap();
        set_many(&db, &[(keys::SS_DEVID, "d"), (keys::SS_REGION, "eu")]).unwrap();
        let all = get_all(&db).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all.get(keys::SS_DEVID).map(|s| s.as_str()), Some("d"));
        assert_eq!(all.get(keys::SS_REGION).map(|s| s.as_str()), Some("eu"));
    }

    #[test]
    fn get_or_default() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(get_or(&db, keys::SS_REGION, "eu").unwrap(), "eu");
        set(&db, keys::SS_REGION, "us").unwrap();
        assert_eq!(get_or(&db, keys::SS_REGION, "eu").unwrap(), "us");
    }
}
