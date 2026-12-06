//! Decoded page cache on disk, shared by the reader and future downloader.

use std::path::{Path, PathBuf};

use crate::JmError;
use crate::jm::JmClient;
use crate::storage;

/// Return a cached display image for a chapter page, fetching if needed.
pub fn get_page_path(
    client: &JmClient,
    chapter_id: i64,
    filename: &str,
) -> Result<PathBuf, JmError> {
    let chapter_dir = storage::paths()?
        .cache_dir
        .join("pages")
        .join(chapter_id.to_string());
    std::fs::create_dir_all(&chapter_dir).map_err(|err| JmError::Storage(err.to_string()))?;

    let stem = Path::new(filename)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or(filename);
    let extension = if filename.to_ascii_lowercase().ends_with(".gif") {
        "gif"
    } else {
        "jpg"
    };
    let path = chapter_dir.join(format!("{stem}.{extension}"));

    if path.exists() {
        return Ok(path);
    }

    let page = client.get_page(chapter_id, filename)?;
    storage::write_atomic(&path, &page.bytes)?;
    Ok(path)
}
