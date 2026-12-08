//! Local bookmarks: whole comic, chapter, or page.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::JmError;
use crate::storage;

const MAX_ENTRIES: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub comic_id: i64,
    pub chapter_id: i64,
    pub page: u32,
    #[serde(default)]
    pub comic_name: String,
    #[serde(default)]
    pub chapter_title: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct BookmarkFile {
    #[serde(default)]
    schema_version: u8,
    #[serde(default)]
    entries: Vec<Bookmark>,
}

/// Add or refresh a bookmark.
pub fn add(bookmark: Bookmark) -> Result<(), JmError> {
    add_at(&file_path()?, bookmark)
}

/// All bookmarks, newest first.
pub fn list() -> Result<Vec<Bookmark>, JmError> {
    list_from(&file_path()?)
}

/// Remove one bookmark.
pub fn remove(comic_id: i64, chapter_id: i64, page: u32) -> Result<bool, JmError> {
    remove_from(&file_path()?, comic_id, chapter_id, page)
}

/// Remove every bookmark.
pub fn clear() -> Result<(), JmError> {
    clear_at(&file_path()?)
}

fn add_at(path: &Path, mut bookmark: Bookmark) -> Result<(), JmError> {
    bookmark.created_at = now_unix();
    let mut file = read_file_from(path)?;
    file.entries.retain(|item| {
        !(item.comic_id == bookmark.comic_id
            && item.chapter_id == bookmark.chapter_id
            && item.page == bookmark.page)
    });
    file.entries.insert(0, bookmark);
    file.entries.truncate(MAX_ENTRIES);
    write_file_to(path, &file)
}

fn list_from(path: &Path) -> Result<Vec<Bookmark>, JmError> {
    Ok(read_file_from(path)?.entries)
}

fn remove_from(path: &Path, comic_id: i64, chapter_id: i64, page: u32) -> Result<bool, JmError> {
    let mut file = read_file_from(path)?;
    let before = file.entries.len();
    file.entries.retain(|item| {
        !(item.comic_id == comic_id && item.chapter_id == chapter_id && item.page == page)
    });
    if file.entries.len() == before {
        return Ok(false);
    }
    write_file_to(path, &file)?;
    Ok(true)
}

fn clear_at(path: &Path) -> Result<(), JmError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(JmError::Storage(err.to_string())),
    }
}

fn read_file_from(path: &Path) -> Result<BookmarkFile, JmError> {
    if !path.exists() {
        return Ok(BookmarkFile {
            schema_version: 1,
            entries: Vec::new(),
        });
    }
    let bytes = std::fs::read(path).map_err(|err| JmError::Storage(err.to_string()))?;
    serde_json::from_slice(&bytes)
        .map_err(|err| JmError::Storage(format!("parse bookmarks {}: {err}", path.display())))
}

fn write_file_to(path: &Path, file: &BookmarkFile) -> Result<(), JmError> {
    let json = serde_json::to_vec_pretty(file)
        .map_err(|err| JmError::Storage(format!("serialize bookmarks: {err}")))?;
    storage::write_atomic(path, &json)
}

fn file_path() -> Result<PathBuf, JmError> {
    Ok(storage::paths()?.data_dir.join("bookmarks.json"))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("m18c-bookmarks-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root.join("bookmarks.json")
    }

    fn bookmark(chapter_id: i64, page: u32) -> Bookmark {
        Bookmark {
            comic_id: 7,
            chapter_id,
            page,
            comic_name: "Comic".to_owned(),
            chapter_title: "Chapter".to_owned(),
            cover_url: "cover".to_owned(),
            created_at: 0,
        }
    }

    #[test]
    fn add_dedupes_and_remove_works() {
        let path = temp_path("dedupe");
        add_at(&path, bookmark(8, 3)).unwrap();
        add_at(&path, bookmark(8, 3)).unwrap();
        add_at(&path, bookmark(8, 4)).unwrap();
        assert_eq!(list_from(&path).unwrap().len(), 2);
        assert!(remove_from(&path, 7, 8, 3).unwrap());
        assert!(!remove_from(&path, 7, 8, 3).unwrap());
        assert_eq!(list_from(&path).unwrap().len(), 1);
        clear_at(&path).unwrap();
        assert!(list_from(&path).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
