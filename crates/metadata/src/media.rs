//! Media helpers: CRC32 + MD5 hashing of ROM files (for ScreenScraper exact match),
//! title normalization for fuzzy provider matching, and downloading remote media
//! into the local cache.

use std::io::Read;
use std::path::Path;

use md5::{Digest, Md5};

use crate::MetadataError;

/// Both CRC32 (uppercase 8-hex) and MD5 (lowercase 32-hex) digests computed in a
/// single streaming pass over a ROM file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHashes {
    pub crc32: String,
    pub md5: String,
}

/// Compute CRC32 and MD5 of a file in one streaming pass.
pub fn file_hashes(path: &Path) -> Option<FileHashes> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut md5_hasher = Md5::new();
    let mut crc: u32 = 0xFFFF_FFFF;
    let mut buf = [0u8; 1024 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        let chunk = &buf[..n];
        md5_hasher.update(chunk);
        crc = crc32_update(crc, chunk);
    }
    Some(FileHashes {
        crc32: format!("{:08X}", !crc),
        md5: format!("{:x}", md5_hasher.finalize()),
    })
}

/// Compute the md5 hex digest of a file, streaming (never loads it fully).
pub fn file_md5(path: &Path) -> Option<String> {
    file_hashes(path).map(|h| h.md5)
}

/// Standard IEEE 802.3 CRC32 step (bit-wise tableless — fast enough for ROMs,
/// zero extra crate dependencies).
fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    crc
}

/// Fold common Latin diacritics and normalize a game title for fuzzy comparison
/// (lowercase, alphanumeric + single spaces).
pub fn normalize_title(s: &str) -> String {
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

/// Strip parenthetical / bracketed region or revision tags from a title string
/// (e.g. `"Sonic 2 (Europe)"` → `"Sonic 2"`).
pub fn strip_title_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth_p = 0i32;
    let mut depth_b = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => depth_p += 1,
            ')' if depth_p > 0 => depth_p -= 1,
            '[' => depth_b += 1,
            ']' if depth_b > 0 => depth_b -= 1,
            _ if depth_p == 0 && depth_b == 0 => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Score how closely `candidate` matches `query` (higher is better; 0..=100).
pub fn title_match_score(query: &str, candidate: &str) -> u32 {
    let q = normalize_title(query);
    let c = normalize_title(candidate);
    if q.is_empty() || c.is_empty() {
        return 0;
    }
    if q == c {
        return 100;
    }
    if c.starts_with(&q) || q.starts_with(&c) {
        let shorter = q.len().min(c.len()) as u32;
        let longer = q.len().max(c.len()) as u32;
        return 70 + (25 * shorter / longer.max(1));
    }
    if c.contains(&q) || q.contains(&c) {
        let shorter = q.len().min(c.len()) as u32;
        let longer = q.len().max(c.len()) as u32;
        return 50 + (20 * shorter / longer.max(1));
    }
    // Word overlap ratio (Jaccard-ish).
    let q_words: Vec<&str> = q.split_whitespace().collect();
    let c_words: Vec<&str> = c.split_whitespace().collect();
    let hits = q_words
        .iter()
        .filter(|w| c_words.contains(w))
        .count() as u32;
    if hits == 0 {
        return 0;
    }
    let denom = (q_words.len().max(c_words.len())) as u32;
    (45 * hits) / denom.max(1)
}

/// Guess a file extension from a content-type header, falling back to `png`.
pub fn ext_for_content_type(content_type: Option<&str>) -> &'static str {
    match content_type {
        Some(ct) => {
            let ct = ct.to_ascii_lowercase();
            if ct.contains("jpeg") || ct.contains("jpg") {
                "jpg"
            } else if ct.contains("webp") {
                "webp"
            } else if ct.contains("gif") {
                "gif"
            } else {
                "png"
            }
        }
        None => "png",
    }
}

/// Download `url` into `dest`. Creates parent dirs. Returns the bytes written.
pub async fn download(
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
) -> Result<u64, MetadataError> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let resp = http.get(url).send().await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(MetadataError::Provider(format!(
            "download {status} for {url}"
        )));
    }
    let bytes = resp.bytes().await?;
    if bytes.is_empty() {
        return Err(MetadataError::Provider(format!("empty download for {url}")));
    }
    std::fs::write(dest, &bytes)?;
    Ok(bytes.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_type_to_ext() {
        assert_eq!(ext_for_content_type(Some("image/jpeg")), "jpg");
        assert_eq!(ext_for_content_type(Some("image/png")), "png");
        assert_eq!(ext_for_content_type(Some("image/webp")), "webp");
        assert_eq!(ext_for_content_type(None), "png");
    }

    #[test]
    fn crc32_standard_vector() {
        // IEEE 802.3 CRC32("123456789") == 0xCBF43926
        let crc = !crc32_update(0xFFFF_FFFF, b"123456789");
        assert_eq!(format!("{crc:08X}"), "CBF43926");
    }

    #[test]
    fn normalize_and_score_titles() {
        assert_eq!(normalize_title("Pokémon: Emerald!"), "pokemon emerald");
        assert_eq!(title_match_score("Pokemon Emerald", "Pokémon Emerald"), 100);
        assert!(
            title_match_score("Pokemon Emerald", "Pokémon Emerald Version")
                > title_match_score("Pokemon Emerald", "Pokemon Ruby")
        );
    }

    #[test]
    fn strip_tags_removes_region_and_brackets() {
        assert_eq!(
            strip_title_tags("Sonic the Hedgehog 2 (Europe) [!]"),
            "Sonic the Hedgehog 2"
        );
    }
}
