# 16 交接与下一步

> 更新时间：2026-12-07
> 用途：上下文压缩前的状态快照。新会话先读本文件。

## 1. 当前阶段

已完成：

- Flutter + Rust 混合架构（FRB 2.13）
- 搜索 / 漫画详情 / 章节阅读
- 阅读页磁盘缓存、阅读进度、续读
- 阅读器分页、预取、取消令牌、拖动预览、页码 Scrubber
- 阅读器纵向连续模式、横向/纵向切换、RTL
- 阅读器设置：背景、点击区域、双击缩放、屏幕常亮
- 阅读历史（库存页标签）与搜索历史（搜索页 chips）
- 多选与批量操作：下载任务、详情章节、库存章节/导出/删除
- Android 后台下载：前台服务、进度通知、WakeLock
- 首页信息流：`/promote` 推荐货架 + `/latest` 最新更新
- 相关推荐修复：`related_list` 解析、同作者回退、详情页内联流式网格与连续浏览
- 设置页拆分为 8 个子页面，新增显示/列数设置
- 漫画列表网格：首页/搜索/收藏/每周/相关/库存；列数按页面独立持久化
- GitHub Actions：tag `v*` 自动构建 Android/Linux 正式 Release；日常 push 只出构建产物
- 登录接口（后端 + CLI，单次真机验证）
- CLI：搜索、详情、章节列表、单页下载、漫画/章节下载（含断点）
- 下载引擎：队列、并发、暂停/继续/删除、事件流、元数据
- 下载队列持久化与启动恢复
- 本地库存扫描与本地优先阅读
- 设置页：主题、颜色、语言、网络、下载、缓存
- `settings.toml` 持久化，网络设置重建 HTTP 客户端
- CBZ / PDF 导出（Library 按钮 + CLI，含 ComicInfo.xml）
- 导出跳过策略、导出标记、桌面打开目录、Android 分享
- 下载速度/ETA、可配置退避、页面最小间隔
- 下载单页失败自动重试
- Android 真机验证（vivo V2465A / Android 15）：设置、动态色、语言、
  队列恢复、离线阅读、CBZ/PDF 导出、跳过询问、系统分享
- 登录页 + 会话 Cookie 持久化（`session.json`）
- 收藏夹页：文件夹筛选、收藏/更新排序、分页、取消收藏、下载全部
- 每周必看 Tab + 详情页相关推荐
- 导航改为 搜索/收藏/库存/下载/设置，Bridge 移出主导航
- Linux 桌面集成测试：设置页、中英切换、库存、离线阅读

未完成：

- 全局速度、Ctrl-C 优雅退出
- 导出细粒度进度
- 书签、阅读历史、搜索历史
- 本地库存搜索/排序、检查更新、索引缓存
- 设置导入/导出
- 阅读器章节末尾自动切换下一章

## 2. 目录速览

```text
m18c/
├── crates/
│   ├── m18c-domain/     纯类型（ID、搜索、漫画、章节、用户）
│   ├── m18c-core/       端口（Clock/EventSink），状态机待完善
│   ├── m18c-infra/      crypto、jm、page_cache、reading、storage、
│   │                    download、settings、library、export
│   ├── m18c-app/        共享应用服务
│   ├── m18c-bridge/     FRB API（cdylib）
│   ├── m18c-cli/        CLI
│   └── m18c-xtask/      分层检查
├── app/                 Flutter 应用
│   ├── lib/pages/       search、comic_detail、chapter_reader、
│   │                    downloads、library、settings
│   ├── lib/settings/    SettingsController、copyWith 扩展
│   ├── lib/l10n/        AppStrings（中/英）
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
flutter build linux --debug
flutter build apk --debug --target-platform android-arm64
DISPLAY=:2 flutter test integration_test/settings_library_test.dart -d linux
flutter test integration_test/bridge_test.dart -d linux
flutter test integration_test/network_test.dart -d linux
```

### CLI

```bash
# 正式发布（会出现在 GitHub 主页 Latest）
git tag v1.0.0
git push m18c v1.0.0

cargo run -p m18c-cli -- search "蓦然回首"
cargo run -p m18c-cli -- --json search 384524
cargo run -p m18c-cli -- comic 384524
cargo run -p m18c-cli -- pages 384524
cargo run -p m18c-cli -- page 384524 00001.webp --out /tmp/page1.jpg
cargo run -p m18c-cli -- download 384524 --out /tmp/dl --limit-chapters 1
cargo run -p m18c-cli -- download 384524 --chapter 384524 --out /tmp/dl
cargo run -p m18c-cli -- export 384524 --out /tmp/exports
cargo run -p m18c-cli -- export 384524 --format pdf --overwrite
cargo run -p m18c-cli -- export 384524 --skip-existing
cargo run -p m18c-cli -- --json export 384524
cargo run -p m18c-cli -- login duo2722   # 密码从 M18C_PASSWORD 读取
```

