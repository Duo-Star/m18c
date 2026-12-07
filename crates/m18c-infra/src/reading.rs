//! Reading progress persistence.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::JmError;
use crate::storage;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadingProgress {
    pub chapter_id: i64,
    pub comic_id: i64,
    pub page: u32,
    pub total: u32,
    pub updated_at: u64,
    #[serde(default)]
    pub comic_name: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub chapter_title: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ReadingFile {
    schema_version: u8,
    entries: BTreeMap<String, ReadingProgress>,
}

const MAX_ENTRIES: usize = 200;

/// Load progress for a chapter, if present.
pub fn load(chapter_id: i64) -> Result<Option<ReadingProgress>, JmError> {
    load_from(&file_path()?, chapter_id)
}

/// Save progress for a chapter, pruning old entries.
pub fn save(progress: ReadingProgress) -> Result<(), JmError> {
    save_to(&file_path()?, progress)
}

/// Most recently read chapters, newest first.
pub fn list(limit: u32) -> Result<Vec<ReadingProgress>, JmError> {
    list_from(&file_path()?, limit)
}

/// Remove one history entry. Returns whether an entry existed.
pub fn remove(chapter_id: i64) -> Result<bool, JmError> {
    remove_from(&file_path()?, chapter_id)
}

/// Remove every history entry.
pub fn clear() -> Result<(), JmError> {
    clear_at(&file_path()?)
}

fn load_from(path: &Path, chapter_id: i64) -> Result<Option<ReadingProgress>, JmError> {
    let file = read_file_from(path)?;
    Ok(file.entries.get(&chapter_id.to_string()).cloned())
}

fn save_to(path: &Path, mut progress: ReadingProgress) -> Result<(), JmError> {
    progress.updated_at = now_unix();
    let mut file = read_file_from(path)?;
    let key = progress.chapter_id.to_string();

    if let Some(existing) = file.entries.get(&key) {
        if progress.comic_name.is_empty() {
            progress.comic_name = existing.comic_name.clone();
        }
        if progress.cover_url.is_empty() {
            progress.cover_url = existing.cover_url.clone();
        }
        if progress.chapter_title.is_empty() {
            progress.chapter_title = existing.chapter_title.clone();
        }
    }

    file.entries.insert(key, progress);
    prune(&mut file);
    write_file_to(path, &file)
}

fn list_from(path: &Path, limit: u32) -> Result<Vec<ReadingProgress>, JmError> {
    let file = read_file_from(path)?;
    let limit = if limit == 0 {
        MAX_ENTRIES
    } else {
        usize::try_from(limit)
            .unwrap_or(MAX_ENTRIES)
            .clamp(1, MAX_ENTRIES)
    };
    let mut entries: Vec<_> = file.entries.into_values().collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.updated_at));
    entries.truncate(limit);
    Ok(entries)
}

fn remove_from(path: &Path, chapter_id: i64) -> Result<bool, JmError> {
    let mut file = read_file_from(path)?;
    if file.entries.remove(&chapter_id.to_string()).is_none() {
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

fn prune(file: &mut ReadingFile) {
    if file.entries.len() <= MAX_ENTRIES {
        return;
    }
    let mut entries: Vec<_> = std::mem::take(&mut file.entries).into_iter().collect();
    entries.sort_by_key(|(_, value)| std::cmp::Reverse(value.updated_at));
    entries.truncate(MAX_ENTRIES);
    file.entries = entries.into_iter().collect();
}

fn read_file_from(path: &Path) -> Result<ReadingFile, JmError> {
    if !path.exists() {
        return Ok(ReadingFile {
            schema_version: 1,
            entries: BTreeMap::new(),
        });
    }
    let bytes = std::fs::read(path).map_err(|err| JmError::Storage(err.to_string()))?;
    serde_json::from_slice(&bytes).map_err(|err| {
        JmError::Storage(format!("parse reading progress {}: {err}", path.display()))
    })
}

fn write_file_to(path: &Path, file: &ReadingFile) -> Result<(), JmError> {
    let json = serde_json::to_vec_pretty(file)
        .map_err(|err| JmError::Storage(format!("serialize reading progress: {err}")))?;
    storage::write_atomic(path, &json)
}

fn file_path() -> Result<PathBuf, JmError> {
    Ok(storage::paths()?.data_dir.join("reading.json"))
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
            std::env::temp_dir().join(format!("m18c-reading-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root.join("reading.json")
    }

    fn entry(chapter_id: i64, updated_at: u64) -> ReadingProgress {
        ReadingProgress {
            chapter_id,
            comic_id: 7,
            page: 3,
            total: 20,
            updated_at,
            comic_name: format!("Comic {chapter_id}"),
            cover_url: "cover".to_owned(),
            chapter_title: "Chapter".to_owned(),
        }
    }

    #[test]
    fn list_sorts_newest_first_and_honors_limit() {
        let path = temp_path("list");
        let mut file = ReadingFile {
            schema_version: 1,
            entries: BTreeMap::new(),
        };
        for (id, updated) in [(1, 10), (2, 30), (3, 20)] {
            file.entries.insert(id.to_string(), entry(id, updated));
        }
        write_file_to(&path, &file).unwrap();

        let list = list_from(&path, 2).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].chapter_id, 2);
        assert_eq!(list[1].chapter_id, 3);

        let all = list_from(&path, 0).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].chapter_id, 2);
        assert_eq!(all[2].chapter_id, 1);

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn save_preserves_existing_metadata() {
        let path = temp_path("metadata");
        save_to(&path, entry(1, 10)).unwrap();

        let mut next = entry(1, 0);
        next.comic_name.clear();
        next.cover_url.clear();
        next.chapter_title.clear();
        next.page = 9;
        save_to(&path, next).unwrap();

        let loaded = load_from(&path, 1).unwrap().unwrap();
        assert_eq!(loaded.page, 9);
        assert_eq!(loaded.comic_name, "Comic 1");
        assert_eq!(loaded.cover_url, "cover");
        assert_eq!(loaded.chapter_title, "Chapter");

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn old_entries_default_new_fields() {
        let path = temp_path("old");
        std::fs::write(
            &path,
            br#"{"schema_version":1,"entries":{"5":{"chapter_id":5,"comic_id":7,"page":2,"total":10,"updated_at":4}}}"#,
        )
        .unwrap();

        let loaded = load_from(&path, 5).unwrap().unwrap();
        assert_eq!(loaded.page, 2);
        assert!(loaded.comic_name.is_empty());
        assert!(loaded.cover_url.is_empty());
        assert!(loaded.chapter_title.is_empty());

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn remove_and_clear_history() {
        let path = temp_path("clear");
        save_to(&path, entry(1, 0)).unwrap();
        save_to(&path, entry(2, 0)).unwrap();

        assert!(remove_from(&path, 1).unwrap());
        assert!(!remove_from(&path, 99).unwrap());
        assert_eq!(list_from(&path, 10).unwrap().len(), 1);

        clear_at(&path).unwrap();
        assert!(list_from(&path, 10).unwrap().is_empty());
        clear_at(&path).unwrap();

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
