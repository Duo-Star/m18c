# 13 Phase 0 验证记录

> 日期：2026-12-06
> 状态：进行中

## 1. 环境

| 项 | 值 |
|---|---|
| OS | Arch Linux x86_64 |
| Rust | 1.96.0 |
| Cargo | 1.96.0 |
| edition | 2024 |
| GUI | egui / eframe 0.38.0 |
| Android NDK | 30.0.16248370 |
| Android SDK | platforms/android-36, build-tools/36.0.0 |
| cargo-ndk | 4.1.2 |
| cargo-apk | 安装中（Phase 0 后续验证） |
| JDK | OpenJDK 21.0.13 |

## 2. 已完成

### 2.1 工程骨架

```text
m18c/
├── Cargo.toml            # workspace, resolver 3, edition 2024
├── rust-toolchain.toml
├── rustfmt.toml
├── .gitignore
├── LICENSE
├── README.md
├── .github/workflows/ci.yml
├── dev_doc/
├── android/res/          # 预留
└── crates/
    ├── m18c-domain/
    ├── m18c-core/
    ├── m18c-infra/
    ├── m18c-app/
    ├── m18c-ui/
    ├── m18c-gui/
    ├── m18c-cli/
    └── m18c-xtask/
```

### 2.2 分层规则

`m18c-xtask check-layers` 已实现并接入 CI：

- `domain` 不依赖任何 `m18c-*` crate。
- `core` 只依赖 `domain`，源码禁止出现 `reqwest` / `tokio` / `std::fs` / `egui`。
- `app` 只依赖 `domain` + `core`。
- `infra` 只依赖 `domain` + `core`。
- `ui` 只依赖 `egui`。
- `gui` / `cli` 作为前端，依赖方向正确。

### 2.3 桌面 GUI

- eframe 窗口可启动。
- Material 3 token（浅色/深色）已落地。
- 演示页包含：导航、颜色角色、按钮、Chip、输入框、滑块、进度条、复选框。
- 主题切换可用（按钮点击有日志）。
- 依赖 egui 0.38 的新 API：
  - `eframe::App::ui(&mut self, ui, frame)`（不再是 `update`）
  - `egui::Panel::top/left`（不再是 `TopBottomPanel/SidePanel`）

### 2.4 CLI

```bash
cargo run -p m18c-cli -- --help
cargo run -p m18c-cli -- doctor
cargo run -p m18c-cli -- pages 123 --json
```

`search` / `comic` / `pages` 目前为占位实现，Phase 1 接入真实接口。

### 2.5 Android

- `cargo check --target aarch64-linux-android -p m18c-gui` 通过。
- eframe 使用 `android-native-activity` feature，关闭默认 `accesskit`（与 Android 冲突）。
- `android_main` 入口已写入 `m18c-gui/src/lib.rs`。
- 图标已生成到 `crates/m18c-gui/android/res/mipmap-*`。
- `cargo apk build --lib` 成功产出 `target/debug/apk/m18c_gui.apk`（debug，约 240MB；release 体积优化在 Phase 8）。
- 真机/模拟器启动待验证（当前环境未创建 AVD，也未连接设备）。

### 2.6 CI

`.github/workflows/ci.yml`：

- `check`：fmt / clippy / test / layers / release build。
- `android-check`：`cargo ndk -t arm64-v8a check -p m18c-gui`。

## 3. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ |
| `cargo test --workspace` | ✅（7 个测试） |
| `cargo run -p m18c-xtask -- check-layers` | ✅ |
| `cargo check --target aarch64-linux-android -p m18c-gui` | ✅ |
| `cargo run -p m18c-gui` | ✅ 窗口启动，交互正常 |
| `cargo apk build --lib` | ✅ 产出 `target/debug/apk/m18c_gui.apk` |

## 4. 偏差与决策

1. **eframe 版本**：规划写的是 0.37，实际使用 0.38（当前最新）。文档已同步。
2. **egui 0.38 API 变化**：App 入口改为 `ui()`，面板改为 `Panel`。Phase 5 的 UI 代码需按新 API 写。
3. **Android feature**：eframe 默认 `accesskit` 与 `android-native-activity` 冲突，已改为按平台分别声明依赖。
4. **不使用 Web**：CI 与 crate 中没有任何 wasm/trunk 分支。

## 5. 下一步

- [ ] 创建 AVD 或连接真机，安装并启动 `target/debug/apk/m18c_gui.apk`。
- [ ] M3 spike 截图与结论（对比 `egui-material3`）。
- [ ] 图片解码/拼块微基准（Phase 2 前置）。
- [ ] `cargo-deny` 配置与依赖审计。
- [ ] 启动/内存基线记录。
- [ ] 配置 release profile（strip/LTO）并验证 release APK 体积。
