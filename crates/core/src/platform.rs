//! Static platform catalog and the extension→platform resolver.
//!
//! The static [`PLATFORMS`] table is the single source of truth for the
//! platform list and their accent colors. The resolver inspects a file's
//! extension (and, when ambiguous, its parent folders) to pick a platform.

use std::path::Path;

use crate::domain::{PlatformKey, PlatformSpec};

/// The generic fallback platform for ambiguous optical-disc images
/// (`.iso`, `.chd`) whose console cannot be inferred from the extension alone.
pub const CONSOLE_CD: PlatformKey = PlatformKey::new("console-cd");

/// The fallback platform for archive files whose contained ROM type
/// could not be sniffed from the archive name.
pub const ARCHIVE_UNKNOWN: PlatformKey = PlatformKey::new("archive-unknown");

/// Virtual collection key for the Pokémon shelf.
///
/// This is NOT a real platform row in the DB — it's a computed "shelf" that
/// groups every indexed game whose title mentions Pokémon, regardless of the
/// source folder or console it came from.
pub const POKEMON_COLLECTION_KEY: &str = "pokemon";

/// Lowercased title patterns (SQL `LIKE` fragments) that mark a game as part
/// of the Pokémon collection. Both the accented and unaccented spellings are
/// covered because `LOWER()` in SQLite does not fold `É` to `e`, and dumps
/// use either convention.
pub const POKEMON_TITLE_PATTERNS: &[&str] = &["%pokemon%", "%pokémon%"];

/// Display metadata for the virtual Pokémon shelf.
pub const POKEMON_COLLECTION_SPEC: PlatformSpec = PlatformSpec {
    key: POKEMON_COLLECTION_KEY,
    display_name: "Pokémon",
    color: "#E3350D",
};

/// Virtual collection key for the Mods catalog.
pub const MODS_COLLECTION_KEY: &str = "mods";

/// Display metadata for the virtual Mods collection.
pub const MODS_COLLECTION_SPEC: PlatformSpec = PlatformSpec {
    key: MODS_COLLECTION_KEY,
    display_name: "Mods",
    color: "#c6b5ff",
};

/// Static catalog of platforms.
///
/// Order matters: this is the seed order for the `platforms` table.
pub static PLATFORM_SPECS: &[PlatformSpec] = &[
    PlatformSpec {
        key: "nintendo-game-boy",
        display_name: "Game Boy",
        color: "#9E2B25",
    },
    PlatformSpec {
        key: "nintendo-game-boy-color",
        display_name: "Game Boy Color",
        color: "#5B2C6F",
    },
    PlatformSpec {
        key: "nintendo-game-boy-advance",
        display_name: "Game Boy Advance",
        color: "#4B0082",
    },
    PlatformSpec {
        key: "nintendo-nes",
        display_name: "Nintendo Entertainment System",
        color: "#C0392B",
    },
    PlatformSpec {
        key: "nintendo-snes",
        display_name: "Super Nintendo",
        color: "#2E86C1",
    },
    PlatformSpec {
        key: "nintendo-64",
        display_name: "Nintendo 64",
        color: "#D4AC0D",
    },
    PlatformSpec {
        key: "nintendo-ds",
        display_name: "Nintendo DS",
        color: "#566573",
    },
    PlatformSpec {
        key: "nintendo-3ds",
        display_name: "Nintendo 3DS",
        color: "#7D3C98",
    },
    PlatformSpec {
        key: "nintendo-gamecube",
        display_name: "GameCube",
        color: "#196F3D",
    },
    PlatformSpec {
        key: "nintendo-wii",
        display_name: "Nintendo Wii",
        color: "#85929E",
    },
    PlatformSpec {
        key: "nintendo-wii-u",
        display_name: "Nintendo Wii U",
        color: "#16A085",
    },
    PlatformSpec {
        key: "sony-playstation",
        display_name: "PlayStation",
        color: "#1F618D",
    },
    PlatformSpec {
        key: "sony-playstation-2",
        display_name: "PlayStation 2",
        color: "#154360",
    },
    PlatformSpec {
        key: "sony-playstation-portable",
        display_name: "PlayStation Portable",
        color: "#0E6251",
    },
    PlatformSpec {
        key: "sega-genesis",
        display_name: "Sega Genesis / Mega Drive",
        color: "#6E2C00",
    },
    PlatformSpec {
        key: "sega-dreamcast",
        display_name: "Sega Dreamcast",
        color: "#FF6F00",
    },
    PlatformSpec {
        key: "console-cd",
        display_name: "Console CD (unspecified)",
        color: "#7F8C8D",
    },
    PlatformSpec {
        key: "archive-unknown",
        display_name: "Sin categoria",
        color: "#5D6D7E",
    },
];

