//! Flutter <-> Rust bridge.
//!
//! Keep this boundary coarse-grained: commands and lightweight events only.
//! Heavy data (images, files) should be passed as cache paths, not large byte
//! arrays.

#[allow(unsafe_code)]
mod frb_generated; /* AUTO INJECTED BY flutter_rust_bridge. This line may not be accurate, and you can change it according to your needs. */

pub mod api;