> 桌面代理当前需要环境变量：
> `HTTPS_PROXY=http://127.0.0.1:7897 HTTP_PROXY=http://127.0.0.1:7897`

## 4. 关键实现点

### 基础设施

- `JmClient` 自带 Tokio runtime；bridge 用 `Mutex<Option<Arc<JmClient>>>` 共享客户端。
- 网络设置保存后重建客户端，新请求生效；正在下载的任务继续使用旧客户端。
- 多线路回退：`DEFAULT_MIRRORS`，成功线路缓存。
- 图片：下载 → WebP 解码 → 纵向拼块 → JPEG → 磁盘缓存。
- 阅读：`PageScrubber` 拖动预览，120ms 节流预取目标页。
- 取消：`CancellationToken` + `tokio::select!`，预取消集合处理竞态。
- 进度：`reading.json`，按 chapter_id 记录。
- 存储根：Flutter `path_provider` 获取，`initStorage()` 注入 Rust。

### 登录会话

```text
<data_dir>/session.json
```

- 保存用户资料、成功登录的 mirror、原始 `Set-Cookie` 头和 Cookie 对
- 恢复时优先使用登录 mirror，并把原始 Cookie 加到该域名
- 只保存会话 Cookie，不保存密码
- 文件权限 `0600`；退出登录删除文件并重建客户端
- 已验证：Android 重新登录、退出/清后台重启、覆盖安装后仍保持登录并可刷新收藏

### 设置

```text
<data_dir>/settings.toml
```

- 原子写；缺失字段用默认值；非法值夹紧。
- 进程内缓存，`Settings::load()` 不会每页读文件。
- 损坏文件重命名为 `settings.broken` 后回退默认值。
- schema：
  - `[ui]` theme_mode / color_mode / seed_color / language
  - `[network]` proxy_mode / proxy_url / mirror_mode / mirrors / timeout_secs
  - `[download]` root / active_chapters / page_workers / auto_resume /
    retry_attempts / retry_base_ms / page_interval_ms
  - `[cache]` page_cache_max_mb
  - `[export]` skip_mode = ask|skip|overwrite
  - `[reader]` mode(auto|paged|vertical) / direction(ltr|rtl) / background(black|dark|white) /
    tap_zones / double_tap_zoom / keep_screen_on
- 主题：system/light/dark；颜色：预设或动态取色；语言：system/zh/en。
- Android 下载目录固定为应用存储；桌面可编辑自定义路径。
- `dynamic_color` 在 Android 12+ 提供动态色，其他平台回落到预设色。

### 下载队列持久化

```text
<data_dir>/downloads.json
```

- 入队、暂停、继续、删除、状态变化时立即保存。
- 页面进度最多每 750ms 保存一次。
- 启动时 `running → queued`；`auto_resume=false` 时恢复为 paused。
- 队列中同章节去重；完成/失败历史最多 200 条。
- 损坏 JSON 重命名为 `.broken` 后回退空队列。
- 已完成任务目录被外部删除时，重新入队会创建新任务。

### 本地库存与阅读

```text
<download_root>/<comic_id>/comic.json
<download_root>/<comic_id>/<chapter_id>/chapter.json
```

- `library::scan_library()` 读取元数据、合并章节 manifest、统计页数与占用空间。
- 损坏 manifest 跳过，不影响其它漫画。
- 阅读器本地优先：
  - `getChapterForReading(comicId, chapterId)`
  - `getLocalPagePath(comicId, chapterId, index, filename)`
- 未下载章节仍回退在线获取与页缓存。
- Library 页可展开漫画、查看章节完成度、直接离线阅读。

### 阅读历史

```text
<data_dir>/reading.json
<data_dir>/search_history.json
```

- `reading.json` 每条记录漫画名、封面、章节名、页码、总数、更新时间；最多 200 条。
- 库存页分“本地库存 / 阅读历史”，点击历史直接续读，可单条删除或清空。
- 搜索成功后记录关键词；最多 30 条，搜索页显示最近 8 条，可单条删除/清空。

### 阅读器

