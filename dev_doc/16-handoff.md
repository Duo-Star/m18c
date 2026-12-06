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
- CLI：搜索、详情、章节列表、单页下载、整章下载（基础版）
- Android 真机验证（vivo V2465A / Android 15）

未完成：

- Flutter 登录页、收藏夹、每周必看
- 下载队列 / 断点续传 / 元数据 / 本地库存
- CBZ / PDF 导出
- 设置页（线路、代理、目录）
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
│   ├── lib/pages/       search、comic_detail、chapter_reader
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
cargo run -p m18c-cli -- download 384524 --out /tmp/dl --limit 2
cargo run -p m18c-cli -- login duo2722   # 密码从 M18C_PASSWORD 读取
```

> 桌面代理当前需要环境变量：
> `HTTPS_PROXY=http://127.0.0.1:7897 HTTP_PROXY=http://127.0.0.1:7897`

## 4. 关键实现点

- `JmClient` 自带 Tokio runtime，FRB 同步调用在 worker 线程执行。
- 多线路回退：`DEFAULT_MIRRORS`，成功线路缓存。
- 图片：下载 → WebP 解码 → 纵向拼块 → JPEG → 磁盘缓存。
- 阅读：`PageScrubber` 拖动预览，120ms 节流预取目标页。
- 取消：`getPagePathCancellable(requestId, ...)` + `cancelPageLoad`；
  Rust 用 `CancellationToken` + `tokio::select!` 真正中止请求。
- 进度：`reading.json`（data 目录），按 chapter_id 记录。
- 存储根：Flutter `path_provider` 获取，`initStorage()` 注入 Rust。
- 阅读解码宽度：`ResizeImage(width = 屏幕物理宽度 × 1.5)`。

## 5. 本轮修复

- 打开阅读器时的红屏 `Null Check operator used on a null value`：
  根因是底部栏杆在 `_chapter == null` 时仍求值 `_chapter!.images.length`。
  已用 `if (_chapter != null)` 包裹整个底部 `Positioned`。
- Scrubber 视觉：去掉拇指中心白圆；拖动时增加按压光圈。
- P1：拖动预取 + `precacheImage`。
- P2：Rust 取消令牌 + 预取消竞态处理。
- 下载基础版：`download_chapter` + CLI `download`，复用页缓存，支持 `--limit`。

## 6. 已知问题

1. 远距离快速甩页时，目标页若未被预取到，松手后仍可能短暂黑屏等待。
2. 下载还没有队列、断点续传元数据、并发控制、comic 级下载。
3. 下载输出为拼块后的 JPEG，不是原始 WebP；后续需要与“下载格式”配置统一。
4. 登录只在 Rust/CLI 验证；Flutter 登录页/会话状态未接。
5. `m18c-core` 仍很薄，下载/阅读状态机主要在 Flutter/infra。
6. 没有设置页、没有线路/代理配置 UI。
7. 图片缓存目录没有容量上限/清理策略。
8. 无文件日志（CLI 有 tracing，但无滚动文件）。

## 7. 下一步建议（按优先级）

1. **下载引擎 v1**
   - `DownloadManager`：队列、并发、暂停/继续/删除
   - 章节/图片任务状态、事件流（FRB Stream）
   - 断点续传（目标文件已存在跳过）
   - 下载目录 + 元数据（`comic.json` / `chapter.json`）
2. **Flutter 下载页**
   - 进度列表、暂停/继续、打开目录
3. **本地库存**
   - 扫描元数据、列出已下载章节、阅读本地
4. **Flutter 登录页 + 收藏夹**
5. **导出 CBZ/PDF**
6. **设置页（线路/代理/目录/格式）**

## 8. 本地敏感信息

- 文件：`dev_doc/local-secrets.md`
- 已被 `.gitignore` 排除，**不要提交**
- 账号仅用于登录路径验证；避免高频登录/登出

## 9. 最近提交

```text
095509d feat: prefetch and cancel reader page loads, polish scrubber
37e5898 perf: replace reader slider with custom finger-tracking scrubber
9aefcce feat: cache reader pages and persist reading progress
6bc8bdb feat: add chapter reader, page pipeline and login path
5de8448 feat: bridge comic detail and add Flutter detail page
a6fc6c7 feat: add search API, CLI search and Flutter search page
aa08eff feat: migrate UI to Flutter with flutter_rust_bridge core
```
