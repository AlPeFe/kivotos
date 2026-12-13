-- Kivotos mods vs games separation & parent-game linking (v3).

ALTER TABLE games ADD COLUMN item_kind TEXT NOT NULL DEFAULT 'game';
ALTER TABLE games ADD COLUMN item_kind_override TEXT;
ALTER TABLE games ADD COLUMN mod_type TEXT;
ALTER TABLE games ADD COLUMN parent_game_id INTEGER REFERENCES games(id) ON DELETE SET NULL;
ALTER TABLE games ADD COLUMN parent_game_locked INTEGER NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_games_item_kind ON games (item_kind);
CREATE INDEX IF NOT EXISTS idx_games_parent_game ON games (parent_game_id);
