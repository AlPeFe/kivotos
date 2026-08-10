-- Kivotos metadata & settings schema (v2).

-- Key/value settings store for provider configuration
-- (ScreenScraper dev credentials, SteamGridDB API key, region/langue).
CREATE TABLE IF NOT EXISTS settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Enriched metadata for a game, fetched from ScreenScraper / SteamGridDB.
CREATE TABLE IF NOT EXISTS game_metadata (
    game_id          INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    screenscraper_id INTEGER,
    sgdb_id          INTEGER,
    title            TEXT,
    synopsis         TEXT,
    developer        TEXT,
    publisher        TEXT,
    genres           TEXT,
    release_date     TEXT,
    rating           REAL,
    players          TEXT,
    cover_url        TEXT,
    background_url   TEXT,
    logo_url         TEXT,
    scraped_at       TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_game_metadata_scraped ON game_metadata (scraped_at);
