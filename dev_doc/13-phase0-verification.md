# 13 Phase 0 验证记录

> 日期：2026-12-06
> 状态：进行中
> 注意：2.3–2.6 记录的是早期 egui 方案，已废弃；2.7 为 Flutter + Rust 的最终方案。

## 1. 环境

| 项 | 值 |
|---|---|
| OS | Arch Linux x86_64 |
| Rust | 1.96.0 |
| Cargo | 1.96.0 |
| edition | 2024 |
| GUI | Flutter 3.50.2（早期 egui 方案已废弃） |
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
- `cargo apk build --lib` 成功产出 `target/debug/apk/m18c.apk`（debug，约 240MB；release 体积优化在 Phase 8）。
- 应用包名：`io.github.duostar.m18c`；显示名：`m18c`。
- 真机：vivo V2465A，Android 15（SDK 35），arm64-v8a。

### 2.6 CI

`.github/workflows/ci.yml`：

- `check`：fmt / clippy / test / layers / release build。
- `android-check`：`cargo ndk -t arm64-v8a check -p m18c-gui`。

### 2.7 技术栈迁移：Flutter + Rust（2026-12）

egui/eframe 方案已被放弃，改为：

- Flutter 3.50 / Dart 3.14 负责 UI（Material 3）。
- Rust 保留 `domain/core/infra/app/cli`；新增 `crates/m18c-bridge`（FRB API）。
- 删除 `crates/m18c-ui` 与 `crates/m18c-gui`。
- `app/` 为 Flutter 工程；`app/rust_builder` + cargokit 构建 Rust 共享库。
- 应用 ID：`io.github.duostar.m18c`。

已完成验证：

- `flutter analyze`：0 issue。
- `flutter test`：通过。
- `flutter test integration_test/bridge_test.dart -d linux`：通过（命令、异步、流、错误映射）。
- `flutter build linux --debug`：成功，应用可启动。
- Android APK：`flutter build apk --debug --target-platform android-arm64` 成功，产物 `app/build/app/outputs/flutter-apk/app-debug.apk`（约 87MB，debug）。真机安装待验证。
- Rust：`cargo fmt` / `clippy` / `test` / `check-layers` 通过。

关键坑与修正：

1. Cargokit 按 Cargo 包名查找 `lib{package}.so`；桥接 crate 包名必须用 `m18c_bridge`（下划线）。
2. `flutter_rust_bridge.yaml` 的 `rust_root` 相对 `app/` 应为 `../crates/m18c-bridge/`。
3. 生成的 `frb_generated.rs` 含 `unsafe`，workspace `unsafe_code = "deny"` 下需对模块 `#[allow(unsafe_code)]`。
4. 自动注入的 `mod frb_generated;` 必须放在 crate 文档注释之后，否则 `E0753`。

### 2.8 Phase 1 第一条纵切：搜索

已实现：

- Rust `m18c-infra`：
  - 签名 `md5(ts + secret)`
  - AES-256-ECB 解密 + PKCS#7 校验
  - `/search` 接口、`/album` 接口
  - 多线路回退（默认从 `www.cdnhth.net` / `www.cdnbea.net` 开始）
  - JM 号搜索（`/search` 返回 redirect → 拉取 `/album`）
- Rust `m18c-bridge`：`searchComics(keyword, page, sort)` DTO
- Rust CLI：`m18c search` 可用，支持 `--json`
- Flutter：搜索页（关键词、排序、分页、封面、加载/错误/空状态）

实测：

```text
m18c search "蓦然回首"     -> 2 条
m18c --json search 384524  -> 1 条（驀然回首）
```

Android 真机（vivo V2465A / Android 15）实测：

- 安装 APK 成功，应用启动。
- Rust bridge online。
- 搜索 `384524` 返回 1 条结果，封面/标题/作者正常。
- 点击结果进入详情页：封面、标题、作者、标签、简介、章节列表正常。
- 单行本无 series 时按产品规则补 `第1话`（chapter id = comic id）。
- 点击章节进入阅读器：137 页，PageView 滑动/预取/工具栏/页码正常。
- 阅读页磁盘缓存（`cache/pages/384524/00001.jpg` 等）与 `files/reading.json` 进度已实测。
- 退出阅读器后重新进入，恢复到第 2 页（`2 / 137`）。
- 底部自绘 `PageScrubber`：拖动跟手、页码气泡、按压光圈、无白色中心；widget test 覆盖。
- 拖动预取 + `precacheImage` + Rust `CancellationToken` 取消已接入；快速拖动无崩溃。
- 修复阅读器打开时 `Null check operator used on a null value` 红屏（底部栏在章节未就绪时求值 `_chapter!`）。
- 新增 CLI 下载基础版：`m18c download 384524 --out /tmp/dl --limit 2`，复用页缓存输出编号 JPEG。
- 登录接口实测成功（uid=21713260）；仅请求一次，未做高频测试。
- 深色 Material 3 布局与底部导航正常。

