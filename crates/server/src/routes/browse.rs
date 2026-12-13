//! Browse (read-only, public) routes.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use kivotos_core::db::games::KindFilter;
use kivotos_core::domain::{Game, ItemKind};

use crate::AppState;
use crate::routes::AppError;

#[derive(Deserialize)]
pub struct GamesQuery {
    pub platform: Option<String>,
    /// Filter by item kind: `game` (default), `mod`, or `all`.
    pub kind: Option<String>,
    /// Filter mods linked to a specific base game id.
    pub parent_game_id: Option<i64>,
    pub q: Option<String>,
    pub page: Option<i64>,
    #[serde(rename = "pageSize")]
    pub page_size: Option<i64>,
}

#[derive(Serialize)]
pub struct PlatformDto {
    pub id: i64,
    pub key: String,
    pub display_name: String,
    pub color: String,
    pub game_count: i64,
    pub mod_count: i64,
    /// True for virtual shelves (e.g. Pokémon, Mods) that are not real platform rows.
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_collection: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Serialize)]
pub struct GameSummaryDto {
    pub id: i64,
    pub display_title: String,
    pub file_name: String,
    pub platform_key: String,
    pub platform_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
}

#[derive(Serialize)]
pub struct GameDto {
    pub id: i64,
    pub source_id: i64,
    pub display_title: String,
    pub file_name: String,
    pub extension: String,
    pub size_bytes: i64,
    pub platform: PlatformSummaryDto,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_downloaded_at: Option<OffsetDateTime>,
    /// Effective kind: `"game"` or `"mod"`.
    pub item_kind: ItemKind,
    /// Optional mod subtype (`"patch"`, `"romhack"`, `"translation"`, `"mod"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mod_type: Option<String>,
    /// Linked base game id (when this item is a mod).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_game_id: Option<i64>,
    /// Linked base game summary (populated for mods).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_game: Option<GameSummaryDto>,
    /// Number of mods linked to this video game.
    pub mod_count: i64,
    /// Available mods for this video game (populated on `GET /api/games/{id}`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mods: Option<Vec<GameDto>>,
    /// Scraped metadata (populated on both listings and detail).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<kivotos_core::domain::GameMetadata>,
}

#[derive(Serialize, Clone)]
pub struct PlatformSummaryDto {
    pub id: i64,
    pub key: String,
    pub display_name: String,
    pub color: String,
}

#[derive(Serialize)]
pub struct GamesPage {
    pub items: Vec<GameDto>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

pub async fn list_platforms(
    State(state): State<AppState>,
) -> Result<Json<Vec<PlatformDto>>, AppError> {
    let (platforms, pokemon_count, total_mods, show_pokemon) = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || {
            let platforms = kivotos_core::db::platforms::list_with_counts(&db)?;
            let show_pokemon = kivotos_core::db::settings::get_bool(
                &db,
                kivotos_core::db::settings::keys::SHOW_POKEMON_COLLECTION,
                true,
            )?;
            let pokemon = if show_pokemon {
                kivotos_core::db::games::count_by_title_patterns(
                    &db,
                    kivotos_core::platform::POKEMON_TITLE_PATTERNS,
                )?
            } else {
                0
            };
            let mods = kivotos_core::db::games::count_mods(&db)?;
            Ok::<_, anyhow::Error>((platforms, pokemon, mods, show_pokemon))
        }
    })
    .await??;

    let mut out = Vec::new();
    if show_pokemon {
        let pk_spec = kivotos_core::platform::POKEMON_COLLECTION_SPEC;
        out.push(PlatformDto {
            id: 0,
            key: pk_spec.key.to_string(),
            display_name: pk_spec.display_name.to_string(),
            color: pk_spec.color.to_string(),
            game_count: pokemon_count,
            mod_count: 0,
            is_collection: true,
        });
    }

    if total_mods > 0 {
        let mod_spec = kivotos_core::platform::MODS_COLLECTION_SPEC;
        out.push(PlatformDto {
            id: -1,
            key: mod_spec.key.to_string(),
            display_name: mod_spec.display_name.to_string(),
            color: mod_spec.color.to_string(),
            game_count: total_mods,
            mod_count: total_mods,
            is_collection: true,
        });
    }

    out.extend(platforms.into_iter().map(|p| PlatformDto {
        id: p.id,
        key: p.key,
        display_name: p.display_name,
        color: p.color,
        game_count: p.game_count.unwrap_or(0),
        mod_count: p.mod_count.unwrap_or(0),
        is_collection: false,
    }));
    Ok(Json(out))
}

