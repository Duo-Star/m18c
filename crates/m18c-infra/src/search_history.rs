//! Recent search keywords, newest first.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::JmError;
use crate::storage;

const MAX_ENTRIES: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchEntry {
    pub keyword: String,
    pub updated_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SearchFile {
    #[serde(default)]
    schema_version: u8,
    #[serde(default)]
    entries: Vec<SearchEntry>,
}

/// Record a keyword. Empty values are ignored; duplicates move to the front.
pub fn record(keyword: &str) -> Result<(), JmError> {
    record_at(&file_path()?, keyword)
}

/// Recent keywords, newest first.
pub fn list(limit: u32) -> Result<Vec<SearchEntry>, JmError> {
    list_from(&file_path()?, limit)
}

/// Remove one keyword. Returns whether it existed.
pub fn remove(keyword: &str) -> Result<bool, JmError> {
    remove_from(&file_path()?, keyword)
}

/// Remove all recent searches.
pub fn clear() -> Result<(), JmError> {
    clear_at(&file_path()?)
}

fn record_at(path: &Path, keyword: &str) -> Result<(), JmError> {
    let keyword = keyword.trim();
    if keyword.is_empty() {
        return Ok(());
    }

    let mut file = read_file_from(path)?;
    file.entries.retain(|entry| entry.keyword != keyword);
    file.entries.insert(
        0,
        SearchEntry {
            keyword: keyword.to_owned(),
            updated_at: now_unix(),
        },
    );
    file.entries.truncate(MAX_ENTRIES);
    write_file_to(path, &file)
}

fn list_from(path: &Path, limit: u32) -> Result<Vec<SearchEntry>, JmError> {
    let file = read_file_from(path)?;
    let limit = if limit == 0 {
        MAX_ENTRIES
    } else {
        usize::try_from(limit)
            .unwrap_or(MAX_ENTRIES)
            .clamp(1, MAX_ENTRIES)
    };
    Ok(file.entries.into_iter().take(limit).collect())
}

fn remove_from(path: &Path, keyword: &str) -> Result<bool, JmError> {
    let keyword = keyword.trim();
    let mut file = read_file_from(path)?;
    let before = file.entries.len();
    file.entries.retain(|entry| entry.keyword != keyword);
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

fn read_file_from(path: &Path) -> Result<SearchFile, JmError> {
    if !path.exists() {
        return Ok(SearchFile {
            schema_version: 1,
            entries: Vec::new(),
        });
    }
    let bytes = std::fs::read(path).map_err(|err| JmError::Storage(err.to_string()))?;
    serde_json::from_slice(&bytes)
        .map_err(|err| JmError::Storage(format!("parse search history {}: {err}", path.display())))
}

fn write_file_to(path: &Path, file: &SearchFile) -> Result<(), JmError> {
    let json = serde_json::to_vec_pretty(file)
        .map_err(|err| JmError::Storage(format!("serialize search history: {err}")))?;
    storage::write_atomic(path, &json)
}

fn file_path() -> Result<PathBuf, JmError> {
    Ok(storage::paths()?.data_dir.join("search_history.json"))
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
        let root = std::env::temp_dir().join(format!(
            "m18c-search-history-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root.join("search_history.json")
    }

    #[test]
    fn record_dedupes_and_moves_to_front() {
        let path = temp_path("dedupe");
        for keyword in ["one", "two", "one"] {
            record_at(&path, keyword).unwrap();
        }
        let entries = list_from(&path, 10).unwrap();
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.keyword.as_str())
                .collect::<Vec<_>>(),
            vec!["one", "two"]
        );

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn record_ignores_empty_and_trims() {
        let path = temp_path("trim");
        record_at(&path, "   ").unwrap();
        record_at(&path, "  hello  ").unwrap();
        let entries = list_from(&path, 10).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].keyword, "hello");

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn list_honors_limit_and_remove_clears() {
        let path = temp_path("limit");
        for keyword in ["a", "b", "c"] {
            record_at(&path, keyword).unwrap();
        }
        assert_eq!(list_from(&path, 2).unwrap().len(), 2);
        assert!(remove_from(&path, "b").unwrap());
        assert!(!remove_from(&path, "missing").unwrap());
        assert_eq!(list_from(&path, 10).unwrap().len(), 2);
        clear_at(&path).unwrap();
        assert!(list_from(&path, 10).unwrap().is_empty());

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