- 入口：`app/lib/reader/`；纵向使用 `scrollable_positioned_list`，按视口中心页保存进度。
- `auto` 模式按宽度选择：手机竖屏纵向，桌面横向。
- 横向支持 RTL（`PageView.reverse`）；双击原位放大，捏合缩放。
- 纵向双击打开全屏缩放层，避免和滚动手势冲突。
- 点击区域：左右 25% 翻页、中间切换工具栏；可关闭。
- 屏幕常亮使用 `wakelock_plus`，退出阅读器释放。
- 阅读器内 `tune` 快捷设置与设置页共用 `[reader]`。
- 保存阅读设置走 `saveReaderSettings`，不会重建 HTTP 客户端。

### Android 后台下载

- Rust 下载线程在应用进程内运行；Android 侧用 `DownloadForegroundService` 保持进程存活。
- `DownloadMonitor` 全局订阅 `downloadEvents()`，所有页面与通知共享同一队列快照。
- 有 running/queued 任务时启动前台服务；全部暂停/完成/失败后停止。
- 通知渠道 `m18c_downloads`，低重要性、仅提示一次、显示聚合百分比。
- 服务持有 `PARTIAL_WAKE_LOCK`（每次更新续 30 分钟），停止时释放。
- Manifest：`FOREGROUND_SERVICE`、`FOREGROUND_SERVICE_DATA_SYNC`、`POST_NOTIFICATIONS`、`WAKE_LOCK`；服务类型 `dataSync`。
- Android 13+ 首次启动服务时请求通知权限，拒绝不阻塞下载。
- 设置页 Android 下可关闭“后台下载”；关闭后不启动前台服务。
- 桌面/测试环境 `MethodChannel` 不存在时静默降级。
- 真机验证：开始下载后前台服务启动，通知显示“1 个章节下载中 · 2%”；任务完成/队列为空后服务与通知自动停止。
- 通知权限在用户从详情/收藏发起下载时请求；拒绝后下载仍继续，但通知不可见。

### 多选与批量操作

- 下载页：长按进入选择，批量暂停/继续/删除；队列只写一次。
- 详情页：长按章节进入选择，下载所选章节。
- 库存页：长按章节/漫画选择，批量导出 CBZ/PDF 或删除；删除默认保留导出文件，可勾选一并删除。
- 删除库存会先取消匹配的下载任务，再更新 `comic.json`；最后章节删除后移除漫画目录。
- 批量删除入口有确认框；单条下载删除仍是点击即删。

### 下载速度与限速

- `DownloadJob.bytes` 持久化；`speed_bps` / `eta_secs` 运行时计算。
- 页面请求经过全局 pacer，`page_interval_ms` 控制最小间隔。
- `retry_attempts` + `retry_base_ms` 控制指数退避，可配置。
- Downloads 页显示速度和剩余时间。

### 缓存

- `page_cache::stats()` / `clear()` / `enforce_limit(max_mb)`。
- 设置页显示文件数与大小，可一键清理。
- 缓存上限为 0 表示不限制；超过上限按修改时间删除最旧页面。

### CBZ 导出

- `export::export_chapter` / `export_comic`。
- 输出：`<download_root>/exports/<漫画名>/<chapter_id> - <章节名>.cbz|pdf`。
- CBZ 使用 Stored，先写 `.tmp` 再 rename，包含 `ComicInfo.xml`。
- PDF 使用自写 image-only writer：已有 JPEG 直接 DCTDecode 嵌入，非 JPEG 才转码；多章合并、章节 outline，不依赖字体。
- 文件名过滤 Windows/Unix 非法字符。
- 跳过策略：`ask` / `skip` / `overwrite`；CLI 可用 `--skip-existing` / `--overwrite`。
- 导出结果写回 `chapter.json.exports`。
- CLI：`m18c export <comic_id> [--chapter <id>] [--format cbz|pdf] [--out <dir>]`。
- Flutter Library：单章 CBZ/PDF、全部 CBZ/PDF；桌面打开目录，Android 分享。

## 5. 本轮完成

