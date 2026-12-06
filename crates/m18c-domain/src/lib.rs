//! Pure domain types for m18c.
//!
//! This crate has no I/O, no async runtime and no UI dependencies. It is the
//! innermost layer of the workspace and may only depend on lightweight,
//! platform-agnostic crates.

#![forbid(unsafe_code)]

pub mod comic;
pub mod error;
pub mod ids;
pub mod search;

pub use comic::{ChapterSummary, ComicDetail};
pub use error::{AppError, ErrorCode};
pub use ids::{ChapterId, ComicId, PageIndex};
pub use search::{SearchComic, SearchPage, SearchSort};

/// Current crate version, useful for diagnostics.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