Flutter 网络集成测试：

```text
flutter test integration_test/network_test.dart -d linux
-> search by JM id / keyword search 均通过
```

## 3. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ |
| `cargo test --workspace` | ✅（7 个测试） |
| `cargo run -p m18c-xtask -- check-layers` | ✅ |
| `cargo check --target aarch64-linux-android -p m18c-gui` | ✅ |
| `flutter build linux --debug` | ✅ 产物可启动 |
| `flutter analyze` / `flutter test` | ✅ |
| `flutter test integration_test/bridge_test.dart -d linux` | ✅ |
| `flutter build apk --debug --target-platform android-arm64` | ✅ 产出 app-debug.apk |
| CLI `search` / `--json search` | ✅ 真实接口返回 |
| `flutter test integration_test/network_test.dart -d linux` | ✅（搜索/详情） |
| Android 真机详情页 | ✅ 封面/简介/章节列表 |
| Android 真机阅读器 | ✅ 翻页/预取/工具栏 |
| Android 真机下载页 | ✅ 队列/进度/暂停/继续/删除，137/137 |
| CLI 下载与断点 | ✅ 384524 中断后续传完成 137/137 |
| Linux 设置/库存集成测试 | ✅ 设置页、中英切换、库存、离线阅读 |
| 设置持久化 | ✅ `settings.toml` 实际写入并重载 |
| 下载队列持久化 | ✅ Rust 单测覆盖保存/恢复/running→paused |
| Android 设置页 | ✅ 主题/动态取色/中英切换，settings.toml 落盘 |
| Android 队列恢复 | ✅ 完成后重启仍显示，Linux 测试覆盖 paused 恢复 |
| Android 离线阅读 | ✅ 关闭 Wi‑Fi/数据后从库存打开 137 页章节 |
| CBZ 导出 | ✅ CLI 导出 32MB CBZ，ComicInfo.xml 正确 |
| PDF 导出 | ✅ 直接嵌入 JPEG；137 页 32MB，约 2.6s，pdfinfo/渲染通过；Android 真机通过 |
| 导出跳过 | ✅ skip 不覆盖，overwrite 覆盖 |
| 下载速度/退避/间隔 | ✅ 设置项与事件字段接通；Rust 单测覆盖配置 |
| Android 分享 | ✅ PDF 导出后分享面板正常弹出并显示文件 |
| 登录会话 | ✅ 保存 mirror + 原始 Set-Cookie；重启/覆盖安装后收藏仍可读 |
| 收藏夹 API/UI | ✅ 13 条收藏可读取；列表/排序/分页已接入 |
| 每周必看 | ✅ `/week` + `/week/filter` 公开接口，搜索页 Tab |
| 相关推荐 | ✅ `/album.related_list` 接入详情页 |
| CLI `login` | ✅ 一次成功（账号信息仅本地） |
| `cargo apk build --lib` | ✅ 产出 `target/debug/apk/m18c.apk` |

## 4. 偏差与决策

1. **eframe 版本**：规划写的是 0.37，实际使用 0.38（当前最新）。文档已同步。
2. **egui 0.38 API 变化**：App 入口改为 `ui()`，面板改为 `Panel`。Phase 5 的 UI 代码需按新 API 写。
3. **Android feature**：eframe 默认 `accesskit` 与 `android-native-activity` 冲突，已改为按平台分别声明依赖。
4. **不使用 Web**：CI 与 crate 中没有任何 wasm/trunk 分支。

## 5. 下一步

- [ ] 创建 AVD 或连接真机，安装并启动 `target/debug/apk/m18c_gui.apk`。
- [ ] Flutter M3 截图与交互验收（浅/深色、窄/宽屏）。
- [ ] 图片解码/拼块微基准（Phase 2 前置）。
- [ ] `cargo-deny` 配置与依赖审计。
- [ ] 启动/内存基线记录。
- [ ] 验证 Flutter release APK 体积与启动性能。
