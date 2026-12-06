//! Pure domain types for m18c.
//!
//! This crate has no I/O, no async runtime and no UI dependencies. It is the
//! innermost layer of the workspace and may only depend on lightweight,
//! platform-agnostic crates.

#![forbid(unsafe_code)]

pub mod error;
pub mod ids;

pub use error::{AppError, ErrorCode};
pub use ids::{ChapterId, ComicId, PageIndex};

/// Current crate version, useful for diagnostics.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
