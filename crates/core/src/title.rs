//! Filename → human-readable display title cleaner.
//!
//! Pure, deterministic, framework-free. Strips the file extension, removes
//! parenthetical region/revision tags, removes bracket tags, drops a leading
//! numeric index (`1234 - `), collapses whitespace and trims.

/// Clean a file name into a display title.
///
/// ```text
/// "Super Mario World (USA) (Rev 1).sfc"        -> "Super Mario World"
/// "1234 - Pokémon Diamond (J) [!].nds"         -> "Pokémon Diamond"
/// "Donkey Kong Country (USA).sfc"              -> "Donkey Kong Country"
/// "Sonic.zip"                                   -> "Sonic"
/// ```
pub fn clean(file_name: &str) -> String {
    // 1. Strip extension (everything from the last '.').
    let stem = match file_name.rfind('.') {
        Some(idx) if idx > 0 => &file_name[..idx],
        _ => file_name,
    };

    // 2. Walk the string char by char, dropping parenthetical and bracket
    //    groups. This is O(n) and avoids pulling in the `regex` crate for
    //    something this small.
    let mut out = String::with_capacity(stem.len());
    let mut depth_paren = 0i32;
    let mut depth_bracket = 0i32;
    for ch in stem.chars() {
        match ch {
            '(' => {
                depth_paren += 1;
            }
            ')' if depth_paren > 0 => {
                depth_paren -= 1;
            }
            '[' => {
                depth_bracket += 1;
            }
            ']' if depth_bracket > 0 => {
                depth_bracket -= 1;
            }
            _ if depth_paren == 0 && depth_bracket == 0 => out.push(ch),
            _ => {}
        }
    }

    // 3. Strip a leading numeric index like "1234 - " or "0001 - ".
    if let Some(rest) = strip_leading_index(&out) {
        out = rest;
    }

    // 4. Collapse runs of whitespace to a single space and trim.
    collapse_whitespace(&out).trim().to_string()
}

/// If the string starts with `<digits> - ` (or `<digits> `), strip it.
fn strip_leading_index(s: &str) -> Option<String> {
    let trimmed_start = s.trim_start();
    let mut chars = trimmed_start.chars().peekable();
    let mut digit_count = 0;
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            digit_count += 1;
            chars.next();
        } else {
            break;
        }
    }
    if digit_count == 0 {
        return None;
    }
    let rest: String = chars.collect();
    let rest = rest.trim_start_matches(['-', ' ', '\t', '_']);
    if rest.is_empty() {
        return None;
    }
    Some(rest.to_string())
}

fn collapse_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_intro_names() {
        assert_eq!(clean("Super Mario World (USA).sfc"), "Super Mario World");
        assert_eq!(
            clean("Donkey Kong Country (USA) (Rev 1).sfc"),
            "Donkey Kong Country"
        );
        assert_eq!(
            clean("Chrono Trigger (Japan).smc"),
            "Chrono Trigger"
        );
    }

    #[test]
    fn numbered_dumps() {
        assert_eq!(
            clean("1234 - Pokémon Diamond (J) [!].nds"),
            "Pokémon Diamond"
        );
        assert_eq!(clean("0001 - Game.gba"), "Game");
    }

    #[test]
    fn multiple_bracket_tags() {
        assert_eq!(
            clean("Super Mario World (U) [!][a1][b1].smc"),
            "Super Mario World"
        );
    }

    #[test]
    fn no_tags_at_all() {
        assert_eq!(clean("Sonic.zip"), "Sonic");
        assert_eq!(clean("Pokemon.gbc"), "Pokemon");
    }

    #[test]
    fn no_extension() {
        assert_eq!(clean("Pokemon Emerald"), "Pokemon Emerald");
    }

    #[test]
    fn collapses_internal_whitespace() {
        assert_eq!(clean("Super   Mario   World.gba"), "Super Mario World");
    }

    #[test]
    fn unicode_preserved() {
        assert_eq!(clean("Pokémon  Sword.iso"), "Pokémon Sword");
    }

    #[test]
    fn empty_after_stripping_returns_empty() {
        assert_eq!(clean("(USA).gba"), "");
    }

    #[test]
    fn dot_in_title_kept() {
        // The last dot is treated as the extension separator, so a title with
        // a dot earlier in its name keeps it.
        assert_eq!(clean("Super Mario Bros. 3.nes"), "Super Mario Bros. 3");
    }
}