pub async fn list_games(
    State(state): State<AppState>,
    Query(q): Query<GamesQuery>,
) -> Result<Json<GamesPage>, AppError> {
    list_items_inner(state, q, None).await
}

pub async fn list_mods(
    State(state): State<AppState>,
    Query(q): Query<GamesQuery>,
) -> Result<Json<GamesPage>, AppError> {
    list_items_inner(state, q, Some(KindFilter::ModsOnly)).await
}

async fn list_items_inner(
    state: AppState,
    q: GamesQuery,
    forced_kind: Option<KindFilter>,
) -> Result<Json<GamesPage>, AppError> {
    let page = q.page.unwrap_or(1).max(1);
    let page_size = q.page_size.unwrap_or(50).clamp(1, 500);

    let is_pokemon_collection = matches!(
        q.platform.as_deref(),
        Some("pokemon" | "pokémon" | "Pokemon" | "Pokémon")
    );
    let is_mods_collection = matches!(q.platform.as_deref(), Some("mods" | "Mods"));

    let kind = if let Some(fk) = forced_kind {
        fk
    } else if let Some(raw) = q.kind.as_deref().filter(|s| !s.is_empty()) {
        KindFilter::parse(raw)
            .ok_or_else(|| AppError::bad_request(format!("unknown kind filter: {raw}")))?
    } else if is_mods_collection || q.parent_game_id.is_some() {
        KindFilter::ModsOnly
    } else {
        KindFilter::GamesOnly
    };

    let platform_filter = match &q.platform {
        Some(key) if !key.is_empty() && !is_pokemon_collection && !is_mods_collection => {
            let key_for_db = key.clone();
            let key_for_err = key.clone();
            let db = state.db.clone();
            let id = tokio::task::spawn_blocking(move || {
                kivotos_core::db::platforms::id_by_key(&db, &key_for_db)
            })
            .await??
            .ok_or_else(|| AppError::not_found(format!("unknown platform: {key_for_err}")))?;
            Some(id)
        }
        _ => None,
    };

    let (games, total) = tokio::task::spawn_blocking({
        let db = state.db.clone();
        let search = q.q.clone();
        let parent_id = q.parent_game_id;
        move || {
            if is_pokemon_collection {
                kivotos_core::db::games::list_by_title_patterns_filtered(
                    &db,
                    kivotos_core::platform::POKEMON_TITLE_PATTERNS,
                    kind,
                    search.as_deref(),
                    page,
                    page_size,
                )
            } else {
                kivotos_core::db::games::list_filtered(
                    &db,
                    platform_filter,
                    kind,
                    parent_id,
                    search.as_deref(),
                    page,
                    page_size,
                )
            }
        }
    })
    .await??;

    let dtos = hydrate_games(&state, games).await?;

    Ok(Json(GamesPage {
        items: dtos,
        total,
        page,
        page_size,
    }))
}

pub async fn list_game_mods(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<GameDto>>, AppError> {
    let exists = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::games::get(&db, id)
    })
    .await??
    .is_some();
    if !exists {
        return Err(AppError::not_found(format!("game {id} not found")));
    }

    let mods = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::games::list_mods_for_game(&db, id)
    })
    .await??;

    let dtos = hydrate_games(&state, mods).await?;
    Ok(Json(dtos))
}

pub async fn get_game(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<GameDto>, AppError> {
    let game = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::games::get(&db, id)
    })
    .await??
    .ok_or_else(|| AppError::not_found(format!("game {id} not found")))?;

    let is_game = game.effective_kind() == ItemKind::Game;

    let mut hydrated = hydrate_games(&state, vec![game]).await?;
    let mut dto = hydrated
        .pop()
        .ok_or_else(|| AppError::internal("failed to hydrate game"))?;

    if is_game {
        let mods = tokio::task::spawn_blocking({
            let db = state.db.clone();
            move || kivotos_core::db::games::list_mods_for_game(&db, id)
        })
        .await??;
        let mod_dtos = hydrate_games(&state, mods).await?;
        dto.mod_count = mod_dtos.len() as i64;
        dto.mods = Some(mod_dtos);
    }

    Ok(Json(dto))
}

