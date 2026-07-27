-- Kivotos initial schema.

CREATE TABLE IF NOT EXISTS sources (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    kind           TEXT    NOT NULL,
    path           TEXT    NOT NULL UNIQUE,
    label          TEXT,
    added_at       TEXT    NOT NULL,
    last_scan_at   TEXT
);

CREATE TABLE IF NOT EXISTS platforms (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    key           TEXT    NOT NULL UNIQUE,
    display_name  TEXT    NOT NULL,
    color         TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS games (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id            INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    relative_path        TEXT    NOT NULL,
    file_name            TEXT    NOT NULL,
    display_title        TEXT    NOT NULL,
    extension            TEXT    NOT NULL,
    size_bytes           INTEGER NOT NULL,
    platform_id          INTEGER NOT NULL REFERENCES platforms(id),
    platform_override    INTEGER REFERENCES platforms(id),
    last_downloaded_at   TEXT,
    discovered_at        TEXT    NOT NULL,
    UNIQUE (source_id, relative_path)
);

CREATE INDEX IF NOT EXISTS idx_games_platform   ON games (platform_id);
CREATE INDEX IF NOT EXISTS idx_games_title       ON games (display_title);
CREATE INDEX IF NOT EXISTS idx_games_downloaded  ON games (last_downloaded_at);
