# 16 交接与下一步

> 更新时间：2026-12-06
> 用途：上下文压缩前的状态快照。新会话先读本文件。

## 1. 当前阶段

已完成：

- Flutter + Rust 混合架构（FRB 2.13）
- 搜索 / 漫画详情 / 章节阅读
- 阅读页磁盘缓存、阅读进度、续读
- 阅读器分页、预取、取消令牌、拖动预览、页码 Scrubber
- 登录接口（后端 + CLI，单次真机验证）
- CLI：搜索、详情、章节列表、单页下载、漫画/章节下载（含断点）
- 下载引擎 v1：队列、并发、暂停/继续/删除、`comic.json` / `chapter.json`、事件流
- Flutter Downloads 页与详情页下载入口
- Android 真机验证（vivo V2465A / Android 15）

未完成：

- 下载队列持久化与启动恢复
- 自动重试/退避、速度统计、Ctrl-C 优雅退出
- 本地库存扫描、本地阅读
- Flutter 登录页、收藏夹、每周必看
- CBZ / PDF 导出
- 设置页（线路、代理、目录、格式）
- 阅读历史、书签、章节切换

## 2. 目录速览

```text
m18c/
├── crates/
│   ├── m18c-domain/     纯类型（ID、搜索、漫画、章节、用户）
│   ├── m18c-core/       端口（Clock/EventSink），状态机待完善
│   ├── m18c-infra/      crypto、jm、page_cache、reading、storage、download
│   ├── m18c-app/        共享应用服务（目前很薄）
│   ├── m18c-bridge/     FRB API（cdylib）
│   ├── m18c-cli/        CLI
│   └── m18c-xtask/      分层检查
├── app/                 Flutter 应用
│   ├── lib/pages/       search、comic_detail、chapter_reader、downloads
│   ├── lib/widgets/     page_scrubber
│   └── lib/src/rust/    FRB 生成代码
└── dev_doc/
```

## 3. 可用命令

Flutter 不在 PATH，使用：

```bash
export PATH="/home/duo/Flutter/flutter_linux_3.50.2-stable/flutter/bin:$PATH"
```

### Rust

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p m18c-xtask -- check-layers
```

### Flutter

```bash
cd app
flutter analyze
flutter test
flutter run -d linux
flutter build apk --debug --target-platform android-arm64
flutter test integration_test/bridge_test.dart -d linux
flutter test integration_test/network_test.dart -d linux
```

### CLI

```bash
cargo run -p m18c-cli -- search "蓦然回首"
cargo run -p m18c-cli -- --json search 384524
cargo run -p m18c-cli -- comic 384524
cargo run -p m18c-cli -- pages 384524
cargo run -p m18c-cli -- page 384524 00001.webp --out /tmp/page1.jpg
cargo run -p m18c-cli -- download 384524 --out /tmp/dl --limit-chapters 1
cargo run -p m18c-cli -- download 384524 --chapter 384524 --out /tmp/dl
cargo run -p m18c-cli -- login duo2722   # 密码从 M18C_PASSWORD 读取
```

> 桌面代理当前需要环境变量：
> `HTTPS_PROXY=http://127.0.0.1:7897 HTTP_PROXY=http://127.0.0.1:7897`

## 4. 关键实现点

- `JmClient` 自带 Tokio runtime，FRB 同步调用在 worker 线程执行；bridge 侧用 `Arc<JmClient>` 共享登录 Cookie。
- 多线路回退：`DEFAULT_MIRRORS`，成功线路缓存。
- 图片：下载 → WebP 解码 → 纵向拼块 → JPEG → 磁盘缓存。
- 阅读：`PageScrubber` 拖动预览，120ms 节流预取目标页。
- 取消：`getPagePathCancellable(requestId, ...)` + `cancelPageLoad`；
  Rust 用 `CancellationToken` + `tokio::select!` 真正中止请求。
- 进度：`reading.json`（data 目录），按 chapter_id 记录。
- 存储根：Flutter `path_provider` 获取，`initStorage()` 注入 Rust。
- 阅读解码宽度：`ResizeImage(width = 屏幕物理宽度 × 1.5)`。

