//! Minimal OS integration for opening exported files and folders.

use std::path::Path;
use std::process::Command;

use crate::JmError;

/// Open a file or directory with the operating system's default handler.
///
/// Android needs an Intent/FileProvider and therefore uses a Flutter-side
/// share/open path instead.
pub fn open_path(path: &Path) -> Result<(), JmError> {
    #[cfg(target_os = "android")]
    {
        let _ = path;
        return Err(JmError::Runtime(
            "opening files is not supported through Rust on Android".to_owned(),
        ));
    }

    #[cfg(not(target_os = "android"))]
    {
        let program = if cfg!(target_os = "windows") {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        Command::new(program)
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|err| JmError::Runtime(format!("cannot open {}: {err}", path.display())))
    }
}