/// Look up a static platform spec by its key.
pub fn find_spec(key: PlatformKey) -> Option<&'static PlatformSpec> {
    PLATFORM_SPECS.iter().find(|p| p.key == key.as_str())
}

/// Return the platform key for a file extension, if recognized.
///
/// `ext` should include the leading dot (e.g. `.gba`) and is matched
/// case-insensitively.
pub fn key_for_extension(ext: &str) -> Option<PlatformKey> {
    let lower = ext.to_ascii_lowercase();
    Some(match lower.as_str() {
        // Nintendo – cartridge
        ".gb" => PlatformKey::new("nintendo-game-boy"),
        ".gbc" => PlatformKey::new("nintendo-game-boy-color"),
        ".gba" => PlatformKey::new("nintendo-game-boy-advance"),
        ".nes" | ".fds" | ".unif" | ".unf" => PlatformKey::new("nintendo-nes"),
        ".smc" | ".sfc" => PlatformKey::new("nintendo-snes"),
        ".n64" | ".z64" | ".v64" => PlatformKey::new("nintendo-64"),
        ".nds" | ".ids" | ".app" => PlatformKey::new("nintendo-ds"),
        ".3ds" | ".cia" | ".cxi" | ".cci" => PlatformKey::new("nintendo-3ds"),
        // Nintendo – optical
        ".gcm" => PlatformKey::new("nintendo-gamecube"),
        ".wbfs" | ".wad" => PlatformKey::new("nintendo-wii"),
        ".wud" | ".wux" | ".rpx" => PlatformKey::new("nintendo-wii-u"),
        // Sony
        ".pbp" => PlatformKey::new("sony-playstation"),
        ".cso" => PlatformKey::new("sony-playstation-portable"),
        // Sega
        ".md" | ".smd" | ".gen" => PlatformKey::new("sega-genesis"),
        ".gdi" => PlatformKey::new("sega-dreamcast"),
        // Ambiguous optical disc – see `resolve`
        ".iso" | ".chd" => return None,
        // Ambiguous bin/cue – PlayStation by default (typical Redump use)
        // but folder hint can override in `resolve`.
        ".bin" | ".cue" | ".img" => return None,
        // Archives – handled separately in `resolve`
        ".zip" | ".7z" | ".rar" => return None,
        _ => return None,
    })
}

/// Folder-name hints used to disambiguate `.iso`/`.chd`/`.bin`/patches/etc.
///
/// Matched case-insensitively against any path segment.
static FOLDER_HINTS: &[(&str, PlatformKey)] = &[
    ("ps2", PlatformKey::new("sony-playstation-2")),
    ("psx", PlatformKey::new("sony-playstation")),
    ("ps1", PlatformKey::new("sony-playstation")),
    ("psp", PlatformKey::new("sony-playstation-portable")),
    ("gamecube", PlatformKey::new("nintendo-gamecube")),
    ("gc", PlatformKey::new("nintendo-gamecube")),
    ("wii u", PlatformKey::new("nintendo-wii-u")),
    ("wiiu", PlatformKey::new("nintendo-wii-u")),
    ("wii", PlatformKey::new("nintendo-wii")),
    ("dreamcast", PlatformKey::new("sega-dreamcast")),
    ("dc", PlatformKey::new("sega-dreamcast")),
    ("gba", PlatformKey::new("nintendo-game-boy-advance")),
    ("gbc", PlatformKey::new("nintendo-game-boy-color")),
    ("gb", PlatformKey::new("nintendo-game-boy")),
    ("nes", PlatformKey::new("nintendo-nes")),
    ("snes", PlatformKey::new("nintendo-snes")),
    ("n64", PlatformKey::new("nintendo-64")),
    ("nds", PlatformKey::new("nintendo-ds")),
    ("3ds", PlatformKey::new("nintendo-3ds")),
    ("genesis", PlatformKey::new("sega-genesis")),
    ("megadrive", PlatformKey::new("sega-genesis")),
];

