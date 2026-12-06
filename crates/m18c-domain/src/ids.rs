use std::fmt;

use serde::{Deserialize, Serialize};

/// Stable identifier for a comic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ComicId(pub i64);

/// Stable identifier for a chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChapterId(pub i64);

/// Zero-based page index inside a chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PageIndex(pub u32);

impl ComicId {
    #[must_use]
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl ChapterId {
    #[must_use]
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl PageIndex {
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

impl From<i64> for ComicId {
    fn from(value: i64) -> Self {
        Self(value)
    }
}

impl From<i64> for ChapterId {
    fn from(value: i64) -> Self {
        Self(value)
    }
}

impl From<u32> for PageIndex {
    fn from(value: u32) -> Self {
        Self(value)
    }
}

impl fmt::Display for ComicId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Display for ChapterId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Display for PageIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_transparent_in_json() {
        assert_eq!(serde_json::to_string(&ComicId(42)).unwrap(), "42");
        assert_eq!(serde_json::to_string(&ChapterId(7)).unwrap(), "7");
        assert_eq!(serde_json::to_string(&PageIndex(3)).unwrap(), "3");
    }

    #[test]
    fn page_index_saturates() {
        assert_eq!(PageIndex::new(u32::MAX).next(), PageIndex(u32::MAX));
    }
}
