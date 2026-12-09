<p align="center">
  <img src="design/icon-c-taro.png" width="112" alt="m18c app icon">
</p>

# m18c

Android 和 Linux 上的 18Comic（JM）客户端。界面使用 Flutter Material 3，网络、存储和下载逻辑在 Rust 侧。

[![CI](https://github.com/Duo-Star/m18c/actions/workflows/ci.yml/badge.svg)](https://github.com/Duo-Star/m18c/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Duo-Star/m18c)](https://github.com/Duo-Star/m18c/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Android%20%7C%20Linux-555)](https://github.com/Duo-Star/m18c)
[![Flutter](https://img.shields.io/badge/Flutter-Material%203-02569B?logo=flutter&logoColor=white)](https://flutter.dev)
[![Rust](https://img.shields.io/badge/Rust-core-000000?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

[下载最新版](https://github.com/Duo-Star/m18c/releases/latest) · [问题反馈](https://github.com/Duo-Star/m18c/issues) · [版本记录](https://github.com/Duo-Star/m18c/releases)

> 这是非官方客户端，与 18Comic 官方无关。仅供研究学习，使用前请确认你所在地区的法律法规。

## 功能

### 发现与搜索

- 首页推荐货架、最新更新和每周必看
- 排行榜：日榜、周榜、月榜
- 连载更新：按周一至周日筛选
- 推荐货架“查看全部”和最新更新“加载更多”
- 搜索漫画名或 JM 号
- 详情页点击标签、作者名，直接打开对应搜索

### 阅读

- 在线读取章节，不需要先下载
- 纵向滚动和左右翻页两种模式
- 宽屏横屏自动切换双页，窄屏保持单页
- 章节末尾自动下一章，可关闭
- 键盘方向键、空格、PageUp / PageDown 翻页
- 桌面滚轮翻页
- 点击区域、双击缩放、阅读背景、屏幕常亮
- 页、章节、漫画三种书签，保存在本地

### 下载与库存

- 多线程下载队列，支持暂停、继续、重试
- 下载进度、速度、剩余时间
- 队列持久化，重启后可以恢复
- Android 前台服务，切到后台继续下载
- 下载完成后离线阅读
- 库存按名称或 JM 号搜索，按名称、更新时间、大小排序
- 检查更新：发现线上新增章节后直接加入下载队列
- 本地封面缓存，断网也能显示已下载漫画的封面
- `library.json` 索引缓存，减少重复扫描
- 导出 CBZ / PDF

### 账号与收藏

- 登录并保存会话
- 浏览收藏夹
- 收藏夹批量下载、批量导出

### 设置

- Material 3 主题、动态取色、浅色 / 深色模式
- 中文 / English
- 代理和镜像设置
- 下载并发数、重试次数、页面间隔
- 页面缓存、导出覆盖策略
- 阅读器默认模式、方向、背景和操作选项

## 界面预览

![首页](docs/screenshots/home.png)

| 首页 | 阅读器 | 下载 |
|:---:|:---:|:---:|
| ![](docs/screenshots/android_home.jpg) | ![](docs/screenshots/reader.jpg) | ![](docs/screenshots/downloads.jpg) |
| 发现流、最新更新、排行榜和连载入口 | 纵向 / 翻页阅读，宽屏双页 | 下载队列、进度与状态 |

| 库存 | 详情 | 设置 |
|:---:|:---:|:---:|
| ![](docs/screenshots/library.jpg) | ![](docs/screenshots/detail.jpg) | ![](docs/screenshots/settings.jpg) |
| 搜索、排序、检查更新、本地书签 | 作者搜索、书签、章节折叠 | 主题、网络、下载与阅读器设置 |

## 安装

### Android

从 [Releases](https://github.com/Duo-Star/m18c/releases/latest) 下载：

```text
m18c-android-arm64.apk
```

- Android 7.0 及以上
- arm64 设备
- 使用正式签名
- 如果之前安装过 debug 签名版本，需要先卸载再安装

### Linux

从 [Releases](https://github.com/Duo-Star/m18c/releases/latest) 下载：

```text
m18c-linux-x64.tar.gz
```

解压后运行 `m18c`。当前只提供 x86_64 构建。

## 构建

需要：

- Flutter 3.50+
- Rust stable（edition 2024）
- Linux 构建依赖：clang、cmake、ninja、pkg-config、GTK 3 开发包
- Android 构建额外需要 JDK 21、Android SDK、NDK 和 `aarch64-linux-android` Rust target

### Linux

```bash
cd app
flutter pub get
flutter run -d linux
```

### Android

```bash
cd app
flutter build apk --release --target-platform android-arm64
```

正式发布由 CI 使用 `--obfuscate` 和 `--split-debug-info` 构建。本地没有 `app/android/key.properties` 时会回退到 debug 签名，方便调试。

### Rust CLI

```bash
cargo run -p m18c-cli -- --help
```

常用命令：

```text
m18c search <keyword> [--page N] [--sort latest|views|pictures|likes]
m18c comic <comic-id>
m18c pages <chapter-id>
m18c page <chapter-id> <filename> --out <path>
m18c login <username>
m18c download <comic-id> [--chapter ID] [--out DIR]
m18c export <comic-id> [--format cbz|pdf]
m18c doctor
```

### 测试

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

cd app
flutter analyze
flutter test
```

Linux 集成测试需要可用的 X11 / Xvfb 环境：

```bash
xvfb-run -a flutter test integration_test/settings_library_test.dart -d linux
```

## 项目结构

```text
app/                 Flutter 界面
crates/m18c-domain/  领域模型
crates/m18c-core/    核心逻辑
crates/m18c-infra/   JM 接口、下载、存储、导出
crates/m18c-app/     应用服务
crates/m18c-bridge/  Flutter <-> Rust 桥接
crates/m18c-cli/     命令行工具
crates/m18c-xtask/   构建辅助任务
```

## 说明

- 不使用 WebView，也没有 Web 构建
- 发布构建目前只包含 Android arm64 和 Linux x86_64
- 网络功能依赖可用的镜像；镜像不可用时可以在设置中调整
- 下载文件、书签、历史记录均保存在本地

## License

[MIT](LICENSE)
