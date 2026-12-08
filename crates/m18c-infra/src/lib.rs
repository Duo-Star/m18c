//! Concrete adapters for m18c.
//!
//! Phase 1 starts with the jmcomic API client. Network, storage and platform
//! adapters grow here; `m18c-core` remains free of concrete I/O.

#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use m18c_core::ports::Clock;

pub mod bookmarks;
pub mod crypto;
pub mod download;
pub mod export;
pub mod jm;
pub mod library;
pub mod page_cache;
pub mod pdf;
pub mod platform;
pub mod reading;
pub mod search_history;
pub mod session;
pub mod settings;
pub mod storage;

pub use jm::{DEFAULT_MIRRORS, JmClient, JmError};

/// Clock backed by the operating system.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_clock_is_after_2020() {
        let now = SystemClock.now_unix();
        assert!(now > 1_577_836_800, "unexpected clock value: {now}");
    }
}
