//! Decoded page cache on disk, shared by the reader and future downloader.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use tokio_util::sync::CancellationToken;

use crate::JmError;
use crate::jm::JmClient;
use crate::storage;

static CANCELLATIONS: OnceLock<Mutex<HashMap<i64, CancellationToken>>> = OnceLock::new();
static PRE_CANCELLED: OnceLock<Mutex<HashSet<i64>>> = OnceLock::new();

fn cancellations() -> &'static Mutex<HashMap<i64, CancellationToken>> {
    CANCELLATIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn pre_cancelled() -> &'static Mutex<HashSet<i64>> {
    PRE_CANCELLED.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Cancel an in-flight page load. Unknown ids are a no-op.
pub fn cancel_page_load(request_id: i64) {
    let token = cancellations()
        .lock()
        .ok()
        .and_then(|mut map| map.remove(&request_id));
    if let Some(token) = token {
        token.cancel();
        return;
    }

    // The cancel may arrive before the Rust side registered the request.
    if let Ok(mut set) = pre_cancelled().lock() {
        if set.len() > 512 {
            set.clear();
        }
        set.insert(request_id);
    }
}

/// Return a cached display image for a chapter page, fetching if needed.
pub fn get_page_path(
    client: &JmClient,
    chapter_id: i64,
    filename: &str,
) -> Result<PathBuf, JmError> {
    let path = page_path(chapter_id, filename)?;
    if path.exists() {
        return Ok(path);
    }

    let page = client.get_page(chapter_id, filename)?;
    storage::write_atomic(&path, &page.bytes)?;
    Ok(path)
}

/// Cancellable variant used by the reader.
///
/// Returns `Ok(None)` when the request was cancelled before completion.
pub fn get_page_path_cancellable(
    client: &JmClient,
    request_id: i64,
    chapter_id: i64,
    filename: &str,
) -> Result<Option<PathBuf>, JmError> {
    let path = page_path(chapter_id, filename)?;
    if path.exists() {
        return Ok(Some(path));
    }

    let token = CancellationToken::new();
    if let Ok(mut map) = cancellations().lock() {
        map.insert(request_id, token.clone());
    }
    let was_cancelled = pre_cancelled()
        .lock()
        .map(|mut set| set.remove(&request_id))
        .unwrap_or(false);
    if was_cancelled {
        token.cancel();
    }

    let result = client.get_page_cancellable(chapter_id, filename, token);

    if let Ok(mut map) = cancellations().lock() {
        map.remove(&request_id);
    }
    if let Ok(mut set) = pre_cancelled().lock() {
        set.remove(&request_id);
    }

    match result {
        Ok(page) => {
            storage::write_atomic(&path, &page.bytes)?;
            Ok(Some(path))
        }
        Err(JmError::Cancelled) => Ok(None),
        Err(err) => Err(err),
    }
}

fn page_path(chapter_id: i64, filename: &str) -> Result<PathBuf, JmError> {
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
    Ok(chapter_dir.join(format!("{stem}.{extension}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::JmClient;

    #[test]
    fn pre_cancelled_request_returns_none_without_network() {
        let root = std::env::temp_dir().join(format!("m18c-cache-test-{}", std::process::id()));
        let data = root.join("data");
        let cache = root.join("cache");
        crate::storage::init(data, cache).unwrap();

        cancel_page_load(4242);
        let client = JmClient::new().unwrap();
        let result = get_page_path_cancellable(&client, 4242, 1, "00001.webp").unwrap();
        assert!(result.is_none());
    }
}