- 修复 `/album` 的 `is_favorite` 解析，详情页正确显示已收藏状态
- 修复 `related_list` 解析；相关推荐为空时按作者搜索回退
- 详情页“相关推荐”支持查看全部，并连续进入下一部漫画详情
- 新增首页：`/promote` 推荐货架 + `/latest` 最新更新，默认进入“推荐”
- 设置页拆分为外观/显示/网络/下载/阅读器/导出/缓存/关于子页面
- 新增 `[layout]` 列数偏好，按首页/搜索/收藏/每周/库存/相关独立持久化
- 漫画流支持单列/多列切换；竖屏最多 3 列，横屏最多 4 列，桌面最多 6 列
- 库存默认保持列表模式；列表章节进入详情页；网格模式长按菜单，单击进入详情页
- 库存详情优先显示本地章节，网络可用时合并收藏/简介/相关推荐
- 修复设置子页控件不刷新的问题（共享草稿监听）
- 修复 push 路由拿不到 SettingsScope 的问题（scope 移到 MaterialApp 外层）
- 相关推荐取消独立子页，改为详情页内联网格 + 滚动加载同作者更多结果
- 图片首次显示增加淡入动画（阅读器/封面/列表）
- 详情页标签点击打开底部搜索面板
- 详情页 JM ID 点击复制并提示
- 下载完成后标记库存脏，进入库存自动刷新
- 收藏变更标记收藏脏，进入收藏自动刷新
- 阅读历史升级：详情页浏览也记录，`reading.json` 迁移到 `comic_id:chapter_id` 键
- 下载页保持单列任务卡，不做多列
- CI 改为 `v*` tag 触发正式 Release；日常 push 只构建产物
- 发布 `v1.0.0`：Android APK + Linux tar.gz

## 6. 已知问题

1. 语言覆盖了主要页面；Bridge 调试页仍为英文。
2. 会话使用应用私有 `session.json` Cookie，尚未迁移系统钥匙串/Keystore。
3. 收藏夹文件夹目前只做筛选；创建/移动文件夹未实现。
4. “下载整个收藏夹”已实现但按用户要求未做流量测试。
5. 每周列表当前无分页，使用接口返回的一页。
6. Android 下载目录固定为应用目录，不能使用 SAF 选择外部目录。
7. 动态取色依赖 `dynamic_color`，Linux 上回落预设色。
8. 下载队列恢复后按章节重新获取元数据（首个网络请求），不是完全离线恢复。
9. 下载速度是每任务速度，没有全局速度汇总与速度曲线。
10. 导出没有细粒度进度条；PDF 直接嵌入 JPEG，137 页约 2-3 秒，UI 使用等待指示。
11. 单条下载删除仍是点击即删；批量删除有确认框。
12. 桌面可打开导出目录；Android 可分享文件，但尚未做 SAF 导出。
13. 页面下载仍经过页缓存，非流式落盘；大图内存占用待优化。
14. `m18c-core` 仍很薄，下载/阅读状态机主要在 infra。
15. 无文件日志（CLI 有 tracing，但无滚动文件）。
16. Linux 集成测试需 `RUST_BACKTRACE=0`：FRB 2.13 错误路径格式化 anyhow backtrace 会卡住测试进程。
17. 阅读历史中详情浏览与章节阅读是两条独立记录；详情记录只更新自己的时间。

## 7. 下一步建议（按优先级）

1. **首页与发现流增强**
   - 排行榜、连载更新、推荐分类更多页
2. **本地书签与历史**
   - 漫画/章节/页书签，不登录可用
   - 阅读历史、搜索历史
3. **库存增强**
   - `library.json` 索引缓存、删除、检查更新、批量操作
   - 封面离线缓存
4. **下载与导出收尾**
   - 全局速度、导出进度面板、Android SAF
5. **阅读器**
   - 纵向连续模式、RTL、双击缩放、点击区域、阅读器设置
   - 章节末尾自动切换下一章
6. **Android 平台**
   - 后台下载前台服务/通知、返回键与生命周期
7. **发布**
   - release 签名、CI、体积优化、诊断日志/崩溃上报

## 8. 本地敏感信息

- 文件：`dev_doc/local-secrets.md`
- 已被 `.gitignore` 排除，**不要提交**
- 账号仅用于登录路径验证；避免高频登录/登出

## 9. 最近提交

```text
97e0d04 feat(android): keep downloads alive with foreground service
47e2348 feat(library): add multi-select, batch export and delete
43281f9 feat(history): add reading and search history
82dd65d feat(reader): add vertical continuous mode and reader settings
6aeb330 perf: embed JPEG pages directly in PDF export
4abdfa1 docs: record export and speed handoff
a2ca468 feat: add PDF export, speed stats and retry/rate settings
6ee39c6 docs: record CBZ export handoff
dfdea34 feat: export CBZ from library and retry failed page downloads
255cf2b docs: record settings and library handoff
82c3488 feat: add download queue engine and Flutter downloads page
536508e fix: guard reader chrome before chapter loads; add CLI download slice
095509d feat: prefetch and cancel reader page loads, polish scrubber
37e5898 perf: replace reader slider with custom finger-tracking scrubber
9aefcce feat: cache reader pages and persist reading progress
6bc8bdb feat: add chapter reader, page pipeline and login path
5de8448 feat: bridge comic detail and add Flutter detail page
a6fc6c7 feat: add search API, CLI search and Flutter search page
```