/// Look up a platform key by sniffing a file path's parent folders.
///
/// Returns `Some` if any path segment (case-insensitive, with surrounding
/// word boundaries) matches a known hint.
pub fn key_from_folder(path: &Path) -> Option<PlatformKey> {
    for segment in path.iter().map(|s| s.to_string_lossy().to_lowercase()) {
        for (hint, key) in FOLDER_HINTS {
            if segment == *hint {
                return Some(*key);
            }
        }
    }
    None
}

/// Sniff the platform of an archive (`.zip`/`.7z`/`.rar`) by looking for a
/// known ROM extension inside its filename. Returns `None` if no hint found.
pub fn key_from_archive_name(file_name: &str) -> Option<PlatformKey> {
    let lower = file_name.to_ascii_lowercase();
    // crude substring scan; sufficient because ROM extensions are short and
    // fairly unique tokens like `.gba`, `.nds`, etc.
    for ext in [
        ".3ds", ".cia", ".nds", ".gba", ".gbc", ".gb", ".nes", ".fds", ".smc",
        ".sfc", ".n64", ".z64", ".v64", ".gcm", ".wbfs", ".wad", ".pbp", ".cso",
        ".md", ".gdi",
    ] {
        if lower.contains(ext) {
            return key_for_extension(ext);
        }
    }
    None
}

/// True if `ext` (with leading dot) is any kind of recognized ROM or archive
/// extension that the scanner should pick up.
pub fn is_rom_extension(ext: &str) -> bool {
    let lower = ext.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        ".gb"
            | ".gbc"
            | ".gba"
            | ".nes"
            | ".fds"
            | ".unif"
            | ".unf"
            | ".smc"
            | ".sfc"
            | ".n64"
            | ".z64"
            | ".v64"
            | ".nds"
            | ".ids"
            | ".app"
            | ".3ds"
            | ".cia"
            | ".cxi"
            | ".cci"
            | ".gcm"
            | ".wbfs"
            | ".wad"
            | ".wud"
            | ".wux"
            | ".rpx"
            | ".pbp"
            | ".cso"
            | ".md"
            | ".smd"
            | ".gen"
            | ".gdi"
            | ".iso"
            | ".chd"
            | ".bin"
            | ".cue"
            | ".img"
            | ".zip"
            | ".7z"
            | ".rar"
            | ".ips"
            | ".bps"
            | ".ups"
            | ".xdelta"
            | ".xdelta3"
            | ".vcdiff"
            | ".ppf"
            | ".rup"
    )
}

