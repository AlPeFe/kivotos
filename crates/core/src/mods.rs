//! Mod / ROM-hack classification and base-game linking heuristics.
//!
//! Kivotos indexes both base video games and mods (patch files such as `.ips` /
//! `.bps` / `.xdelta`, patched ROM hacks, fan translations, randomizers). This
//! module separates them automatically on scan and links each mod to its base
//! game when a confident match exists in the catalog. Users can override both
//! classification and parent-game linking manually; manual overrides are locked
//! across rescans.

use std::path::Path;

use crate::domain::{Game, ItemKind};
use crate::platform::{ARCHIVE_UNKNOWN, CONSOLE_CD};

/// Auto-detected classification for a scanned file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Classification {
    pub kind: ItemKind,
    pub mod_type: Option<&'static str>,
}

/// True if `ext` (with leading dot) is a dedicated ROM patch / mod format.
pub fn is_patch_extension(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        ".ips" | ".bps" | ".ups" | ".xdelta" | ".xdelta3" | ".vcdiff" | ".ppf" | ".rup"
    )
}

/// Classify a file as a base `Game` or a `Mod` (with an optional `mod_type`).
pub fn classify(path: &Path, file_name: &str, ext: &str) -> Classification {
    classify_with_keywords(path, file_name, ext, &[])
}

/// Classify a file as a base `Game` or a `Mod`, also considering optional
/// user-configured folder keywords (lowercased folder names).
pub fn classify_with_keywords(
    path: &Path,
    file_name: &str,
    ext: &str,
    extra_folder_keywords: &[String],
) -> Classification {
    // 1. Dedicated patch extensions are always mods.
    if is_patch_extension(ext) {
        let lower_name = file_name.to_ascii_lowercase();
        let mod_type = if has_translation_marker(&lower_name) {
            Some("translation")
        } else {
            Some("patch")
        };
        return Classification {
            kind: ItemKind::Mod,
            mod_type,
        };
    }

    // 2. Inspect parent folder names (excluding the file name itself).
    if let Some(parent) = path.parent() {
        for seg in parent.iter().map(|s| s.to_string_lossy().to_lowercase()) {
            let trimmed = seg.trim();
            if matches!(
                trimmed,
                "translations" | "translation" | "traducciones" | "traduccion" | "traducción"
            ) {
                return Classification {
                    kind: ItemKind::Mod,
                    mod_type: Some("translation"),
                };
            }
            if matches!(trimmed, "patches" | "patch") {
                return Classification {
                    kind: ItemKind::Mod,
                    mod_type: Some("patch"),
                };
            }
            if matches!(
                trimmed,
                "romhacks" | "rom hacks" | "rom-hacks" | "rom_hacks" | "hacks" | "hack"
            ) {
                return Classification {
                    kind: ItemKind::Mod,
                    mod_type: Some("romhack"),
                };
            }
            if matches!(
                trimmed,
                "mods" | "mod" | "modpacks" | "randomizers" | "randomizer" | "dlc"
            ) || extra_folder_keywords.iter().any(|k| !k.is_empty() && trimmed == k)
            {
                return Classification {
                    kind: ItemKind::Mod,
                    mod_type: Some("mod"),
                };
            }
        }
    }

    // 3. Explicit filename/tag hints.
    let lower = file_name.to_ascii_lowercase();
    if has_translation_marker(&lower) {
        return Classification {
            kind: ItemKind::Mod,
            mod_type: Some("translation"),
        };
    }
    if lower.contains("[hack]")
        || lower.contains("(hack)")
        || lower.contains("romhack")
        || lower.contains("rom hack")
        || contains_word(&lower, "kaizo")
    {
        return Classification {
            kind: ItemKind::Mod,
            mod_type: Some("romhack"),
        };
    }
    if lower.contains("[mod]")
        || lower.contains("(mod)")
        || lower.contains("[patch]")
        || lower.contains("(patch)")
        || contains_word(&lower, "randomizer")
        || contains_word(&lower, "modpack")
    {
        return Classification {
            kind: ItemKind::Mod,
            mod_type: Some("mod"),
        };
    }

    Classification {
        kind: ItemKind::Game,
        mod_type: None,
    }
}

