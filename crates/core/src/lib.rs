//! kivotos-core: pure library logic for the local ROM vault.
//!
//! Framework-agnostic. No axum, no tauri. Just domain types, the platform map,
//! the title cleaner, the scanner, and the SQLite-backed catalog.

pub mod config;
pub mod db;
pub mod domain;
pub mod logging;
pub mod mods;
pub mod platform;
pub mod scanner;
pub mod title;

pub use config::Config;
pub use domain::{
    Game, GameMetadata, ItemKind, Platform, PlatformKey, PlatformSpec, Source, SourceKind,
};
pub use platform::PLATFORM_SPECS;
