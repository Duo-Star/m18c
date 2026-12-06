# 04 平台与构建

> 平台范围：Windows / Linux / Android。Web 路线已放弃，不再纳入构建矩阵。
> 当前开发机：Arch Linux，Android 工具链（SDK/NDK/cargo-ndk/cargo-apk、aarch64-linux-android 目标）已就绪。

## 1. 平台范围

| 平台 | 档位 | 目标 | 说明 |
|---|---|---|---|
| Windows 10+ | 一等 | 安装包 + 便携版 | 主要桌面用户 |
| Linux x86_64 | 一等 | AppImage / tar.gz / deb | 开发机环境 |
| Android 8+ (arm64) | 一等 | APK | 主要移动目标 |
| macOS | 三等 | 可编译 | 不做主动验证，社区贡献 |
| iOS | 不支持 | - | 不在范围 |
| Web | 不支持 | - | 已明确放弃 |

## 2. 能力矩阵

| 能力 | 桌面 | Android |
|---|---|---|
| 任意目录读写 | ✅ | ⚠️ 应用目录 / SAF |
| 选择目录对话框 | ✅ | ⚠️ SAF |
| 打开/定位文件 | ✅ | ⚠️ Intent |
| 后台长任务 | ✅ | ⚠️ 前台服务（P2） |
| 系统钥匙串 | ✅ | ✅ |
| 文件日志 | ✅ | ✅ |
| 多线程 | ✅ | ✅ |
| PDF 生成 | ✅ | ⚠️ Phase 7 评估 |
| CBZ 生成 | ✅ | ✅ |
| 直连/自定义代理 | ✅ | ✅ |
| 即时在线阅读 | ✅ | ✅ |
| 批量下载落盘 | ✅ | ✅ |
| 通知 | ✅ | ✅ |
| 手势阅读 | ⚠️ 鼠标/键盘 | ✅ 触屏 |
| 全屏沉浸 | ✅ | ✅ |

## 3. 构建矩阵

### 3.1 桌面（Flutter + Rust）

```bash
# 开发
cd app
flutter run -d linux

# release
flutter build linux --release

# Rust CLI（不依赖 Flutter）
cargo run -p m18c-cli -- search "关键词"
cargo build --release -p m18c-cli
```

Flutter 负责窗口与 UI；Rust 通过 `crates/m18c-bridge` 编译为 `libm18c_bridge.so`，由 cargokit 自动构建/打包。

Linux 依赖：Flutter Linux 工具链（clang/cmake/ninja/pkg-config/GTK3）。
Windows：Flutter Windows 工具链（Visual Studio C++）。

打包：
- Windows：Flutter 产物 + Rust dll；安装包 Phase 8 决定。
- Linux：Flutter bundle + AppImage / tar.gz。
- Rust CLI 单独打包。

### 3.2 Android（Flutter + Rust）

基线：
- Flutter 3.50+ / Dart 3.14+
- Android SDK 36、NDK 27+（本机 NDK 30）
- Rust targets：`aarch64-linux-android`（模拟器可加 `x86_64-linux-android`）
- 应用 ID：`io.github.duostar.m18c`
- Rust 共享库：`libm18c_bridge.so`，由 `app/rust_builder` + cargokit 构建

```bash
cd app
flutter build apk --debug --target-platform android-arm64
flutter build apk --release --target-platform android-arm64
```

要点：
- Rust 桥接 crate 的 Cargo 包名必须是 `m18c_bridge`（下划线），否则 cargokit 找不到 `libm18c_bridge.so`。
- `android/app/build.gradle.kts` 的 `applicationId`/`namespace` 固定为 `io.github.duostar.m18c`。
- 生命周期：Flutter `WidgetsBindingObserver` + Rust 状态保存；下载/阅读进度持久化。
- 存储：应用私有目录；导出走 SAF（Flutter 插件）。
- 键盘/输入：Flutter 原生输入法，中文输入需真机回归。
- 阅读手势：Flutter GestureDetector/InteractiveViewer。
- 包体：Flutter + Rust release + `strip`/LTO，目标 < 50MB（后续优化）。

