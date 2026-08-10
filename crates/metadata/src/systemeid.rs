//! Platform key → ScreenScraper `systemeid` mapping.
//!
//! Source of truth: the mapping used by Skyscraper
//! (https://github.com/muldjord/skyscraper, `src/screenscraper.cpp`),
//! cross-checked against ScreenScraper's system database. Kivotos platforms
//! that ScreenScraper does not know (e.g. `archive-unknown`, `console-cd`)
//! map to `None` and are skipped rather than guessed.

/// Return the ScreenScraper `systemeid` for a kivotos platform key.
pub fn systemeid_for(key: &str) -> Option<i64> {
    Some(match key {
        "nintendo-game-boy" => 9,
        "nintendo-game-boy-color" => 10,
        "nintendo-game-boy-advance" => 12,
        "nintendo-nes" => 3,
        "nintendo-snes" => 4,
        "nintendo-64" => 14,
        "nintendo-ds" => 15,
        "nintendo-3ds" => 17,
        "nintendo-gamecube" => 13,
        "nintendo-wii" => 16,
        "nintendo-wii-u" => 18,
        "sony-playstation" => 57,
        "sony-playstation-2" => 58,
        "sony-playstation-portable" => 61,
        "sega-genesis" => 1,
        "sega-dreamcast" => 23,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_platforms_map_to_ids() {
        assert_eq!(systemeid_for("nintendo-game-boy-advance"), Some(12));
        assert_eq!(systemeid_for("nintendo-nes"), Some(3));
        assert_eq!(systemeid_for("sony-playstation-2"), Some(58));
        assert_eq!(systemeid_for("sega-genesis"), Some(1));
        assert_eq!(systemeid_for("nintendo-wii-u"), Some(18));
    }

    #[test]
    fn unknown_platforms_are_none() {
        assert_eq!(systemeid_for("archive-unknown"), None);
        assert_eq!(systemeid_for("console-cd"), None);
        assert_eq!(systemeid_for("totally-made-up"), None);
    }
}
