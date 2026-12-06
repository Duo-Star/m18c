//! Concrete adapters for m18c.
//!
//! Phase 0 contains only a system clock. Network, storage and platform
//! adapters are added in later phases.

#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use m18c_core::ports::Clock;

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