### 3.3 macOS（非目标，仅保证可编译）
- 不提供官方产物；不为 macOS 做平台适配。
- 若社区需要，可接受 PR，但不阻塞主线。

## 4. 路径与存储位置

通过 `PathService` 抽象，默认值：

| 平台 | 配置 | 数据 | 缓存 |
|---|---|---|---|
| Linux | `~/.config/m18c/` | `~/.local/share/m18c/` | `~/.cache/m18c/` |
| Windows | `%APPDATA%\m18c\` | `%LOCALAPPDATA%\m18c\` | `%LOCALAPPDATA%\m18c\cache\` |
| macOS | `~/Library/Application Support/m18c/` | 同左 | `~/Library/Caches/m18c/` |
| Android | 应用私有 `files/config/` | `files/data/` | `cache/` |

默认下载目录：
- 桌面：`<data>/漫画下载`
- Android：`<external-files>/漫画下载`（应用专属，卸载删除；导出通过 SAF）

## 5. 平台适配清单

### 5.1 桌面
- 文件选择：`rfd`（原生对话框）。
- 打开目录：`opener` 或平台命令。
- 系统代理：读取环境变量 + 平台设置（Windows 注册表 / Linux gsettings 可选）；提供“直连”覆盖。
- 单实例：可选（`single-instance` crate），避免重复打开。
- 托盘图标：P2。
- 阅读快捷键：方向键/PageUp/PageDown/Home/End/空格/全屏。

### 5.2 Android
- 权限：网络（默认）、通知（Android 13+ 运行时权限）、前台服务（如需后台下载）。
- SAF：导出目录选择用 `ACTION_OPEN_DOCUMENT_TREE`；持久化 URI 权限。
- 分享：接收 JM 链接/文本（Intent filter），P2。
- 返回键：优先退出阅读器/关闭弹层，不直接退出应用。
- 电池优化：提示用户将应用加入白名单（后台下载）。
- 屏幕方向：支持竖屏；横屏自适应；阅读器可锁定方向（P2）。
- 沉浸模式：阅读时可隐藏系统栏。
- 屏幕常亮：阅读时可选（P2）。

## 6. CI 矩阵

| Job | 内容 | 触发 |
|---|---|---|
| fmt | `cargo fmt --check` | PR / push |
| clippy | `cargo clippy --all-targets -- -D warnings` | PR / push |
| test | `cargo test --workspace` | PR / push |
| layers | `cargo xtask check-layers` | PR / push |
| build-linux | `flutter build linux --release` + `cargo build --release -p m18c-cli` | main |
| build-windows | `flutter build windows --release` (windows-latest) + CLI | main |
| build-android | `flutter build apk --release --target-platform android-arm64` | main（可手动） |
| audit | `cargo audit` | 每周 |

> Android 构建在 Phase 0 已验证 Flutter + Rust 桥接；Phase 7 接入真机回归与产物上传。

## 7. 平台相关风险

1. **Android 构建链**：Flutter + cargokit + NDK 版本需要固定；中文输入用 Flutter 原生 IME，真机回归。
2. **Android 生命周期**：进程可能被系统杀死，队列与阅读进度必须持久化。
3. **FRB 构建链**：cargokit 依赖 Cargo 包名/路径/NDK 配置；已固定 `m18c_bridge` 包名与 `../crates/m18c-bridge` 路径。
4. **文件路径非法字符**：Windows 保留名（CON/PRN）、长度限制；目录模板必须过滤。
5. **代理语义**：桌面“系统代理”需要明确实现，不要重复原版的环境变量歧义。
6. **阅读内存**：大图/长条漫在 Android 上容易 OOM；必须限制纹理缓存与预取窗口。
7. **PDF 依赖体积**：Android 上引入 PDF 库会显著增加包体，Phase 7 再决定。
