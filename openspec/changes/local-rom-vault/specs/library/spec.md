## ADDED Requirements

### Requirement: Source folder registry

The system SHALL persist a registry of source folders (local drives or network shares via UNC/SMB paths) that the user can add to, list, and remove at any time. A source MUST have a kind, an absolute path, an optional label, and timestamps (`added_at`, `last_scan_at`).

#### Scenario: Add a local folder as a source
- **WHEN** the user submits a new source with path `D:\ROMs\Nintendo`
- **THEN** the system validates the path is absolute and reachable, persists it as a source of kind `local`, and records `added_at = now`
- **AND** `last_scan_at` remains null until the first scan completes

#### Scenario: Add a network share as a source
- **WHEN** the user submits a UNC path like `\\nas\roms`
- **THEN** the system persists it as a source of kind `smb` (or `unc`) and treats it identically to a local source for scanning

#### Scenario: Reject an unreachable source
- **WHEN** the submitted path does not exist or is not readable
- **THEN** the system returns an error and does not persist the source

#### Scenario: Remove a source
- **WHEN** the user removes a source
- **THEN** all games indexed from that source are removed from the catalog, but files on disk are left untouched

---

### Requirement: ROM detection by extension

The scanner SHALL walk each source folder recursively and identify candidate game files by their file extension against a known extension→platform mapping. Files whose extension is not recognized MUST be skipped silently.

#### Scenario: Detect a Game Boy Advance ROM
- **WHEN** the scanner encounters `Pokemon Emerald.gba`
- **THEN** the file is indexed as a game with platform = Game Boy Advance, extension = `.gba`

#### Scenario: Skip non-ROM files
- **WHEN** the scanner encounters `README.txt` or `metadata.json`
- **THEN** the file is skipped and not indexed

#### Scenario: Treat archives as single ROM entries
- **WHEN** the scanner encounters `Super Mario World.zip`
- **THEN** the file is indexed as a single game (the archive is not extracted); its platform is inferred from a typical ROM extension contained in its name if present, otherwise it is left as `Unknown`

---

### Requirement: Platform mapping

The system SHALL ship a static, code-defined mapping from file extension to platform. Each platform MUST have a stable `key` (e.g. `nintendo-3ds`), a human `display_name` (e.g. `Nintendo 3DS`), and an accent `color` used by the UI for placeholder tiles.

#### Scenario: Mapping covers common consoles
- **WHEN** the system starts
- **THEN** the mapping includes at least: GB (`.gb`), GBC (`.gbc`), GBA (`.gba`), NES (`.nes`, `.fds`), SNES (`.sfc`, `.smc`), N64 (`.n64`, `.z64`, `.v64`), DS (`.nds`), 3DS (`.3ds`, `.cia`, `.cxi`), GameCube (`.gcm`), Wii (`.wbfs`, `.wad`), PS1 (`.pbp`, plus `.bin/.cue/.img` pairs), PSP (`.cso`), and a generic fallback for `.iso`/`.chd`.

---

### Requirement: Platform resolution for ambiguous extensions

For extensions shared across consoles (notably `.iso`, `.chd`, `.bin/.cue`), the system SHALL resolve the platform by inspecting the parent folder name against a configurable list of folder-name hints (e.g. `/PS2/`, `/Wii/`, `/GameCube/`). If no hint matches, the file MUST be classified into a generic `Console CD` platform and SHALL be reclassifiable manually later.

#### Scenario: Resolve .iso by folder name
- **WHEN** the scanner encounters `/ROMs/PS2/Final Fantasy X.iso`
- **THEN** the file is indexed with platform = PlayStation 2, because the parent folder name contains the hint `PS2`

#### Scenario: Fall back to generic CD platform
- **WHEN** the scanner encounters `/downloads/game.iso` with no recognizable folder hint
- **THEN** the file is indexed with platform = `Console CD` (generic)

---

### Requirement: Filename → display title cleaning

For every indexed file the system SHALL compute a human-readable `display_title` separate from the on-disk `file_name`. The cleaning routine MUST strip the file extension, remove region/revision tags in parentheses (`(USA)`, `(Europe)`, `(Rev 1)`), remove bracket tags (`[!]`, `[b1]`, `[a1]`), strip a leading numeric index (`1234 - `), collapse repeated whitespace, and trim.

#### Scenario: Clean a No-Intro filename
- **WHEN** the scanner encounters `Super Mario World (USA).sfc`
- **THEN** `file_name` = `Super Mario World (USA).sfc` and `display_title` = `Super Mario World`

#### Scenario: Clean a numbered NDS dump
- **WHEN** the scanner encounters `1234 - Pokémon Diamond (J) [!].nds`
- **THEN** `display_title` = `Pokémon Diamond`

---

### Requirement: Manual platform override

Each game SHALL store an optional `platform_override` field. When set, the UI and API MUST report the overridden platform instead of the auto-detected one; when null, the auto-detected platform MUST be used.

#### Scenario: User reclassifies a generic CD ROM
- **WHEN** a game with auto-platform `Console CD` is manually set to `PlayStation 2`
- **THEN** subsequent API responses report its effective platform as `PlayStation 2`, while the original auto-detected value is preserved for reference

---

### Requirement: Scan lifecycle and deduplication

A scan SHALL be triggered explicitly (no filesystem watcher in this version). Re-scanning a source MUST update existing entries (matching by `source_id` + `relative_path`), add new entries, and remove entries whose files no longer exist. The same file reachable from two different sources SHALL be indexed as two separate games (no cross-source dedup in this version).

#### Scenario: Rescan reflects filesystem changes
- **WHEN** a source is re-scanned after the user added 5 new ROMs and deleted 2
- **THEN** 5 new games appear in the catalog, 2 missing games disappear, and existing unchanged games are left untouched (their `last_downloaded_at` and `platform_override` are preserved)

#### Scenario: Manual rescan via UI
- **WHEN** the user clicks "Re-scan" on a source (or all sources) in the UI
- **THEN** the scan runs to completion and `last_scan_at` is updated for the affected source(s)

---

### Requirement: SQLite persistence

All library state SHALL live in a single SQLite database file under the user data directory. The schema MUST include `sources`, `platforms`, and `games` tables. Migrations SHALL be applied automatically on startup.

#### Scenario: Fresh start creates schema
- **WHEN** the application starts for the first time with no existing database file
- **THEN** the database is created and all migrations applied so the app is ready to use immediately

#### Scenario: Effective platform query
- **WHEN** the catalog is queried for a game's platform
- **THEN** the result is `COALESCE(games.platform_override, games.platform_id)`, so overrides take precedence automatically
