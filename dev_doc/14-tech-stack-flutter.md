# 14 技术栈迁移：Flutter UI + Rust 核心

> 状态：已实施（Phase 0 spike 通过）
> 本文件是技术栈的权威说明；旧的 egui/eframe 相关描述已被本文件取代。

## 1. 最终选择

```text
UI:    Flutter 3.50.2 / Dart 3.14
Core:  Rust 1.96 / edition 2024
桥接:  flutter_rust_bridge 2.13
平台:  Linux / Windows / Android（不做 Web）
```

**不是全 Dart。** 理由：

- 下载引擎、图片解码/拼块/转码、CBZ/PDF 导出更适合 Rust。
- CLI 继续保持 Rust 独立实现，与 GUI 共享核心。
- Flutter 负责现代 Material 3 UI、动画、手势与平台集成。
- Rust 侧已有 `domain/core/infra/app` 骨架，保留复用。

## 2. 目录结构（实际）

```text
m18c/
├── Cargo.toml                 # Rust workspace
├── crates/
│   ├── m18c-domain/           # 纯类型、ID、错误码
│   ├── m18c-core/             # 端口、状态机（无 IO）
│   ├── m18c-infra/            # reqwest/fs/image/export 适配器
│   ├── m18c-app/              # 共享应用服务
│   ├── m18c-bridge/           # FRB API（cdylib）
│   ├── m18c-cli/              # Rust CLI
│   └── m18c-xtask/            # 分层检查
├── app/                       # Flutter 应用
│   ├── lib/
│   │   ├── main.dart          # RustLib.init + runApp
│   │   ├── app.dart           # MaterialApp / ThemeMode
│   │   ├── shell/             # 响应式导航壳
│   │   ├── pages/             # 页面
│   │   └── src/rust/          # FRB 生成代码（不要手改）
│   ├── rust_builder/          # cargokit 构建胶水
│   ├── flutter_rust_bridge.yaml
│   ├── android/
│   └── linux/
└── dev_doc/
```

## 3. 边界约定

### 3.1 Rust 负责

- API 签名、AES 解密、线路探测
- 搜索/详情/收藏/每周数据
- 下载队列、并发、限速、断点续传
- 图片下载、解码、拼块、转码
- 本地库扫描、元数据读写
- CBZ/PDF 导出
- CLI

### 3.2 Flutter 负责

- 所有 UI、导航、主题、动画
- 页面状态、表单、错误展示
- 图片展示（`Image.file` / `Image.memory`）
- Android 平台集成（SAF、通知、生命周期、分享）

### 3.3 桥接原则

1. **粗粒度命令**：`search`、`open_reader`、`download`、`export`，不暴露内部模型细节。
2. **事件轻量**：只传 ID、状态、进度、缓存路径。
3. **大对象走文件**：页面图片由 Rust 写入缓存文件，Flutter 用 `Image.file` 读取，不通过 FFI 传 RGBA。
4. **错误映射**：Rust 返回 `anyhow::Result` / 自定义错误，Dart 侧 catch 后展示。
5. **不在 UI 帧里调 Rust**：只发命令、收事件。

## 4. Phase 0 spike 结果

已完成：

- Flutter Linux 窗口可启动。
- `RustLib.init()` 成功加载 `libm18c_bridge.so`。
- `coreVersion()` / `greet()` / `echoAsync()` 往返成功。
- `demoProgress()` 流式事件成功（3 个事件）。
- `failDemo()` 错误成功映射为 Dart 异常。
- `flutter test integration_test/bridge_test.dart -d linux` 通过。
- `flutter build apk --debug --target-platform android-arm64` 成功（约 87MB debug；release 待优化）。

关键修正：

- FRB 生成代码使用 workspace 的 `unsafe_code = "deny"` 会报错 → 对 `frb_generated` 模块 `#[allow(unsafe_code)]`。
- 自动注入的 `mod frb_generated;` 被放在 crate 文档注释之前，导致 `E0753` → 手动移到文档注释之后。
- Cargokit 用 Cargo 包名查找 `lib{package}.so`；包名必须用下划线 `m18c_bridge`，不能用连字符。
- `flutter_rust_bridge.yaml` 的 `rust_root` 相对 `app/` 是 `../crates/m18c-bridge/`。

## 5. 构建与运行

```bash
# Linux
cd app
flutter run -d linux

# Android
flutter build apk --debug --target-platform android-arm64

# 桥接代码重新生成（修改 crates/m18c-bridge/src/api.rs 后）
cd app
flutter_rust_bridge_codegen generate

# Flutter 静态检查 / 单测 / 桥接集成测试
flutter analyze
flutter test
flutter test integration_test/bridge_test.dart -d linux

# Rust
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p m18c-xtask -- check-layers
```

注意：Flutter 不在 PATH 时使用：
`/home/duo/Flutter/flutter_linux_3.50.2-stable/flutter/bin/flutter`。

## 6. 与旧文档的关系

以下内容已被本文件取代：

- `00-index.md` 中 eframe/egui 技术基线
- `03-architecture.md` 中 m18c-ui / m18c-gui 分层
- `04-platform.md` 中 eframe 构建命令
- `07-ui-ux.md` 中 egui 组件实现方式
- `08-roadmap.md` Phase 0/5 的 egui 任务
- `09-backlog.md` 中 egui 相关任务
- `11-risks-decisions.md` ADR-001

阅读顺序：**本文件优先**，其余文档只保留业务与架构思想，UI 实现按本文件执行。

## 6.1 当前进度

- Flutter 壳层 + M3：完成。
- FRB 命令/异步/流/错误：完成。
- 搜索（关键词 + JM 号 + 排序 + 分页）：完成。
- 漫画详情页（封面/作者/标签/简介/章节列表）：完成。
- 基础阅读器（分页、预取相邻页、工具栏、页码）：完成。
- 阅读页磁盘缓存 + 阅读进度续读：完成。
- 自绘页码 Scrubber（跟手拖动 + 页码气泡 + 按压光圈）：完成。
- 拖动预取、`precacheImage`、解码尺寸限制、Rust 取消令牌：完成。
- 阅读器红屏修复；CLI 章节下载基础版：完成。
- 下载引擎 v1（队列/并发/暂停/继续/删除/元数据/事件流）：完成。
- 下载队列持久化与启动恢复：完成。
- 设置页（主题/颜色/语言/网络/下载/缓存）：完成。
- 本地库存扫描与本地优先阅读：完成。
- CBZ / PDF 导出（Library 按钮 + CLI，JPEG 直接嵌入）：完成。
- 下载速度/ETA、可配置退避、页面最小间隔：完成。
- 导出跳过策略、桌面打开目录、Android 分享：完成。
- 下载单页自动重试：完成。
- Android 真机设置页/动态取色/队列恢复/离线阅读：完成。
- Flutter 登录页 + 会话 Cookie：完成。
- 收藏夹页（筛选/排序/分页/取消收藏/下载全部）：完成。
- 每周必看 Tab + 相关推荐：完成。
- Flutter Downloads 页 + 详情页下载入口：完成。
- 登录接口 + CLI 验证：完成（Flutter 登录页待做）。
- Android 真机验证：完成（vivo V2465A / Android 15）。
- 详情/阅读/下载/库存：完成；导出与登录页待实现。

## 7. 后续

- 完成 Android APK 构建与真机验证。
- 把 Phase 5 的 UI 任务改写为 Flutter 页面/组件。
- 建立 `app/lib/features/*` 目录，开始接入真实 API。
- 决定状态管理方案（建议 Riverpod 或 Bloc；Phase 1 前定）。
