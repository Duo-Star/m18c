# m18c

A lightweight, robust jmcomic client for desktop and Android.

- Rust + egui/eframe, no WebView
- Instant chapter reading, no download required
- Download engine with resume, queue persistence and export
- CLI for scripting and diagnostics

## Status

Phase 0: project skeleton and technical validation.

## Build

```bash
cargo build --workspace
cargo run -p m18c-gui
cargo run -p m18c-cli -- --help
```

Android (requires Android SDK/NDK + cargo-apk):

```bash
cargo apk build --lib
```

## Documentation

See [dev_doc/00-index.md](dev_doc/00-index.md).

## License

MIT
