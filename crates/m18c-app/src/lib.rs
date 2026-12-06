//! Application services shared by the GUI and CLI frontends.

#![forbid(unsafe_code)]

pub use m18c_core as core;
pub use m18c_domain as domain;

/// Human-readable application banner.
#[must_use]
pub fn banner() -> String {
    format!("m18c {} ({})", domain::VERSION, core::build_id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_contains_version() {
        assert!(banner().contains(domain::VERSION));
    }
}
