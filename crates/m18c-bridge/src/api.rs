//! Public bridge API consumed by Flutter through `flutter_rust_bridge`.

use std::thread;
use std::time::Duration;

use crate::frb_generated::StreamSink;

/// Lightweight progress event used by the Phase 0 integration spike.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoProgress {
    pub current: u32,
    pub total: u32,
    pub message: String,
}

/// Returns the shared Rust version string.
#[must_use]
pub fn core_version() -> String {
    m18c_app::domain::VERSION.to_owned()
}

/// Simple round-trip used to verify the bridge.
#[must_use]
pub fn greet(name: String) -> String {
    format!("Hello, {name}! — from Rust {}", core_version())
}

/// Async round-trip used to verify async support.
pub async fn echo_async(value: String) -> String {
    value
}

/// Fails on purpose, to verify Rust -> Dart error mapping.
pub fn fail_demo() -> anyhow::Result<()> {
    anyhow::bail!("this is an intentional bridge error")
}

/// Emits progress events on a background thread.
///
/// The stream is used by the Flutter shell to validate event delivery and
/// cancellation behavior before the real download engine lands.
pub fn demo_progress(total: u32, sink: StreamSink<DemoProgress>) {
    thread::spawn(move || {
        for current in 0..=total {
            let last = current == total;
            let message = if last {
                "done".to_owned()
            } else {
                format!("step {current}/{total}")
            };
            if sink
                .add(DemoProgress {
                    current,
                    total,
                    message,
                })
                .is_err()
            {
                // Dart side cancelled the subscription.
                return;
            }
            thread::sleep(Duration::from_millis(250));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greet_contains_version() {
        let text = greet("m18c".to_owned());
        assert!(text.contains("m18c"));
        assert!(text.contains(core_version().as_str()));
    }
}
