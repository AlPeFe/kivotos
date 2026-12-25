//! Optional Server -> Mobile ROM synchronization routes.
//!
//! Read-only endpoints protected by `vault_auth_guard`:
//! - `GET  /api/sync/folders`  — list indexed server folders (source + relative subdirs)
//! - `POST /api/sync/manifest` — build a compact ROM manifest for selected platforms,
//!                               folders, individual game IDs, or the full library
//! - `GET  /api/sync/manifest` — simple query-param variant for quick checks

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use kivotos_core::db::games::KindFilter;
use kivotos_core::domain::{ItemKind, Source};

use crate::AppState;
use crate::discovery;
use crate::routes::AppError;

#[derive(Serialize)]
pub struct SyncFolderDto {
    /// Stable folder selector key: `"<source_id>:<folder_path>"` (e.g. `"1:"` or `"1:GBA/Pokemon"`).
    pub key: String,
    pub source_id: i64,
    pub source_label: String,
    /// Normalized POSIX relative directory path inside the source (`""` = source root).
    pub folder_path: String,
    /// Human-readable display label (never exposes full OS absolute path).
    pub display_name: String,
    pub game_count: i64,
    pub mod_count: i64,
    pub total_bytes: i64,
    pub platforms: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct SyncManifestRequest {
    /// When true, include all indexed ROMs matching `kind`.
    #[serde(default)]
    pub all: bool,
    /// Platform keys to include (e.g. `["nintendo-game-boy-advance"]`).
    #[serde(default)]
    pub platforms: Vec<String>,
    /// Folder selector keys (`"<source_id>:<folder_path>"`). Matches recursively.
    #[serde(default)]
    pub folders: Vec<String>,
    /// Specific game or mod IDs to always include.
    #[serde(default)]
    pub game_ids: Vec<i64>,
    /// Filter for `all` / `platforms` / `folders`: `"game"` (default), `"mod"`, or `"all"`.
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct SyncManifestQuery {
    #[serde(default)]
    pub all: Option<bool>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub ids: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Serialize)]
pub struct SyncManifestItemDto {
    pub id: i64,
    pub source_id: i64,
    pub folder_path: String,
    pub relative_path: String,
    pub file_name: String,
    pub display_title: String,
    pub extension: String,
    pub size_bytes: i64,
    pub platform_key: String,
    pub platform_name: String,
    pub item_kind: ItemKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mod_type: Option<String>,
}

#[derive(Serialize)]
pub struct SyncManifestDto {
    pub vault_id: String,
    #[serde(with = "time::serde::rfc3339")]
    pub generated_at: OffsetDateTime,
    pub total_items: usize,
    pub total_bytes: i64,
    pub items: Vec<SyncManifestItemDto>,
}

/// Normalize a game's `relative_path` into its parent POSIX directory (`""` for source root).
pub(crate) fn parent_folder_path(relative_path: &str) -> String {
    let norm = relative_path.replace('\\', "/");
    let trimmed = norm.trim_matches('/');
    match trimmed.rsplit_once('/') {
        Some((dir, _file)) => dir.trim_matches('/').to_string(),
        None => String::new(),
    }
}

/// Normalize a folder path string (`""` for root, POSIX slashes, no leading/trailing `/`).
fn normalize_folder_str(raw: &str) -> String {
    raw.replace('\\', "/").trim().trim_matches('/').to_string()
}

/// Human-friendly source name without leaking OS absolute paths.
fn source_display_name(source: &Source) -> String {
    if let Some(lbl) = source.label.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        return lbl.to_string();
    }
    if let Some(name) = source.path.file_name().and_then(|s| s.to_str()) {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    format!("Source #{}", source.id)
}

/// Parse a `"<source_id>:<folder_path>"` key.
fn parse_folder_key(raw: &str) -> Option<(i64, String)> {
    let (id_part, path_part) = raw.split_once(':')?;
    let source_id = id_part.trim().parse::<i64>().ok()?;
    let folder = normalize_folder_str(path_part);
    Some((source_id, folder))
}

/// True if `item_folder` is equal to `target_folder` or is a subdirectory inside it.
fn folder_matches(item_folder: &str, target_folder: &str) -> bool {
    if target_folder.is_empty() {
        return true;
    }
    if item_folder == target_folder {
        return true;
    }
    item_folder.len() > target_folder.len()
        && item_folder.starts_with(target_folder)
        && item_folder.as_bytes()[target_folder.len()] == b'/'
}

/// List all indexed folders across sources with recursive counts & sizes.
pub async fn list_sync_folders(
    State(state): State<AppState>,
) -> Result<Json<Vec<SyncFolderDto>>, AppError> {
    let out = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || -> anyhow::Result<Vec<SyncFolderDto>> {
            let sources = kivotos_core::db::sources::list(&db)?;
            let source_labels: HashMap<i64, String> = sources
                .iter()
                .map(|s| (s.id, source_display_name(s)))
                .collect();

            let platforms: HashMap<i64, String> = kivotos_core::db::platforms::list(&db)?
                .into_iter()
                .map(|p| (p.id, p.key))
                .collect();

            let all_items = kivotos_core::db::games::list_all_for_sync(&db, KindFilter::All)?;

            struct Acc {
                game_count: i64,
                mod_count: i64,
                total_bytes: i64,
                platforms: BTreeSet<String>,
            }

            // Keyed by (source_id, folder_path) so ordering is deterministic and grouped by source.
            let mut accs: BTreeMap<(i64, String), Acc> = BTreeMap::new();

            for g in &all_items {
                let rel_dir = parent_folder_path(&g.relative_path);
                let plat_key = platforms
                    .get(&g.effective_platform_id())
                    .cloned()
                    .unwrap_or_default();
                let is_mod = g.effective_kind() == ItemKind::Mod;

                // Accumulate into source root "" plus every ancestor folder prefix.
                let mut prefixes: Vec<String> = vec![String::new()];
                if !rel_dir.is_empty() {
                    let mut current = String::new();
                    for seg in rel_dir.split('/') {
                        if !current.is_empty() {
                            current.push('/');
                        }
                        current.push_str(seg);
                        prefixes.push(current.clone());
                    }
                }

                for prefix in prefixes {
                    let entry = accs.entry((g.source_id, prefix)).or_insert_with(|| Acc {
                        game_count: 0,
                        mod_count: 0,
                        total_bytes: 0,
                        platforms: BTreeSet::new(),
                    });
                    if is_mod {
                        entry.mod_count += 1;
                    } else {
                        entry.game_count += 1;
                    }
                    entry.total_bytes += g.size_bytes.max(0);
                    if !plat_key.is_empty() {
                        entry.platforms.insert(plat_key.clone());
                    }
                }
            }

            let mut out = Vec::with_capacity(accs.len());
            for ((source_id, folder_path), acc) in accs {
                let source_label = source_labels
                    .get(&source_id)
                    .cloned()
                    .unwrap_or_else(|| format!("Source #{source_id}"));
                let display_name = if folder_path.is_empty() {
                    source_label.clone()
                } else {
                    format!("{source_label} / {}", folder_path.replace('/', " / "))
                };
                out.push(SyncFolderDto {
                    key: format!("{source_id}:{folder_path}"),
                    source_id,
                    source_label,
                    folder_path,
                    display_name,
                    game_count: acc.game_count,
                    mod_count: acc.mod_count,
                    total_bytes: acc.total_bytes,
                    platforms: acc.platforms.into_iter().collect(),
                });
            }

            Ok(out)
        }
    })
    .await??;

    Ok(Json(out))
}