### 下载引擎 v1

```text
m18c-infra/src/download.rs
  DownloadManager::global()
  enqueue(client, request, root)
  pause / resume / remove / list / get
  dispatch -> 最多 2 个活动章节
  run_job -> 每章最多 4 个页面 worker
  page_cache::get_page_path -> 已存在页跳过
```

- 目录：`<downloads_root>/<comic_id>/<chapter_id>/0001.jpg`
- `downloads_root` 默认 `<data_dir>/downloads`；CLI 可用 `--out` 覆盖
- 漫画元数据：`<comic_id>/comic.json`
- 章节元数据：`<chapter_id>/chapter.json`（图片原名、页数、已下载、完成）
- 两处元数据都用 `storage::write_atomic` 原子写
- 同一漫画/章节重复入队会返回已有 job id
- 删除会清理章节目录并从 `comic.json` 移除条目
- bridge：`enqueueChapterDownload` / `enqueueComicDownload` / `listDownloads` /
  `pauseDownload` / `resumeDownload` / `removeDownload` / `downloadEvents`
- Flutter：Downloads 页通过 `downloadEvents()` 订阅快照，详情页可下载全部或单章

## 5. 本轮完成

- 下载引擎 v1（队列/并发/暂停/继续/删除/断点/元数据）
- CLI `download` 改为漫画级：`--chapter` 多选、`--limit-chapters`、`--out`
- bridge 下载 DTO、命令与事件流
- Flutter Downloads 页（进度、状态、暂停/继续/重试/删除）
- 详情页下载全部 + 单章下载按钮
- CLI 本地验证：384524 下载 49 页后中断，再次运行跳过已有页并完成 137/137
- Android 真机：下载 137 页、暂停/继续、完成、删除并清理文件

## 6. 已知问题

1. 下载队列只在内存中，重启后不会恢复任务列表；已完成的章节仍可通过元数据/文件续传。
2. 下载输出为拼块后的 JPEG（GIF 原样），不是原始 WebP；格式/质量配置未接入。
3. 页面下载经过页缓存，内存占用随单页解码大小增长；尚未做流式落盘。
4. 自动重试/退避、全局速度、最小间隔未实现；失败任务需手动 resume。
5. 删除任务没有二次确认；Flutter 侧点击即删。
6. 登录只在 Rust/CLI 验证；Flutter 登录页/会话状态未接。
7. `m18c-core` 仍很薄，下载/阅读状态机主要在 infra。
8. 没有设置页、没有线路/代理配置 UI。
9. 图片缓存目录没有容量上限/清理策略。
10. 无文件日志（CLI 有 tracing，但无滚动文件）。

## 7. 下一步建议（按优先级）

1. **下载队列持久化 + 启动恢复**
   - `downloads.json`（原子写、去抖）
   - 启动时 `running → queued`，重新入队
2. **本地库存 + 本地阅读**
   - 扫描 `comic.json`，列出已下载章节
   - 阅读器优先读已下载目录
3. **Flutter 登录页 + 收藏夹**
4. **导出 CBZ/PDF**
5. **设置页（线路/代理/目录/格式）**
6. **自动重试、速度统计、Ctrl-C 优雅退出**

## 8. 本地敏感信息

- 文件：`dev_doc/local-secrets.md`
- 已被 `.gitignore` 排除，**不要提交**
- 账号仅用于登录路径验证；避免高频登录/登出

## 9. 最近提交

```text
82c3488 feat: add download queue engine and Flutter downloads page
536508e fix: guard reader chrome before chapter loads; add CLI download slice
095509d feat: prefetch and cancel reader page loads, polish scrubber
37e5898 perf: replace reader slider with custom finger-tracking scrubber
9aefcce feat: cache reader pages and persist reading progress
6bc8bdb feat: add chapter reader, page pipeline and login path
5de8448 feat: bridge comic detail and add Flutter detail page
a6fc6c7 feat: add search API, CLI search and Flutter search page
aa08eff feat: migrate UI to Flutter with flutter_rust_bridge core
```
