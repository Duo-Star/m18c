//! Persisted login session (cookies only, never the password).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{JmError, storage};

const SESSION_FILE: &str = "session.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredSession {
    pub uid: String,
    pub username: String,
    pub photo_url: String,
    pub cookies: Vec<(String, String)>,
    #[serde(default)]
    pub cookie_headers: Vec<String>,
    #[serde(default)]
    pub mirror: String,
    #[serde(default)]
    pub updated_at: u64,
}

pub fn path() -> Result<PathBuf, JmError> {
    Ok(storage::paths()?.data_dir.join(SESSION_FILE))
}

pub fn load() -> Result<Option<StoredSession>, JmError> {
    let path = path()?;
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(&path).map_err(io_error)?;
    match serde_json::from_slice(&bytes) {
        Ok(session) => Ok(Some(session)),
        Err(err) => {
            tracing::warn!(%err, "session file is invalid; ignoring it");
            let _ = std::fs::remove_file(&path);
            Ok(None)
        }
    }
}

pub fn save(session: &StoredSession) -> Result<(), JmError> {
    let path = path()?;
    let bytes = serde_json::to_vec_pretty(session)
        .map_err(|err| JmError::Storage(format!("cannot encode session: {err}")))?;
    storage::write_atomic(&path, &bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn clear() -> Result<(), JmError> {
    let path = path()?;
    if path.exists() {
        std::fs::remove_file(&path).map_err(io_error)?;
    }
    Ok(())
}

fn io_error(err: std::io::Error) -> JmError {
    JmError::Storage(err.to_string())
}
