//! Local storage roots, provided by the Flutter host.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::JmError;

/// Data and cache roots for the current platform.
#[derive(Debug, Clone)]
pub struct StoragePaths {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

static PATHS: OnceLock<StoragePaths> = OnceLock::new();

/// Initialize storage roots. Safe to call repeatedly with the same paths.
pub fn init(data_dir: PathBuf, cache_dir: PathBuf) -> Result<(), JmError> {
    std::fs::create_dir_all(&data_dir).map_err(io_error)?;
    std::fs::create_dir_all(&cache_dir).map_err(io_error)?;

    if PATHS.get().is_none() {
        let _ = PATHS.set(StoragePaths {
            data_dir,
            cache_dir,
        });
    }
    Ok(())
}

/// Current storage roots, or an error if the Flutter host did not initialize.
pub fn paths() -> Result<&'static StoragePaths, JmError> {
    PATHS
        .get()
        .ok_or_else(|| JmError::Storage("storage is not initialized".to_owned()))
}

/// Write a file atomically (same directory temp + rename).
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), JmError> {
    let parent = path
        .parent()
        .ok_or_else(|| JmError::Storage(format!("path has no parent: {}", path.display())))?;
    std::fs::create_dir_all(parent).map_err(io_error)?;

    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data).map_err(io_error)?;
    std::fs::rename(&tmp, path).map_err(io_error)
}

fn io_error(err: std::io::Error) -> JmError {
    JmError::Storage(err.to_string())
}
