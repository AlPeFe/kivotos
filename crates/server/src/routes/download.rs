//! ROM streaming download endpoint with full HTTP range support and
//! completion-tracked timestamp updates.

use std::path::PathBuf;

use axum::{
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use tokio::io::{AsyncSeekExt, SeekFrom};
use tokio_util::io::ReaderStream;

use crate::AppState;
use crate::routes::AppError;

/// HTTP buffer size for streaming (64 KiB).
const CHUNK: usize = 64 * 1024;

pub async fn download_rom(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    request_headers: HeaderMap,
) -> Result<Response, AppError> {
    // 1. Look up the game row + resolve absolute path (on a blocking task).
    let resolved = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || -> anyhow::Result<Option<(String, PathBuf)>> {
            let game = match kivotos_core::db::games::get(&db, id)? {
                Some(g) => g,
                None => return Ok(None),
            };
            let source = match kivotos_core::db::sources::get(&db, game.source_id)? {
                Some(s) => s,
                None => return Ok(None),
            };
            let mut abs = source.path.clone();
            abs.push(&game.relative_path);
            Ok(Some((game.file_name, abs)))
        }
    })
    .await??;

    let (file_name, abs_path) = match resolved {
        Some(x) => x,
        None => return Err(AppError::not_found(format!("game {id} not found"))),
    };

    // 2. Verify the file exists on disk.
    let meta = match tokio::fs::metadata(&abs_path).await {
        Ok(m) => m,
        Err(_) => {
            return Err(AppError::gone(format!(
                "file for game {id} no longer exists on disk"
            )));
        }
    };
    let size = meta.len();

    // 3. Parse Range header (if any).
    let range_opt = request_headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_range);

    let (start, end, status) = match range_opt {
        Some(r) => {
            // Validate and clamp.
            if r.start >= size {
                return Err(AppError::bad_request(format!(
                    "range start {} exceeds file size {}",
                    r.start, size
                )));
            }
            let end = r.end.unwrap_or(size - 1).min(size - 1);
            (r.start, end, StatusCode::PARTIAL_CONTENT)
        }
        None => (0, size - 1, StatusCode::OK),
    };
    let length = end - start + 1;

    // 4. Open and seek.
    let mut file = tokio::fs::File::open(&abs_path)
        .await
        .map_err(|e| AppError::internal(format!("failed to open ROM: {e}")))?;
    if start > 0 {
        file.seek(SeekFrom::Start(start))
            .await
            .map_err(|e| AppError::internal(format!("seek failed: {e}")))?;
    }

    // 5. Build headers.
    let disposition = format!(
        "attachment; filename=\"{}\"",
        file_name.replace('"', "")
    );

    // Take only `length` bytes from the underlying file. ReaderStream would
    // read until EOF; we wrap it in a take() adapter.
    let reader = tokio::io::AsyncReadExt::take(file, length);
    let stream = ReaderStream::with_capacity(reader, CHUNK);
    let body_raw = Body::from_stream(stream);
    let body = track_completion(body_raw, state.clone(), id);

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&length.to_string()).unwrap(),
    );
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(
        HeaderName::from_static("content-disposition"),
        HeaderValue::from_str(&disposition).unwrap(),
    );
    if status == StatusCode::PARTIAL_CONTENT {
        let cr = format!("bytes {start}-{end}/{size}");
        headers.insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&cr).unwrap(),
        );
    }

    Ok((status, headers, body).into_response())
}

/// Parsed `Range: bytes=` header.
struct ParsedRange {
    start: u64,
    end: Option<u64>,
}

fn parse_range(raw: &str) -> Option<ParsedRange> {
    let s = raw.strip_prefix("bytes=")?;
    let (start, end) = s.split_once('-')?;
    if start.is_empty() {
        // suffix range: bytes=-N (last N bytes)
        let n: u64 = end.parse().ok()?;
        return Some(ParsedRange {
            start: 0,
            end: Some(n.saturating_sub(1)),
        });
    }
    let start: u64 = start.parse().ok()?;
    let end: Option<u64> = if end.is_empty() {
        None
    } else {
        end.parse().ok()
    };
    Some(ParsedRange { start, end })
}

/// Wrap a body so that `games.last_downloaded_at` is updated only when the
/// stream finishes **without** an error or client disconnect.
fn track_completion(body: Body, state: AppState, game_id: i64) -> Body {
    use bytes::Bytes;
    use futures_util::StreamExt;
    use std::io;
    use tokio::sync::mpsc;
    use tokio_stream::wrappers::ReceiverStream;

    let (tx, rx) = mpsc::channel::<Result<Bytes, io::Error>>(8);
    let mut upstream = body.into_data_stream();

    tokio::spawn(async move {
        let mut errored = false;
        while let Some(chunk_result) = upstream.next().await {
            let mapped: Result<Bytes, io::Error> =
                chunk_result.map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()));
            if mapped.is_err() {
                errored = true;
            }
            if tx.send(mapped).await.is_err() {
                errored = true;
                break;
            }
        }
        if !errored {
            let db = state.db.clone();
            if let Err(e) =
                tokio::task::spawn_blocking(move || {
                    kivotos_core::db::games::touch_downloaded(&db, game_id)
                })
                .await
            {
                tracing::warn!(?e, "failed to await download-touch task");
            }
        } else {
            tracing::info!(
                game_id,
                "download stream aborted or errored; not updating timestamp"
            );
        }
    });

    let stream = ReceiverStream::new(rx);
    Body::from_stream(stream)
}

