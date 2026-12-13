//! Folder scanner: walks a source directory and produces a list of
//! discovered ROMs, ready to be upserted into the catalog.

use std::path::Path;

use jwalk::WalkDirGeneric;
use time::OffsetDateTime;

use crate::db;
use crate::domain::{ItemKind, PlatformKey, Source};
use crate::mods;
use crate::platform;
use crate::title;

/// A single discovered ROM or mod (pre-id-assignment).
#[derive(Debug, Clone)]
pub struct DiscoveredGame {
    pub relative_path: String,
    pub file_name: String,
    pub display_title: String,
    pub extension: String,
    pub size_bytes: i64,
    pub platform_key: PlatformKey,
    pub item_kind: ItemKind,
    pub mod_type: Option<String>,
}

/// Configurable options controlling mod detection and linking during a scan.
#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub mods_auto_detect: bool,
    pub mods_auto_link: bool,
    pub extra_mod_folders: Vec<String>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            mods_auto_detect: true,
            mods_auto_link: true,
            extra_mod_folders: Vec::new(),
        }
    }
}

impl ScanOptions {
    /// Load scan options from the database `settings` table.
    pub fn from_db(database: &db::Database) -> Self {
        let mods_auto_detect =
            db::settings::get_bool(database, db::settings::keys::MODS_AUTO_DETECT, true)
                .unwrap_or(true);
        let mods_auto_link =
            db::settings::get_bool(database, db::settings::keys::MODS_AUTO_LINK, true)
                .unwrap_or(true);
        let extra_mod_folders = db::settings::get(database, db::settings::keys::MODS_FOLDER_KEYWORDS)
            .ok()
            .flatten()
            .map(|raw| {
                raw.split([',', ';', '\n'])
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        Self {
            mods_auto_detect,
            mods_auto_link,
            extra_mod_folders,
        }
    }
}

/// Walk `source.path` recursively and return all ROMs found.
///
/// Files whose extension is not recognized are skipped. Read errors for
/// individual files are logged as warnings and do not abort the scan.
pub fn scan_source(source: &Source) -> Vec<DiscoveredGame> {
    scan_source_with_options(source, &ScanOptions::default())
}

/// Walk `source.path` recursively using custom [`ScanOptions`].
pub fn scan_source_with_options(source: &Source, opts: &ScanOptions) -> Vec<DiscoveredGame> {
    let root: &Path = source.path.as_ref();
    let walker = WalkDirGeneric::<((), bool)>::new(root)
        .skip_hidden(false)
        .follow_links(false);

    let mut out = Vec::new();
    for entry in walker.into_iter().filter_map(|e| match e {
        Ok(e) => Some(e),
        Err(err) => {
            tracing::warn!(?err, "scanner: skipping entry");
            None
        }
    }) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        match inspect_file(root, &path, opts) {
            Ok(Some(g)) => out.push(g),
            Ok(None) => {}
            Err(err) => {
                tracing::warn!(
                    path = %path.display(),
                    ?err,
                    "scanner: failed to inspect file"
                );
            }
        }
    }
    out
}

/// Inspect a single file. Returns `Ok(None)` for skipped files (non-ROM),
/// `Ok(Some)` for an indexed ROM, and `Err` on metadata errors.
fn inspect_file(
    root: &Path,
    path: &Path,
    opts: &ScanOptions,
) -> std::io::Result<Option<DiscoveredGame>> {
    let file_name = match path.file_name() {
        Some(n) => n.to_string_lossy().to_string(),
        None => return Ok(None),
    };

    let ext = match path.extension().and_then(|e| e.to_str()) {
        Some(e) if !e.is_empty() => format!(".{}", e.to_ascii_lowercase()),
        _ => return Ok(None),
    };

    if !platform::is_rom_extension(&ext) {
        return Ok(None);
    }

    let meta = std::fs::metadata(path)?;
    let size_bytes = meta.len() as i64;

    let relative_path = match path.strip_prefix(root) {
        Ok(rel) => rel.to_string_lossy().to_string(),
        Err(_) => path.to_string_lossy().to_string(),
    };

    let display_title = title::clean(&file_name);
    let platform_key = platform::resolve(path, &ext);
    let classification = if opts.mods_auto_detect {
        mods::classify_with_keywords(path, &file_name, &ext, &opts.extra_mod_folders)
    } else {
        mods::Classification {
            kind: ItemKind::Game,
            mod_type: None,
        }
    };

    Ok(Some(DiscoveredGame {
        relative_path,
        file_name,
        display_title,
        extension: ext,
        size_bytes,
        platform_key,
        item_kind: classification.kind,
        mod_type: classification.mod_type.map(String::from),
    }))
}

/// Outcome of a full scan-and-persist cycle for a source.
#[derive(Debug, Clone)]
pub struct ScanReport {
    pub discovered: usize,
    pub upserted: usize,
    pub removed: usize,
    pub finished_at: OffsetDateTime,
}

/// Run a complete scan for `source`: walk it, upsert the discovered games
/// into the catalog, prune missing entries, and update `last_scan_at`.
///
/// Preserves `games.last_downloaded_at` and `games.platform_override`
/// (handled inside [`db::games::upsert_many`]).
pub fn run_scan(database: &db::Database, source: &Source) -> anyhow::Result<ScanReport> {
    let opts = ScanOptions::from_db(database);
    let discovered = scan_source_with_options(source, &opts);
    let n = discovered.len();

    // Resolve platform keys to DB ids once each.
    let mut upserts = Vec::with_capacity(n);
    let mut keep: Vec<String> = Vec::with_capacity(n);

    for g in &discovered {
        let platform_id = match db::platforms::id_by_key(database, g.platform_key.as_str())? {
            Some(id) => id,
            None => {
                tracing::warn!(
                    key = g.platform_key.as_str(),
                    "platform not seeded, falling back to console-cd"
                );
                db::platforms::id_by_key(database, platform::CONSOLE_CD.as_str())?
                    .unwrap_or(1)
            }
        };
        upserts.push(db::games::UpsertGame {
            relative_path: &g.relative_path,
            file_name: &g.file_name,
            display_title: &g.display_title,
            extension: &g.extension,
            size_bytes: g.size_bytes,
            platform_id,
            item_kind: g.item_kind,
            mod_type: g.mod_type.as_deref(),
        });
        keep.push(g.relative_path.clone());
    }

    if !upserts.is_empty() {
        db::games::upsert_many(database, source.id, &upserts)?;
    }

    let keep_refs: Vec<&str> = keep.iter().map(|s| s.as_str()).collect();
    let removed = db::games::delete_missing(database, source.id, &keep_refs)?;
    let linked_mods = if opts.mods_auto_link {
        db::games::auto_link_mods(database)?
    } else {
        0
    };
    db::sources::touch_scan(database, source.id)?;

    tracing::info!(
        source_id = source.id,
        path = %source.path.display(),
        discovered = n,
        removed,
        linked_mods,
        "scan complete"
    );

    Ok(ScanReport {
        discovered: n,
        upserted: upserts.len(),
        removed,
        finished_at: OffsetDateTime::now_utc(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use time::OffsetDateTime;

    fn make_source(dir: &Path) -> Source {
        Source {
            id: 0,
            kind: crate::domain::SourceKind::Local,
            path: dir.to_path_buf(),
            label: None,
            added_at: OffsetDateTime::now_utc(),
            last_scan_at: None,
        }
    }

    fn write(path: &Path, contents: &[u8]) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let mut f = File::create(path).unwrap();
        f.write_all(contents).unwrap();
    }

    #[test]
    fn scans_rom_files_only() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        write(&root.join("Pokemon Emerald.gba"), b"x");
        write(&root.join("1234 - Pokemon Diamond.nds"), b"x");
        write(&root.join("readme.txt"), b"ignore me");
        write(&root.join("Super Mario World.zip"), b"x");
        write(&root.join("PS2").join("FFX.iso"), b"x");

        let src = make_source(root);
        let found = scan_source(&src);

        let titles: Vec<&str> = found.iter().map(|g| g.display_title.as_str()).collect();
        assert!(titles.contains(&"Pokemon Emerald"));
        assert!(titles.contains(&"Pokemon Diamond"));
        assert!(titles.contains(&"Super Mario World"));
        // .txt is filtered out
        assert!(!titles.iter().any(|t| t.contains("readme")));

        let ffx = found
            .iter()
            .find(|g| g.relative_path.contains("FFX"))
            .expect("FFX.iso scanned");
        assert_eq!(
            ffx.platform_key,
            PlatformKey::new("sony-playstation-2"),
            "FFX.iso under /PS2/ should resolve via folder hint"
        );
    }

    #[test]
    fn run_scan_persists_and_prunes() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(&root.join("Mario.gba"), b"abc");
        write(&root.join("Zelda.gba"), b"abc");

        let db = db::Database::open_in_memory().unwrap();
        let source_id = db::sources::add(
            &db,
            crate::domain::SourceKind::Local,
            &root.to_path_buf(),
            &None,
        )
        .unwrap();
        let source = db::sources::get(&db, source_id).unwrap().unwrap();

        let report = run_scan(&db, &source).unwrap();
        assert_eq!(report.discovered, 2);
        assert_eq!(report.upserted, 2);

        // delete one file and rescan
        std::fs::remove_file(root.join("Zelda.gba")).unwrap();
        let report2 = run_scan(&db, &source).unwrap();
        assert_eq!(report2.discovered, 1);
        assert_eq!(report2.removed, 1);

        // verify via a direct query (we don't know the platform id at test time)
        let (games, _total) = list_all_games(&db);
        assert!(games.iter().any(|g| g.display_title == "Mario"));
        assert!(!games.iter().any(|g| g.display_title == "Zelda"));
    }

    #[test]
    fn run_scan_preserves_override_and_download() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(&root.join("mystery.iso"), b"abc");

        let db = db::Database::open_in_memory().unwrap();
        let source_id = db::sources::add(
            &db,
            crate::domain::SourceKind::Local,
            &root.to_path_buf(),
            &None,
        )
        .unwrap();
        let source = db::sources::get(&db, source_id).unwrap().unwrap();

        // First scan
        let _ = run_scan(&db, &source).unwrap();
        let (games, _) = list_all_games(&db);
        let g = games.first().unwrap();
        let id = g.id;
        // user marks download + overrides platform
        db::games::touch_downloaded(&db, id).unwrap();
        let ps2_id = db::platforms::id_by_key(&db, "sony-playstation-2")
            .unwrap()
            .unwrap();
        db::games::set_platform_override(&db, id, Some(ps2_id)).unwrap();

        // re-scan
        let _ = run_scan(&db, &source).unwrap();
        let (games, _) = list_all_games(&db);
        let g = games.iter().find(|g| g.id == id).unwrap();
        assert!(g.last_downloaded_at.is_some(), "download preserved on rescan");
        assert_eq!(
            g.platform_override,
            Some(ps2_id),
            "override preserved on rescan"
        );
    }