/// Batch-hydrate a list of `Game` rows with platform summaries, metadata
/// (covers, titles, ratings), linked mod counts, and parent-game summaries
/// in a single blocking DB pass (zero N+1 queries).
async fn hydrate_games(state: &AppState, games: Vec<Game>) -> Result<Vec<GameDto>, AppError> {
    if games.is_empty() {
        return Ok(Vec::new());
    }

    let db = state.db.clone();
    tokio::task::spawn_blocking(move || -> Result<Vec<GameDto>, AppError> {
        let platforms: HashMap<i64, PlatformSummaryDto> =
            kivotos_core::db::platforms::list(&db)?
                .into_iter()
                .map(|p| {
                    (
                        p.id,
                        PlatformSummaryDto {
                            id: p.id,
                            key: p.key,
                            display_name: p.display_name,
                            color: p.color,
                        },
                    )
                })
                .collect();

        let ids: Vec<i64> = games.iter().map(|g| g.id).collect();
        let mut metadata_map = kivotos_core::db::metadata::get_many(&db, &ids)?;
        let mod_counts = kivotos_core::db::games::mod_counts_by_parent(&db, &ids)?;

        // Collect unique parent_game_ids referenced by any mods in this batch.
        let mut parent_ids: Vec<i64> = games
            .iter()
            .filter_map(|g| g.parent_game_id)
            .collect();
        parent_ids.sort_unstable();
        parent_ids.dedup();

        let parent_meta_map = if !parent_ids.is_empty() {
            kivotos_core::db::metadata::get_many(&db, &parent_ids)?
        } else {
            HashMap::new()
        };

        let mut parent_summaries: HashMap<i64, GameSummaryDto> = HashMap::new();
        for pid in parent_ids {
            if let Some(pg) = kivotos_core::db::games::get(&db, pid)? {
                let plat = platforms.get(&pg.effective_platform_id());
                let cover_url = parent_meta_map
                    .get(&pid)
                    .and_then(|m| m.cover_url.clone());
                parent_summaries.insert(
                    pid,
                    GameSummaryDto {
                        id: pg.id,
                        display_title: pg.display_title,
                        file_name: pg.file_name,
                        platform_key: plat.map(|p| p.key.clone()).unwrap_or_default(),
                        platform_name: plat.map(|p| p.display_name.clone()).unwrap_or_default(),
                        cover_url,
                    },
                );
            }
        }

        let mut out = Vec::with_capacity(games.len());
        for g in games {
            let pid = g.effective_platform_id();
            let plat = platforms
                .get(&pid)
                .cloned()
                .ok_or_else(|| AppError::internal("platform row missing"))?;
            let eff_kind = g.effective_kind();
            let mod_count = if eff_kind == ItemKind::Game {
                *mod_counts.get(&g.id).unwrap_or(&0)
            } else {
                0
            };
            let parent_game = g.parent_game_id.and_then(|parent_id| {
                parent_summaries.get(&parent_id).map(|s| GameSummaryDto {
                    id: s.id,
                    display_title: s.display_title.clone(),
                    file_name: s.file_name.clone(),
                    platform_key: s.platform_key.clone(),
                    platform_name: s.platform_name.clone(),
                    cover_url: s.cover_url.clone(),
                })
            });

            out.push(GameDto {
                id: g.id,
                source_id: g.source_id,
                display_title: g.display_title,
                file_name: g.file_name,
                extension: g.extension,
                size_bytes: g.size_bytes,
                platform: plat,
                last_downloaded_at: g.last_downloaded_at,
                item_kind: eff_kind,
                mod_type: if eff_kind == ItemKind::Mod {
                    g.mod_type
                } else {
                    None
                },
                parent_game_id: if eff_kind == ItemKind::Mod {
                    g.parent_game_id
                } else {
                    None
                },
                parent_game,
                mod_count,
                mods: None,
                metadata: metadata_map.remove(&g.id),
            });
        }
        Ok(out)
    })
    .await?
}
