//! Domain types for the catalog.
//!
//! These mirror the SQLite schema one-to-one and are framework-agnostic.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Cheap "enum-like" identifier for a platform, used in the resolver layer.
///
/// Holds a `&'static str` so resolver return values are zero-allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlatformKey(pub &'static str);

impl PlatformKey {
    pub const fn new(key: &'static str) -> Self {
        Self(key)
    }
    pub fn as_str(&self) -> &'static str {
        self.0
    }
}

/// Static description of a platform (compile-time-known).
///
/// The DB is seeded from [`crate::platform::PLATFORM_SPECS`].
#[derive(Debug, Clone, Copy)]
pub struct PlatformSpec {
    pub key: &'static str,
    pub display_name: &'static str,
    pub color: &'static str,
}

/// Runtime-loaded platform row (from the DB).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Platform {
    pub id: i64,
    pub key: String,
    pub display_name: String,
    pub color: String,
    /// Cached game count (populated by join queries, not stored in the row).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_count: Option<i64>,
}

/// A registered source folder that gets scanned for ROMs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub id: i64,
    pub kind: SourceKind,
    /// Absolute path on disk (local path or UNC/SMB path).
    pub path: PathBuf,
    /// Optional user-provided label.
    pub label: Option<String>,
    pub added_at: OffsetDateTime,
    /// `None` if never scanned.
    pub last_scan_at: Option<OffsetDateTime>,
}

/// Kind of source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    /// A folder on a local disk.
    Local,
    /// A network share (UNC path on Windows, SMB mount elsewhere).
    Smb,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SourceKind::Local => "local",
            SourceKind::Smb => "smb",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "local" => Some(Self::Local),
            "smb" | "unc" | "network" => Some(Self::Smb),
            _ => None,
        }
    }
}

/// A discovered/indexed game (one row in `games`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub id: i64,
    pub source_id: i64,
    /// Path of the file relative to its source root.
    pub relative_path: String,
    /// Original on-disk filename (used for serving and `Content-Disposition`).
    pub file_name: String,
    /// Cleaned, human-readable title for display.
    pub display_title: String,
    /// Lowercased extension including the leading dot (e.g. `.gba`).
    pub extension: String,
    pub size_bytes: i64,
    /// Auto-detected platform id.
    pub platform_id: i64,
    /// User-set override; when `Some`, takes precedence over `platform_id`.
    pub platform_override: Option<i64>,
    /// `None` if never downloaded.
    pub last_downloaded_at: Option<OffsetDateTime>,
    pub discovered_at: OffsetDateTime,
}

impl Game {
    /// Effective platform id considering the override.
    pub fn effective_platform_id(&self) -> i64 {
        self.platform_override.unwrap_or(self.platform_id)
    }
}

/// Scraped metadata for a game (one row in `game_metadata`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameMetadata {
    pub game_id: i64,
    pub screenscraper_id: Option<i64>,
    pub sgdb_id: Option<i64>,
    pub title: Option<String>,
    pub synopsis: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genres: Option<String>,
    pub release_date: Option<String>,
    pub rating: Option<f64>,
    pub players: Option<String>,
    /// Local URL (e.g. `/media/{game_id}/cover.png`) or remote URL.
    pub cover_url: Option<String>,
    pub background_url: Option<String>,
    pub logo_url: Option<String>,
    pub scraped_at: OffsetDateTime,
}

impl GameMetadata {
    pub fn is_scraped(&self) -> bool {
        self.screenscraper_id.is_some() || self.sgdb_id.is_some()
    }
}
