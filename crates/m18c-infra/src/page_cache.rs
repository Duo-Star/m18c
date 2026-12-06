//! Decoded page cache on disk, shared by the reader and future downloader.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use tokio_util::sync::CancellationToken;

use crate::JmError;
use crate::jm::JmClient;
use crate::storage;

static CANCELLATIONS: OnceLock<Mutex<HashMap<i64, CancellationToken>>> = OnceLock::new();
static PRE_CANCELLED: OnceLock<Mutex<HashSet<i64>>> = OnceLock::new();
static LIMIT_MB: AtomicU32 = AtomicU32::new(0);
static LAST_ENFORCE_SECS: AtomicU64 = AtomicU64::new(0);

/// Page cache size summary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub files: u64,
    pub bytes: u64,
}

fn cancellations() -> &'static Mutex<HashMap<i64, CancellationToken>> {
    CANCELLATIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn pre_cancelled() -> &'static Mutex<HashSet<i64>> {
    PRE_CANCELLED.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Update the configured page cache limit (zero means unlimited).
pub fn set_limit_mb(value: u32) {
    LIMIT_MB.store(value, Ordering::SeqCst);
}

/// Current cache size under `<cache>/pages`.
pub fn stats() -> Result<CacheStats, JmError> {
    stats_in(&pages_dir()?)
}

/// Delete every cached page and return the freed bytes.
pub fn clear() -> Result<u64, JmError> {
    let directory = pages_dir()?;
    let freed = stats_in(&directory)?.bytes;
    if directory.exists() {
        std::fs::remove_dir_all(&directory).map_err(io_error)?;
    }
    std::fs::create_dir_all(&directory).map_err(io_error)?;
    Ok(freed)
}

/// Delete the oldest cached pages until the cache is under `max_mb`.
pub fn enforce_limit(max_mb: u32) -> Result<u64, JmError> {
    if max_mb == 0 {
        return Ok(0);
    }
    enforce_limit_in(&pages_dir()?, max_mb)
}

fn maybe_enforce_limit() {
    let max_mb = LIMIT_MB.load(Ordering::SeqCst);
    if max_mb == 0 {
        return;
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let last = LAST_ENFORCE_SECS.load(Ordering::SeqCst);
    if now.saturating_sub(last) < 30 {
        return;
    }
    LAST_ENFORCE_SECS.store(now, Ordering::SeqCst);
    if let Err(err) = enforce_limit(max_mb) {
        tracing::warn!(%err, "page cache cleanup failed");
    }
}

fn pages_dir() -> Result<PathBuf, JmError> {
    Ok(storage::paths()?.cache_dir.join("pages"))
}

fn stats_in(directory: &Path) -> Result<CacheStats, JmError> {
    let mut stats = CacheStats::default();
    collect_files(directory, &mut |path| {
        if let Ok(metadata) = path.metadata()
            && metadata.is_file()
        {
            stats.files += 1;
            stats.bytes += metadata.len();
        }
    })?;
    Ok(stats)
}

fn enforce_limit_in(directory: &Path, max_mb: u32) -> Result<u64, JmError> {
    let max_bytes = u64::from(max_mb) * 1024 * 1024;
    let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total = 0u64;
    collect_files(directory, &mut |path| {
        if let Ok(metadata) = path.metadata()
            && metadata.is_file()
        {
            total += metadata.len();
            files.push((
                path.to_path_buf(),
                metadata.len(),
                metadata.modified().unwrap_or(UNIX_EPOCH),
            ));
        }
    })?;

    if total <= max_bytes {
        return Ok(0);
    }

    files.sort_by_key(|(_, _, modified)| *modified);
    let mut freed = 0u64;
    for (path, size, _) in files {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
            freed += size;
        }
    }
    Ok(freed)
}

fn collect_files(directory: &Path, visit: &mut impl FnMut(&Path)) -> Result<(), JmError> {
    if !directory.exists() {
        return Ok(());
    }
    let entries = std::fs::read_dir(directory).map_err(io_error)?;
    for entry in entries {
        let entry = entry.map_err(io_error)?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(io_error)?;
        if file_type.is_dir() {
            collect_files(&path, visit)?;
        } else if file_type.is_file() {
            visit(&path);
        }
    }
    Ok(())
}

fn io_error(err: std::io::Error) -> JmError {
    JmError::Storage(err.to_string())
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
    maybe_enforce_limit();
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
            maybe_enforce_limit();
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

    #[test]
    fn stats_and_limit_work_on_explicit_directory() {
        let root =
            std::env::temp_dir().join(format!("m18c-cache-limit-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let chapter = root.join("1");
        std::fs::create_dir_all(&chapter).unwrap();
        std::fs::write(chapter.join("0001.jpg"), vec![0u8; 1024]).unwrap();
        std::fs::write(chapter.join("0002.jpg"), vec![0u8; 1024]).unwrap();

        let stats = stats_in(&root).unwrap();
        assert_eq!(stats.files, 2);
        assert_eq!(stats.bytes, 2048);

        // 1 MiB is above the current size: nothing is removed.
        assert_eq!(enforce_limit_in(&root, 1).unwrap(), 0);
        assert_eq!(stats_in(&root).unwrap().files, 2);

        let _ = std::fs::remove_dir_all(root);
    }
}