/// Resolve the platform for a file given its path and lowercased extension.
///
/// Resolution order:
///   1. direct extension map (`.gba` → Game Boy Advance)
///   2. archive name sniffing (`.zip` containing `.nds` → Nintendo DS)
///   3. folder-name hint (`/PS2/x.iso` → PlayStation 2)
///   4. fallback for ambiguous disc images → [`CONSOLE_CD`]
///   5. fallback for archives with no sniffable content → [`ARCHIVE_UNKNOWN`]
pub fn resolve(path: &Path, ext: &str) -> PlatformKey {
    let lower = ext.to_ascii_lowercase();

    if let Some(key) = key_for_extension(&lower) {
        return key;
    }

    let is_archive_or_patch = matches!(lower.as_str(), ".zip" | ".7z" | ".rar")
        || crate::mods::is_patch_extension(&lower);
    if is_archive_or_patch {
        if let Some(key) = path
            .file_name()
            .map(|s| s.to_string_lossy())
            .and_then(|n| key_from_archive_name(&n))
        {
            return key;
        }
        if crate::mods::is_patch_extension(&lower) {
            if let Some(key) = key_from_folder(path) {
                return key;
            }
        }
        return ARCHIVE_UNKNOWN;
    }

    if let Some(key) = key_from_folder(path) {
        return key;
    }

    // `.bin/.cue/.img` typical of PS1 Redump sets → default to PlayStation.
    if matches!(lower.as_str(), ".bin" | ".cue" | ".img") {
        return PlatformKey::new("sony-playstation");
    }

    CONSOLE_CD
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn direct_extension_resolution() {
        assert_eq!(
            resolve(&p("D:/roms/Pokemon Emerald.gba"), ".gba"),
            PlatformKey::new("nintendo-game-boy-advance")
        );
        assert_eq!(
            resolve(&p("D:/roms/Super Mario 64.z64"), ".z64"),
            PlatformKey::new("nintendo-64")
        );
        assert_eq!(
            resolve(&p("D:/roms/Animal Crossing.cia"), ".cia"),
            PlatformKey::new("nintendo-3ds")
        );
    }

    #[test]
    fn unknown_extension_is_not_a_rom() {
        assert!(!is_rom_extension(".txt"));
        assert!(!is_rom_extension(".json"));
        assert!(is_rom_extension(".gba"));
    }

    #[test]
    fn folder_hint_disambiguates_iso() {
        assert_eq!(
            resolve(&p("D:/ROMs/PS2/Final Fantasy X.iso"), ".iso"),
            PlatformKey::new("sony-playstation-2")
        );
        assert_eq!(
            resolve(&p("D:/ROMs/GameCube/Sunshine.iso"), ".iso"),
            PlatformKey::new("nintendo-gamecube")
        );
        assert_eq!(
            resolve(&p("/mnt/nas/PSP/Crisis Core.iso"), ".iso"),
            PlatformKey::new("sony-playstation-portable")
        );
    }

    #[test]
    fn iso_without_hint_falls_back_to_console_cd() {
        assert_eq!(
            resolve(&p("/downloads/random.iso"), ".iso"),
            CONSOLE_CD
        );
    }

    #[test]
    fn archive_sniffed_from_name() {
        // Archive name contains an embedded ROM extension → sniff its platform.
        assert_eq!(
            resolve(&p("D:/roms/Pokemon Diamond.nds.zip"), ".zip"),
            PlatformKey::new("nintendo-ds")
        );
        // Archive name with no embedded hint → archive-unknown fallback.
        assert_eq!(
            resolve(&p("D:/roms/random_backup.zip"), ".zip"),
            ARCHIVE_UNKNOWN
        );
    }

    #[test]
    fn archive_without_sniffable_name_is_unknown() {
        assert_eq!(
            resolve(&p("D:/roms/some backup.zip"), ".zip"),
            ARCHIVE_UNKNOWN
        );
    }

    #[test]
    fn bin_cue_defaults_to_playstation() {
        assert_eq!(
            resolve(&p("/roms/FF7/FF7.bin"), ".bin"),
            PlatformKey::new("sony-playstation")
        );
    }

    #[test]
    fn case_insensitive_extension() {
        assert_eq!(
            resolve(&p("D:/roms/X.GBA"), ".GBA"),
            PlatformKey::new("nintendo-game-boy-advance")
        );
    }

    #[test]
    fn find_returns_known_platform() {
        assert!(find_spec(PlatformKey::new("nintendo-3ds")).is_some());
        assert!(find_spec(PlatformKey::new("does-not-exist")).is_none());
    }
}
