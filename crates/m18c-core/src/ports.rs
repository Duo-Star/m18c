//! Narrow interfaces implemented by `m18c-infra`.
//!
//! Keep these traits small. They exist to isolate time, I/O, platform and
//! runtime differences, not to abstract pure computation.

/// Wall-clock abstraction, injectable in tests.
pub trait Clock: Send + Sync {
    /// Current Unix timestamp in seconds.
    fn now_unix(&self) -> u64;
}

/// Receives lightweight application events.
pub trait EventSink: Send + Sync {
    fn emit(&self, event: CoreEvent);
}

/// Minimal event set for Phase 0. It will grow with the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreEvent {
    Ready,
}