    fn list_all_games(database: &db::Database) -> (Vec<crate::domain::Game>, i64) {
        use crate::db::parse_ts;
        // Reuse list_by_platform with a sentinel that matches all platforms
        // by querying each in turn. Simpler: hit the connection directly.
        database.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, source_id, relative_path, file_name, display_title,
                            extension, size_bytes, platform_id, platform_override,
                            last_downloaded_at, discovered_at,
                            item_kind, item_kind_override, mod_type,
                            parent_game_id, parent_game_locked
                     FROM games",
                )
                .unwrap();
            let total: i64 = conn
                .query_row("SELECT COUNT(*) FROM games", [], |row| row.get(0))
                .unwrap();
            let rows = stmt
                .query_map([], |row| {
                    let kind_str: String = row.get(11)?;
                    let kind_override_str: Option<String> = row.get(12)?;
                    Ok(Game {
                        id: row.get(0)?,
                        source_id: row.get(1)?,
                        relative_path: row.get(2)?,
                        file_name: row.get(3)?,
                        display_title: row.get(4)?,
                        extension: row.get(5)?,
                        size_bytes: row.get(6)?,
                        platform_id: row.get(7)?,
                        platform_override: row.get(8)?,
                        last_downloaded_at: row
                            .get::<_, Option<String>>(9)?
                            .and_then(|s| parse_ts(&s)),
                        discovered_at: parse_ts(&row.get::<_, String>(10)?)
                            .unwrap_or_else(OffsetDateTime::now_utc),
                        item_kind: ItemKind::parse(&kind_str).unwrap_or(ItemKind::Game),
                        item_kind_override: kind_override_str
                            .as_deref()
                            .and_then(ItemKind::parse),
                        mod_type: row.get(13)?,
                        parent_game_id: row.get(14)?,
                        parent_game_locked: row.get::<_, i64>(15)? != 0,
                    })
                })
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            let _ = (); // silence dead_code if any unused
            (rows, total)
        })
    }

    use crate::domain::Game;
}