/// POST `/api/sync/manifest` — build a filtered ROM sync manifest.
pub async fn post_sync_manifest(
    State(state): State<AppState>,
    Json(req): Json<SyncManifestRequest>,
) -> Result<Json<SyncManifestDto>, AppError> {
    build_manifest(state, req).await
}

/// GET `/api/sync/manifest` — query-parameter variant of sync manifest.
pub async fn get_sync_manifest(
    State(state): State<AppState>,
    Query(q): Query<SyncManifestQuery>,
) -> Result<Json<SyncManifestDto>, AppError> {
    let platforms: Vec<String> = q
        .platform
        .as_deref()
        .map(|s| {
            s.split(',')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let folders: Vec<String> = q
        .folder
        .as_deref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .into_iter()
        .collect();

    let game_ids: Vec<i64> = q
        .ids
        .as_deref()
        .map(|s| {
            s.split(',')
                .filter_map(|p| p.trim().parse::<i64>().ok())
                .collect()
        })
        .unwrap_or_default();

    let explicit_all = q.all.unwrap_or(false);
    let all = explicit_all || (platforms.is_empty() && folders.is_empty() && game_ids.is_empty());

    build_manifest(
        state,
        SyncManifestRequest {
            all,
            platforms,
            folders,
            game_ids,
            kind: q.kind,
        },
    )
    .await
}

async fn build_manifest(
    state: AppState,
    req: SyncManifestRequest,
) -> Result<Json<SyncManifestDto>, AppError> {
    let kind = match req.kind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => KindFilter::parse(raw)
            .ok_or_else(|| AppError::bad_request(format!("unknown kind filter: {raw}")))?,
        None => KindFilter::GamesOnly,
    };

    let manifest = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || -> anyhow::Result<SyncManifestDto> {
            let vault_id = discovery::ensure_vault_id(&db);
            let platforms: HashMap<i64, (String, String)> = kivotos_core::db::platforms::list(&db)?
                .into_iter()
                .map(|p| (p.id, (p.key, p.display_name)))
                .collect();

            let selected_platforms: HashSet<String> = req
                .platforms
                .iter()
                .map(|p| p.trim().to_ascii_lowercase())
                .filter(|p| !p.is_empty())
                .collect();
            let selected_folders: Vec<(i64, String)> = req
                .folders
                .iter()
                .filter_map(|f| parse_folder_key(f))
                .collect();
            let selected_ids: HashSet<i64> = req.game_ids.iter().copied().collect();

            // Fetch all items once so explicitly picked `game_ids` work even if they are mods.
            let all_items = kivotos_core::db::games::list_all_for_sync(&db, KindFilter::All)?;

            let mut items = Vec::new();
            let mut total_bytes: i64 = 0;

            for g in all_items {
                let eff_kind = g.effective_kind();
                let kind_ok = match kind {
                    KindFilter::GamesOnly => eff_kind == ItemKind::Game,
                    KindFilter::ModsOnly => eff_kind == ItemKind::Mod,
                    KindFilter::All => true,
                };

                let (plat_key, plat_name) = platforms
                    .get(&g.effective_platform_id())
                    .cloned()
                    .unwrap_or_else(|| ("archive-unknown".to_string(), "Unknown".to_string()));

                let folder_path = parent_folder_path(&g.relative_path);

                let by_id = selected_ids.contains(&g.id);
                let by_all = req.all && kind_ok;
                let by_platform = kind_ok && selected_platforms.contains(&plat_key.to_ascii_lowercase());
                let by_folder = kind_ok
                    && selected_folders
                        .iter()
                        .any(|(sid, target)| *sid == g.source_id && folder_matches(&folder_path, target));

                if !(by_id || by_all || by_platform || by_folder) {
                    continue;
                }

                total_bytes += g.size_bytes.max(0);
                items.push(SyncManifestItemDto {
                    id: g.id,
                    source_id: g.source_id,
                    folder_path,
                    relative_path: g.relative_path,
                    file_name: g.file_name,
                    display_title: g.display_title,
                    extension: g.extension,
                    size_bytes: g.size_bytes,
                    platform_key: plat_key,
                    platform_name: plat_name,
                    item_kind: eff_kind,
                    mod_type: if eff_kind == ItemKind::Mod {
                        g.mod_type
                    } else {
                        None
                    },
                });
            }

            items.sort_by(|a, b| {
                a.platform_key
                    .cmp(&b.platform_key)
                    .then_with(|| a.display_title.to_lowercase().cmp(&b.display_title.to_lowercase()))
                    .then_with(|| a.file_name.cmp(&b.file_name))
            });

            Ok(SyncManifestDto {
                vault_id,
                generated_at: OffsetDateTime::now_utc(),
                total_items: items.len(),
                total_bytes,
                items,
            })
        }
    })
    .await??;

    Ok(Json(manifest))
}
