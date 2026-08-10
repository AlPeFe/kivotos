//! Browse (read-only, public) routes.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::AppState;
use crate::routes::AppError;

#[derive(Deserialize)]
pub struct GamesQuery {
    pub platform: Option<String>,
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
    /// True for virtual shelves (e.g. Pokémon) that are not real platform rows.
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_collection: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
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
    /// Scraped metadata (populated on the game detail endpoint).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<kivotos_core::domain::GameMetadata>,
}

#[derive(Serialize)]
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

pub async fn list_platforms(State(state): State<AppState>) -> Result<Json<Vec<PlatformDto>>, AppError> {
    let platforms = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::platforms::list_with_counts(&db)
    })
    .await??;

    // Virtual shelves are computed, not stored. The Pokémon shelf leads the
    // list so it reads as the featured shelf of the library.
    let pokemon_count = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || {
            kivotos_core::db::games::count_by_title_patterns(
                &db,
                kivotos_core::platform::POKEMON_TITLE_PATTERNS,
            )
        }
    })
    .await??;

    let spec = kivotos_core::platform::POKEMON_COLLECTION_SPEC;
    let mut out = vec![PlatformDto {
        id: 0,
        key: spec.key.to_string(),
        display_name: spec.display_name.to_string(),
        color: spec.color.to_string(),
        game_count: pokemon_count,
        is_collection: true,
    }];
    out.extend(platforms.into_iter().map(|p| PlatformDto {
        id: p.id,
        key: p.key,
        display_name: p.display_name,
        color: p.color,
        game_count: p.game_count.unwrap_or(0),
        is_collection: false,
    }));
    Ok(Json(out))
}

pub async fn list_games(
    State(state): State<AppState>,
    Query(q): Query<GamesQuery>,
) -> Result<Json<GamesPage>, AppError> {
    let page = q.page.unwrap_or(1).max(1);
    let page_size = q.page_size.unwrap_or(50).clamp(1, 500);

    // Virtual collections (e.g. Pokémon) filter by title pattern instead of
    // a platform row.
    let is_pokemon_collection = matches!(
        q.platform.as_deref(),
        Some("pokemon" | "pokémon" | "Pokemon" | "Pokémon")
    );

    // Resolve platform filter (if any) to its id.
    let platform_filter = match &q.platform {
        Some(key) if !key.is_empty() && !is_pokemon_collection => {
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
        let q = q.q.clone();
        move || {
            if is_pokemon_collection {
                kivotos_core::db::games::list_by_title_patterns(
                    &db,
                    kivotos_core::platform::POKEMON_TITLE_PATTERNS,
                    q.as_deref(),
                    page,
                    page_size,
                )
            } else {
                match platform_filter {
                    Some(pid) => kivotos_core::db::games::list_by_platform(
                        &db, pid, q.as_deref(), page, page_size,
                    ),
                    None => kivotos_core::db::games::list_all(&db, q.as_deref(), page, page_size),
                }
            }
        }
    })
    .await??;

    let mut dtos = Vec::with_capacity(games.len());
    for g in games {
        let plat = resolve_platform_summary(&state, g.effective_platform_id()).await?;
        dtos.push(GameDto {
            id: g.id,
            source_id: g.source_id,
            display_title: g.display_title,
            file_name: g.file_name,
            extension: g.extension,
            size_bytes: g.size_bytes,
            platform: plat,
            last_downloaded_at: g.last_downloaded_at,
            metadata: None,
        });
    }

    Ok(Json(GamesPage {
        items: dtos,
        total,
        page,
        page_size,
    }))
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

    let plat = resolve_platform_summary(&state, game.effective_platform_id()).await?;

    let metadata = tokio::task::spawn_blocking({
        let db = state.db.clone();
        let gid = game.id;
        move || kivotos_core::db::metadata::get(&db, gid)
    })
    .await??;

    Ok(Json(GameDto {
        id: game.id,
        source_id: game.source_id,
        display_title: game.display_title,
        file_name: game.file_name,
        extension: game.extension,
        size_bytes: game.size_bytes,
        platform: plat,
        last_downloaded_at: game.last_downloaded_at,
        metadata,
    }))
}

async fn resolve_platform_summary(
    state: &AppState,
    platform_id: i64,
) -> Result<PlatformSummaryDto, AppError> {
    let p = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::platforms::get(&db, platform_id)
    })
    .await??
    .ok_or_else(|| AppError::internal("platform row missing"))?;
    Ok(PlatformSummaryDto {
        id: p.id,
        key: p.key,
        display_name: p.display_name,
        color: p.color,
    })
}
