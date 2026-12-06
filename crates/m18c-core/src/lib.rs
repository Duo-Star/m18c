//! m18c core: ports, state machines and use-case orchestration.
//!
//! This crate must stay free of concrete I/O. See `dev_doc/03-architecture.md`.

#![forbid(unsafe_code)]

pub use m18c_domain as domain;

pub mod ports;

/// Returns a short build identifier used by diagnostics.
#[must_use]
pub fn build_id() -> String {
    format!("m18c-core/{}", domain::VERSION)
}
