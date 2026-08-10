//! Media helpers: md5 hashing of ROM files (for ScreenScraper exact match)
//! and downloading remote media into the local cache.

use std::io::Read;
use std::path::Path;

use md5::{Digest, Md5};

use crate::MetadataError;

/// Compute the md5 hex digest of a file, streaming (never loads it fully).
pub fn file_md5(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Md5::new();
    let mut buf = [0u8; 1024 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(format!("{:x}", hasher.finalize()))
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
///
/// The caller decides the file name; the content-type is sniffed only to log
/// surprises, the written extension is whatever the caller chose.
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
}
