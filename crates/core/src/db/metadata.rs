//! Game metadata repository (enriched scraped data).

use anyhow::Result;
use rusqlite::OptionalExtension;
use time::OffsetDateTime;

use crate::db::fmt_ts;
use crate::db::parse_ts;
use crate::db::Database;
use crate::domain::GameMetadata;

fn row_to_metadata(row: &rusqlite::Row<'_>) -> rusqlite::Result<GameMetadata> {
    let scraped: String = row.get("scraped_at")?;
    Ok(GameMetadata {
        game_id: row.get("game_id")?,
        screenscraper_id: row.get("screenscraper_id")?,
        sgdb_id: row.get("sgdb_id")?,
        title: row.get("title")?,
        synopsis: row.get("synopsis")?,
        developer: row.get("developer")?,
        publisher: row.get("publisher")?,
        genres: row.get("genres")?,
        release_date: row.get("release_date")?,
        rating: row.get("rating")?,
        players: row.get("players")?,
        cover_url: row.get("cover_url")?,
        background_url: row.get("background_url")?,
        logo_url: row.get("logo_url")?,
        scraped_at: parse_ts(&scraped).unwrap_or_else(OffsetDateTime::now_utc),
    })
}

/// Look up metadata for a game. `None` if the game was never scraped.
pub fn get(db: &Database, game_id: i64) -> Result<Option<GameMetadata>> {
    let row = db.with_conn(|conn| {
        conn.query_row(
            "SELECT game_id, screenscraper_id, sgdb_id, title, synopsis,
                    developer, publisher, genres, release_date, rating,
                    players, cover_url, background_url, logo_url, scraped_at
             FROM game_metadata WHERE game_id = ?1",
            rusqlite::params![game_id],
            row_to_metadata,
        )
        .optional()
    })?;
    Ok(row)
}

/// Insert or replace the metadata row for a game.
pub fn upsert(db: &Database, meta: &GameMetadata) -> Result<()> {
    let now = fmt_ts(meta.scraped_at);
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO game_metadata
               (game_id, screenscraper_id, sgdb_id, title, synopsis,
                developer, publisher, genres, release_date, rating,
                players, cover_url, background_url, logo_url, scraped_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
             ON CONFLICT(game_id) DO UPDATE SET
               screenscraper_id = excluded.screenscraper_id,
               sgdb_id          = excluded.sgdb_id,
               title            = excluded.title,
               synopsis         = excluded.synopsis,
               developer        = excluded.developer,
               publisher        = excluded.publisher,
               genres           = excluded.genres,
               release_date     = excluded.release_date,
               rating           = excluded.rating,
               players          = excluded.players,
               cover_url        = excluded.cover_url,
               background_url   = excluded.background_url,
               logo_url         = excluded.logo_url,
               scraped_at       = excluded.scraped_at",
            rusqlite::params![
                meta.game_id,
                meta.screenscraper_id,
                meta.sgdb_id,
                meta.title,
                meta.synopsis,
                meta.developer,
                meta.publisher,
                meta.genres,
                meta.release_date,
                meta.rating,
                meta.players,
                meta.cover_url,
                meta.background_url,
                meta.logo_url,
                now,
            ],
        )?;
        Ok::<(), rusqlite::Error>(())
    })?;
    Ok(())
}

/// Count games that have metadata.
pub fn count_scraped(db: &Database) -> Result<i64> {
    let n = db.with_conn(|conn| {
        conn.query_row("SELECT COUNT(*) FROM game_metadata", [], |row| row.get(0))
    })?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_and_get_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        // games table needs a row for the FK (cascade delete)
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO sources (kind, path, added_at) VALUES ('local', '/tmp/x', '2026-01-01T00:00:00Z')",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO games (source_id, relative_path, file_name, display_title, extension,
                                    size_bytes, platform_id, discovered_at)
                 VALUES (1, 'a.gba', 'a.gba', 'A', '.gba', 10, 1, '2026-01-01T00:00:00Z')",
                [],
            )
            .unwrap();
        });

        let meta = GameMetadata {
            game_id: 1,
            screenscraper_id: Some(42),
            sgdb_id: Some(7),
            title: Some("Alpha".to_string()),
            synopsis: Some("desc".to_string()),
            developer: None,
            publisher: None,
            genres: None,
            release_date: None,
            rating: None,
            players: None,
            cover_url: None,
            background_url: None,
            logo_url: None,
            scraped_at: OffsetDateTime::now_utc(),
        };
        upsert(&db, &meta).unwrap();
        let got = get(&db, 1).unwrap().unwrap();
        assert_eq!(got.screenscraper_id, Some(42));
        assert_eq!(got.title.as_deref(), Some("Alpha"));
        assert!(got.is_scraped());
        assert_eq!(count_scraped(&db).unwrap(), 1);
    }
}
