//! Reading progress persistence.

use std::collections::BTreeMap;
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
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ReadingFile {
    schema_version: u8,
    entries: BTreeMap<String, ReadingProgress>,
}

const MAX_ENTRIES: usize = 200;

/// Load progress for a chapter, if present.
pub fn load(chapter_id: i64) -> Result<Option<ReadingProgress>, JmError> {
    let file = read_file()?;
    Ok(file.entries.get(&chapter_id.to_string()).cloned())
}

/// Save progress for a chapter, pruning old entries.
pub fn save(mut progress: ReadingProgress) -> Result<(), JmError> {
    progress.updated_at = now_unix();
    let mut file = read_file()?;
    file.entries
        .insert(progress.chapter_id.to_string(), progress);

    if file.entries.len() > MAX_ENTRIES {
        let mut entries: Vec<_> = file.entries.into_iter().collect();
        entries.sort_by_key(|(_, value)| std::cmp::Reverse(value.updated_at));
        entries.truncate(MAX_ENTRIES);
        file.entries = entries.into_iter().collect();
    }

    let json = serde_json::to_vec_pretty(&file)
        .map_err(|err| JmError::Storage(format!("serialize reading progress: {err}")))?;
    storage::write_atomic(&file_path()?, &json)
}

fn read_file() -> Result<ReadingFile, JmError> {
    let path = file_path()?;
    if !path.exists() {
        return Ok(ReadingFile {
            schema_version: 1,
            entries: BTreeMap::new(),
        });
    }
    let bytes = std::fs::read(&path).map_err(|err| JmError::Storage(err.to_string()))?;
    serde_json::from_slice(&bytes).map_err(|err| {
        JmError::Storage(format!("parse reading progress {}: {err}", path.display()))
    })
}

fn file_path() -> Result<std::path::PathBuf, JmError> {
    Ok(storage::paths()?.data_dir.join("reading.json"))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}
