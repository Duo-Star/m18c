# 15 Rust 内核现状

> 更新时间：2026-12-06
> 阶段：设置、队列持久化、本地库存与离线阅读已落地

## 1. 已完成

| 模块 | 状态 | 说明 |
|---|---|---|
| `m18c-domain` | ✅ 基础 | `ComicId` / `ChapterId` / `PageIndex`、`AppError` / `ErrorCode`、`SearchSort`、`SearchComic` / `SearchPage`、`ComicDetail` / `ChapterSummary` |
| `m18c-core` | ◐ 骨架 | `Clock` / `EventSink` 端口；下载/阅读/库/导出的状态机尚未实现 |
| `m18c-infra` | ✅ 网络纵切 | 签名、AES-256-ECB 解密、reqwest + rustls、多线路回退、页缓存、阅读进度、下载引擎、设置、本地库存 |
| `m18c-app` | ◐ 骨架 | 版本 banner；应用服务/AppState 尚未实现 |
| `m18c-bridge` | ✅ 全主流程 | 搜索、详情、章节、页面、登录、下载、设置、缓存、库存、本地阅读 |
| `m18c-cli` | ✅ 搜索/详情/章节/登录/下载 | 读取 settings 的代理/镜像/并发；`download` 支持队列恢复 |
| `m18c-xtask` | ✅ | 分层依赖检查 |

## 2. 已验证

```bash
# CLI
cargo run -p m18c-cli -- search "蓦然回首"
cargo run -p m18c-cli -- comic 384524

# Rust
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p m18c-xtask -- check-layers

# CLI
cargo run -p m18c-cli -- search "蓦然回首"
cargo run -p m18c-cli -- --json search 384524

# Flutter / FRB
cd app
flutter analyze
flutter test
flutter test integration_test/bridge_test.dart -d linux
flutter test integration_test/network_test.dart -d linux

# Android
flutter build apk --debug --target-platform android-arm64
adb install -r build/app/outputs/flutter-apk/app-debug.apk
```

Android 真机（vivo V2465A / Android 15）已实测：

- Rust bridge online
- 搜索 `384524`
- 结果卡片显示封面、标题、作者、分类
- 深色 Material 3 UI 正常
- 下载页：下载 137 页、暂停、继续、完成、删除
- 权限清理后重下，断点跳过已有页

## 3. 未完成

| 模块 | 状态 |
|---|---|
| 登录 / Cookie / 用户信息 | ✅ Flutter 登录页 + `session.json` Cookie 持久化 |
| 每周必看 | ✅ 公开 `/week` / `/week/filter` |
| 收藏夹 | ✅ 列表、文件夹筛选、排序、分页、toggle |
| 漫画详情桥接 + Flutter 详情页 | ✅（封面/作者/标签/简介/章节列表） |
| 章节详情 / scramble_id / 图片 URL | ✅（`/chapter` + `/chapter_view_template`） |
| 下载引擎 / 队列 / 断点续传 | ✅ 队列、并发、暂停/继续/删除、持久化、启动恢复、`comic.json`/`chapter.json`、已存在页跳过 |
| 图片管线 / 阅读器 | ◐ 单页下载/拼块/JPEG + 磁盘页缓存 + Flutter 分页阅读 + 进度持久化 |
| 本地库 / 元数据 | ✅ 扫描、统计、本地优先阅读；索引缓存待做 |
| CBZ / PDF 导出 | ✅ 章节/漫画、ComicInfo.xml、PDF 合并与 outline、跳过策略 |
| 下载速度/限速 | ✅ 每任务速度/ETA、全局页面间隔、可配置退避 |
| 配置 / 代理设置 | ✅ `settings.toml`；线路并发探测/健康缓存待做 |
| 日志 / 诊断 | ☐（CLI 初始化了 tracing，但无文件日志） |

## 4. 已知取舍

- `JmClient` 在 bridge 侧是全局单例，内部持有 Tokio runtime；FRB 调用在 worker 上阻塞执行，不阻塞 Flutter UI。
- 线路目前是“按顺序回退 + 记住成功线路”，还没有并发探测/健康缓存。
- 搜索只做关键词与 JM 号；分页已支持；排序支持 4 种。
- 封面使用固定图片域名，Flutter `Image.network` 直接加载。
- 代理尚未接入配置，当前依赖系统/环境（桌面）或设备网络（Android）。
- 阅读器已使用磁盘页缓存、`reading.json` 进度、拖动预取、`precacheImage`、解码尺寸限制与取消令牌。
- 页面加载取消令牌已实现：`CancellationToken` + `tokio::select!`，并有预取消竞态处理。
- 阅读器底部已改为自绘 `PageScrubber`，拖动跟手、拖动时显示页码气泡。
- 真机验证：退出阅读器再进入会恢复到上次页码。
- 下载页单页失败自动重试 2 次（300/600ms），仍失败则任务失败可手动重试。
- CBZ 导出：`<download_root>/exports/<comic>/<chapter>.cbz`，含 `ComicInfo.xml`。
- PDF 导出：自写 image-only writer，JPEG 直接嵌入；137 页 32MB/约 2.6s，合并 PDF 带 outline。
- 导出跳过：ask/skip/overwrite，元数据写入 `chapter.json.exports`。
- 阅读路径已改成“Rust 写缓存文件 + Flutter `Image.file`”；`getPage` 仍保留用于调试/测试。
- 阅读器本地优先：`getChapterForReading` / `getLocalPagePath`，库存章节可离线打开。
- 设置进程内缓存；网络设置保存后重建 `JmClient`，新请求生效。
- 队列持久化：`downloads.json`，启动恢复 running→queued/paused，历史上限 200。
- 缓存：`stats` / `clear` / `enforce_limit`，设置页可查看与清理。
- 下载引擎：单 dispatcher + 最多 2 个活动章节 + 每章 4 个页面 worker；页面复用 `page_cache`，目标文件已存在则跳过。
- 下载目录：`<root>/<comic_id>/<chapter_id>/NNNN.jpg`，同目录写 `chapter.json`，漫画目录写 `comic.json`；两者都原子写。
- 下载事件：bridge `download_events` 每 400ms 推送变化快照，Flutter Downloads 页直接消费。

## 5. 下一步建议

1. 全局速度统计、Ctrl-C 优雅退出。
2. PDF 导出与导出跳过策略。
3. Flutter 登录页 + 收藏夹。
4. 设置导入/导出、阅读器设置。
5. 本地库存索引缓存与删除/更新。
