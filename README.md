# m18c

A lightweight, robust jmcomic client for desktop and Android.

Repository: <https://github.com/Duo-Star/m18c>

- Flutter (Material 3) UI + Rust core via `flutter_rust_bridge`
- Instant chapter reading, no download required
- Download engine with resume, queue persistence and export
- Rust CLI for scripting and diagnostics
- No WebView, no Web build

## Status

Phase 0: Flutter + Rust integration spike (Linux / Android).

## Build

```bash
# Flutter app (Linux)
cd app
flutter run -d linux

# Android
cd app
flutter build apk --debug --target-platform android-arm64

# Rust CLI
cargo run -p m18c-cli -- --help
```

## Documentation

See [dev_doc/00-index.md](dev_doc/00-index.md) and the authoritative tech stack note
[dev_doc/14-tech-stack-flutter.md](dev_doc/14-tech-stack-flutter.md).

## License

MIT