fn has_translation_marker(lower: &str) -> bool {
    lower.contains("[t+")
        || lower.contains("[t-")
        || lower.contains("(translation")
        || lower.contains("[translation")
        || lower.contains("traduccion")
        || lower.contains("traducción")
}

/// True if `word` appears in `haystack` delimited by non-alphanumeric chars.
fn contains_word(haystack: &str, word: &str) -> bool {
    for (idx, _) in haystack.match_indices(word) {
        let before_ok = haystack[..idx]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_alphanumeric());
        let after_ok = haystack[idx + word.len()..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

/// Normalize text for base-game matching: lowercase, fold Latin diacritics,
/// keep ASCII alphanumeric tokens separated by single spaces.
pub fn normalize_for_match(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.chars() {
        let folded = match ch {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ñ' | 'Ñ' => 'n',
            'ç' | 'Ç' => 'c',
            'ý' | 'ÿ' | 'Ý' => 'y',
            c => c.to_ascii_lowercase(),
        };
        if folded.is_ascii_alphanumeric() {
            out.push(folded);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

/// True if `needle` appears inside `haystack` on token (space) boundaries.
fn contains_phrase(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    for (idx, _) in haystack.match_indices(needle) {
        let before_ok = idx == 0 || haystack.as_bytes()[idx - 1] == b' ';
        let end = idx + needle.len();
        let after_ok = end == haystack.len() || haystack.as_bytes()[end] == b' ';
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

/// Infer the best matching base game id for `mod_item` among `games` (all
/// indexed base games). `generic_platform_ids` contains the DB ids of
/// fallback platforms (`archive-unknown`, `console-cd`) where cross-platform
/// matching is allowed (e.g., an uncategorized `.bps` patch).
pub fn infer_parent_game_id(
    mod_item: &Game,
    base_games: &[Game],
    generic_platform_ids: &[i64],
) -> Option<i64> {
    if mod_item.effective_kind() != ItemKind::Mod {
        return None;
    }

    let mod_plat = mod_item.effective_platform_id();
    let mod_is_generic_plat = generic_platform_ids.contains(&mod_plat);

    let mod_title_norm = normalize_for_match(&mod_item.display_title);
    let mod_file_norm = normalize_for_match(
        mod_item
            .file_name
            .rsplit_once('.')
            .map(|(stem, _)| stem)
            .unwrap_or(&mod_item.file_name),
    );

    // Parent folder segments from `relative_path` (excluding the filename).
    let folder_norms: Vec<String> = Path::new(&mod_item.relative_path)
        .parent()
        .map(|p| {
            p.iter()
                .map(|s| normalize_for_match(&s.to_string_lossy()))
                .filter(|s| s.len() >= 3)
                .collect()
        })
        .unwrap_or_default();

    // Score tuple: (same_platform, match_tier, candidate_norm_len)
    // Higher is better.
    let mut best: Option<(bool, u8, usize, i64)> = None;

    for cand in base_games {
        if cand.id == mod_item.id || cand.effective_kind() != ItemKind::Game {
            continue;
        }
        let same_plat = cand.effective_platform_id() == mod_plat;
        if !same_plat && !mod_is_generic_plat {
            continue;
        }

        let cand_norm = normalize_for_match(&cand.display_title);
        if cand_norm.len() < 3 {
            continue;
        }

        let tier: u8 = if folder_norms.iter().any(|f| f == &cand_norm) {
            // Exact parent folder named after the game, e.g. `Pokemon Emerald/Mods/foo.bps`
            4
        } else if mod_title_norm == cand_norm
            || mod_title_norm.starts_with(&format!("{cand_norm} "))
            || mod_file_norm.starts_with(&format!("{cand_norm} "))
        {
            // Mod title/filename starts with the base game title
            3
        } else if folder_norms.iter().any(|f| contains_phrase(f, &cand_norm)) {
            // Parent folder contains the base game title, e.g. `Pokemon Emerald Mods/`
            2
        } else if contains_phrase(&mod_title_norm, &cand_norm)
            || contains_phrase(&mod_file_norm, &cand_norm)
        {
            // Mod title/filename contains the base game title on word boundaries
            1
        } else {
            0
        };

        if tier == 0 {
            continue;
        }

        let score = (same_plat, tier, cand_norm.len());
        let replace = match best {
            None => true,
            Some((bp, bt, bl, _)) => score > (bp, bt, bl),
        };
        if replace {
            best = Some((same_plat, tier, cand_norm.len(), cand.id));
        }
    }

    let _ = (ARCHIVE_UNKNOWN, CONSOLE_CD);
    best.map(|(_, _, _, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::OffsetDateTime;

    fn make_game(
        id: i64,
        title: &str,
        rel_path: &str,
        plat: i64,
        kind: ItemKind,
    ) -> Game {
        let file_name = Path::new(rel_path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let ext = Path::new(rel_path)
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        Game {
            id,
            source_id: 1,
            relative_path: rel_path.to_string(),
            file_name,
            display_title: title.to_string(),
            extension: ext,
            size_bytes: 100,
            platform_id: plat,
            platform_override: None,
            last_downloaded_at: None,
            discovered_at: OffsetDateTime::now_utc(),
            item_kind: kind,
            item_kind_override: None,
            mod_type: if kind == ItemKind::Mod {
                Some("mod".to_string())
            } else {
                None
            },
            parent_game_id: None,
            parent_game_locked: false,
        }
    }

    #[test]
    fn classifies_patch_extensions_as_mods() {
        let c = classify(
            Path::new("/roms/GBA/Pokemon Emerald Hard.bps"),
            "Pokemon Emerald Hard.bps",
            ".bps",
        );
        assert_eq!(c.kind, ItemKind::Mod);
        assert_eq!(c.mod_type, Some("patch"));
    }

    #[test]
    fn classifies_folder_and_tag_mods() {
        let c1 = classify(
            Path::new("/roms/GBA/Mods/Pokemon Unbound.gba"),
            "Pokemon Unbound.gba",
            ".gba",
        );
        assert_eq!(c1.kind, ItemKind::Mod);
        assert_eq!(c1.mod_type, Some("mod"));

        let c2 = classify(
            Path::new("/roms/SNES/Super Mario World [Hack].sfc"),
            "Super Mario World [Hack].sfc",
            ".sfc",
        );
        assert_eq!(c2.kind, ItemKind::Mod);
        assert_eq!(c2.mod_type, Some("romhack"));

        let c3 = classify(
            Path::new("/roms/SNES/Mother 3 [T+Spa].gba"),
            "Mother 3 [T+Spa].gba",
            ".gba",
        );
        assert_eq!(c3.kind, ItemKind::Mod);
        assert_eq!(c3.mod_type, Some("translation"));

        let c4 = classify(
            Path::new("/roms/GBA/Pokemon Emerald (USA).gba"),
            "Pokemon Emerald (USA).gba",
            ".gba",
        );
        assert_eq!(c4.kind, ItemKind::Game);
        assert_eq!(c4.mod_type, None);
    }

    #[test]
    fn links_mod_to_base_game_by_title_and_folder() {
        let emerald = make_game(1, "Pokemon Emerald", "GBA/Pokemon Emerald.gba", 3, ItemKind::Game);
        let ruby = make_game(2, "Pokemon Ruby", "GBA/Pokemon Ruby.gba", 3, ItemKind::Game);
        let smw = make_game(3, "Super Mario World", "SNES/Super Mario World.sfc", 5, ItemKind::Game);

        // Title prefix match on same platform
        let m1 = make_game(
            10,
            "Pokemon Emerald Kaizo",
            "GBA/Mods/Pokemon Emerald Kaizo.gba",
            3,
            ItemKind::Mod,
        );
        assert_eq!(infer_parent_game_id(&m1, &[emerald.clone(), ruby.clone(), smw.clone()], &[18]), Some(1));

        // Folder match with generic platform (e.g. .bps file with unknown platform)
        let m2 = make_game(
            11,
            "Hard Mode v2",
            "Pokemon Emerald/Mods/Hard Mode v2.bps",
            18,
            ItemKind::Mod,
        );
        assert_eq!(infer_parent_game_id(&m2, &[emerald.clone(), ruby.clone(), smw.clone()], &[18]), Some(1));

        // Exact title match for translation patch
        let m3 = make_game(
            12,
            "Super Mario World",
            "Patches/Super Mario World [T+Spa].ips",
            18,
            ItemKind::Mod,
        );
        assert_eq!(infer_parent_game_id(&m3, &[emerald, ruby, smw], &[18]), Some(3));
    }
}
