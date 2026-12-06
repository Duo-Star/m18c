//! Minimal chapter download slice.
//!
//! This is intentionally small for now: it reuses the reader's page cache and
//! writes numbered JPEG files. Queueing, resume metadata and export come next.

use std::path::{Path, PathBuf};

use crate::JmError;
use crate::jm::JmClient;
use crate::page_cache;
use crate::storage;

#[derive(Debug, Clone)]
pub struct ChapterDownloadReport {
    pub chapter_id: i64,
    pub title: String,
    pub output_dir: PathBuf,
    pub downloaded: usize,
    pub available: usize,
}

/// Download a chapter (or the first `limit` pages) into `output_dir/<chapter_id>`.
pub fn download_chapter(
    client: &JmClient,
    chapter_id: i64,
    output_dir: &Path,
    limit: Option<usize>,
) -> Result<ChapterDownloadReport, JmError> {
    let chapter = client.get_chapter(chapter_id)?;
    let dir = output_dir.join(chapter_id.to_string());
    std::fs::create_dir_all(&dir).map_err(|err| JmError::Storage(err.to_string()))?;

    let take = limit
        .unwrap_or(chapter.images.len())
        .min(chapter.images.len());
    let mut downloaded = 0;

    for (index, filename) in chapter.images.iter().take(take).enumerate() {
        let destination = dir.join(format!("{:04}.jpg", index + 1));
        if destination.exists() {
            downloaded += 1;
            continue;
        }

        let source = page_cache::get_page_path(client, chapter_id, filename)?;
        let bytes = std::fs::read(&source).map_err(|err| JmError::Storage(err.to_string()))?;
        storage::write_atomic(&destination, &bytes)?;
        downloaded += 1;
    }

    Ok(ChapterDownloadReport {
        chapter_id,
        title: chapter.title,
        output_dir: dir,
        downloaded,
        available: chapter.images.len(),
    })
}
