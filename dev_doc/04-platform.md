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

### 3.1 桌面

```bash
# 开发
cargo run -p m18c-gui
cargo run -p m18c-cli -- search "关键词"

# release
cargo build --release -p m18c-gui -p m18c-cli
```

Linux 注意：eframe 需要启用 `x11` / `wayland` feature（0.30 起默认不启用 Linux 后端）。
建议：

```toml
eframe = { version = "0.38", default-features = false, features = ["wgpu", "wayland", "x11", "default_fonts"] }
```

打包：
- Windows：`cargo-wix` 或 `Inno Setup`（Phase 8 决定）。
- Linux：`cargo-appimage` / 手工 AppImage。
- 便携版：单二进制 + 资源目录。

### 3.2 Android

基线：
- NDK r27+
- `cargo-ndk`、`cargo-apk`
- targets：`aarch64-linux-android`、`armv7-linux-androideabi`、`x86_64-linux-android`（模拟器）
- eframe feature：`android-native-activity`
- wgpu 需启用 GLES 后端

```toml
[package.metadata.android]
package = "com.example.m18c"
label = "m18c"
resources = "android/res"
build_targets = ["aarch64-linux-android", "armv7-linux-androideabi"]

[package.metadata.android.application]
icon = "@mipmap/ic_launcher"
```

```bash
cargo apk build --lib --release
cargo apk run --lib
```

要点：
- `android_main` 入口 + `android_logger`。
- 窗口 inset：处理状态栏/导航栏，使用 winit 的 safe area（或后续版本提供的能力）。
- 生命周期：`on_pause` / `on_resume` 时保存配置、队列、阅读进度；暂停下载策略待定。
- 存储：默认使用 app-specific external files dir；导出走 SAF。
- 键盘：egui 0.36 起移动端 IME 改善，但仍需真机验证中文输入。
- 阅读：触屏手势（点击区域、滑动、捏合缩放）、沉浸模式、屏幕常亮（P2）。
- 包体：release + strip + LTO，目标 < 20MB。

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
| build-linux | `cargo build --release` | main |
| build-windows | `cargo build --release` (windows-latest) | main |
| build-android | `cargo apk build --lib --release` | main（可手动） |
| audit | `cargo audit` | 每周 |

> Android 构建在 Phase 0 先做“能编译”的 job，Phase 7 接入产物上传。

## 7. 平台相关风险

1. **Android 输入法与键盘**：egui 移动端输入仍在演进，中文输入需真机验证。
2. **Android 生命周期**：进程可能被系统杀死，队列与阅读进度必须持久化。
3. **wgpu 后端差异**：Android 需要 GLES；某些设备驱动有兼容问题，提供 `glow` 回退开关。
4. **文件路径非法字符**：Windows 保留名（CON/PRN）、长度限制；目录模板必须过滤。
5. **代理语义**：桌面“系统代理”需要明确实现，不要重复原版的环境变量歧义。
6. **阅读内存**：大图/长条漫在 Android 上容易 OOM；必须限制纹理缓存与预取窗口。
7. **PDF 依赖体积**：Android 上引入 PDF 库会显著增加包体，Phase 7 再决定。
