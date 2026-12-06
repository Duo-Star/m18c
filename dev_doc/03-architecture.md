# 03 架构设计

## 1. 设计目标

- **单向依赖**：UI → app → core → domain；infra 实现 core 定义的端口。
- **核心可测试**：不启动 GUI、不访问真实网络也能跑完整用例。
- **平台差异隔离**：文件系统、网络、时钟、通知、钥匙串、路径全部是可替换适配器。
- **状态集中**：下载队列、库、会话、配置各有一个明确 owner，UI 只读快照 + 发命令。
- **事件轻量**：跨线程只传 ID 与小快照，不传整份模型。

## 2. 分层与 crate 划分

```text
+--------------------------------------------------------------+
|  frontends:  Flutter app (Dart)      m18c-cli (clap)         |
|              via m18c-bridge (FRB)                            |
+---------------------------^----------------------------------+
                            |  调用 bridge / app 服务 / 订阅事件
+---------------------------+----------------------------------+
|  m18c-app   用例编排、AppState、命令、事件总线、任务调度       |
+---------------------------^----------------------------------+
                            |  依赖 core 端口
+---------------------------+----------------------------------+
|  m18c-core  端口 trait、下载状态机、阅读会话、库/导出服务、模板 |
+---------------------------^----------------------------------+
                            |  只依赖 domain
+---------------------------+----------------------------------+
|  m18c-domain  模型、ID、错误码、配置 schema、元数据 schema     |
+--------------------------------------------------------------+

实现端口（依赖 core/domain）：
  m18c-infra   reqwest 网络、tokio 运行时、文件系统、图片编解码、
               系统钥匙串、通知、目录、Android 适配（feature gate）
```

### 2.1 crate 清单

| crate | 职责 | 允许依赖 |
|---|---|---|
| `m18c-domain` | 纯数据类型、错误码、配置结构、目录模板、元数据 schema | serde, thiserror, time |
| `m18c-core` | 端口 trait、下载状态机、阅读会话、库扫描逻辑、导出编排、用例接口 | domain |
| `m18c-infra` | 所有 IO 实现、平台适配、图片处理、PDF/CBZ | domain, core, reqwest, tokio, image, zip, lopdf |
| `m18c-app` | 应用服务、AppState、命令总线、事件总线、任务调度 | domain, core |
| `m18c-bridge` | flutter_rust_bridge API（cdylib）、DTO、事件流 | app, domain, flutter_rust_bridge |
| `app/` (Flutter) | 页面、路由、主题、交互、平台集成 | Dart / Flutter SDK |
| `m18c-cli` | clap 命令、输出格式化、进度 | app, infra |
| `m18c-xtask` | 构建、打包、图标生成、发布辅助 | 任意（仅开发） |

> Phase 0 可先合并 `core` 与 `app`，但目录与依赖边界从第一天就按上表约束，避免后期拆不动。

### 2.2 依赖规则（CI 强制）

1. `domain` 不得依赖 crate 内任何其他 crate。
2. `core` 只能依赖 `domain`，不得依赖 `infra` / `app` / `bridge` / `cli`。
3. `core` 中禁止出现：`reqwest`、`tokio`、`std::fs`、`flutter`、`egui`、`tauri`。
4. `app` 不得依赖 `bridge` / `cli`。
5. `bridge` 与 `cli` 不得互相依赖。
6. Flutter 只能通过 `m18c-bridge` 调用 Rust，不得直接依赖内部 crate。

实现方式：`cargo-deny` / 自定义 `xtask check-layers` 扫描 `Cargo.toml` 依赖；CI 中执行。

## 3. 端口（Ports）

端口定义在 `m18c-core::ports`，全部为窄接口，便于 mock。

```rust
pub trait HttpClient: Send + Sync {
    async fn execute(&self, req: HttpRequest) -> Result<HttpResponse, HttpError>;
}

pub trait Clock: Send + Sync {
    fn now_unix(&self) -> u64;
}

pub trait FileStore: Send + Sync {
    fn read(&self, path: &RelPath) -> Result<Vec<u8>, StorageError>;
    fn write_atomic(&self, path: &RelPath, data: &[u8]) -> Result<(), StorageError>;
    fn list_dir(&self, path: &RelPath) -> Result<Vec<DirEntry>, StorageError>;
    fn remove_dir_all(&self, path: &RelPath) -> Result<(), StorageError>;
    fn exists(&self, path: &RelPath) -> bool;
    fn rename(&self, from: &RelPath, to: &RelPath) -> Result<(), StorageError>;
    fn free_space(&self, path: &RelPath) -> Result<u64, StorageError>;
}

pub trait ImageCodec: Send + Sync {
    fn decode(&self, bytes: &[u8]) -> Result<DecodedImage, ImageError>;
    fn encode(&self, img: &DecodedImage, format: ImageFormat) -> Result<Vec<u8>, ImageError>;
    fn stitch(&self, img: &mut DecodedImage, block_num: u32);
}

pub trait KeyValueStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, StorageError>;
    fn set(&self, key: &str, value: &str) -> Result<(), StorageError>;
    fn remove(&self, key: &str) -> Result<(), StorageError>;
}

pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, key: &str, value: &str) -> Result<(), SecretError>;
    fn delete(&self, key: &str) -> Result<(), SecretError>;
}

pub trait EventSink: Send + Sync {
    fn emit(&self, event: AppEvent);
}

pub trait PathService: Send + Sync {
    fn config_dir(&self) -> PathBuf;
    fn data_dir(&self) -> PathBuf;
    fn cache_dir(&self) -> PathBuf;
    fn default_download_dir(&self) -> PathBuf;
    fn default_export_dir(&self) -> PathBuf;
}

pub trait Opener: Send + Sync {
    fn open_path(&self, path: &Path) -> Result<(), PlatformError>;
    fn reveal_path(&self, path: &Path) -> Result<(), PlatformError>;
}

pub trait Notifier: Send + Sync {
    fn notify(&self, title: &str, body: &str);
}

pub trait Runtime: Send + Sync {
    fn spawn(&self, fut: BoxFuture<'static, ()>);
}
```

### 3.1 为什么不直接把 reqwest 放进 core
- 需要离线测试、录制回放、mock 失败与超时。
- Android 可能要用系统证书/代理差异。
- 阅读器需要按页请求、取消、预取，直接暴露 reqwest 会让缓存与并发策略散落各处。

### 3.2 端口粒度原则
- 只抽象**会变化的地方**：IO、平台、时间、随机数、密钥。
- 不为抽象而抽象：纯计算（模板解析、块数计算、签名）直接是函数。

## 4. 应用层（m18c-app）

### 4.1 AppState

```rust
pub struct AppState {
    pub config: Arc<RwLock<Config>>,
    pub session: Arc<RwLock<Session>>,
    pub mirrors: Arc<MirrorManager>,
    pub queue: Arc<DownloadQueue>,
    pub library: Arc<RwLock<LibrarySnapshot>>,
    pub exports: Arc<ExportManager>,
    pub reader: Arc<RwLock<Option<ReaderSession>>>,
    pub page_cache: Arc<PageCache>,
    pub reading: Arc<RwLock<ReadingHistory>>,
    pub logs: Arc<LogBuffer>,
    pub events: broadcast::Sender<AppEvent>,
}
```

- 所有可变状态用 `parking_lot::RwLock` 或 actor 模型保护。
- UI 每帧读取**不可变快照**，避免长时间持锁。
- 写操作统一走 `AppCommand`，由 app 层串行化关键状态。

### 4.2 命令与事件

```rust
pub enum AppCommand {
    Search { keyword: String, page: u32, sort: SearchSort },
    LoadComic { id: i64 },
    CreateDownload { comic: Arc<Comic>, chapters: Vec<i64> },
    PauseTask { chapter_id: i64 },
    ResumeTask { chapter_id: i64 },
    CancelTask { chapter_id: i64 },
    RetryTask { chapter_id: i64 },
    Export { comic: Arc<Comic>, chapters: Option<Vec<i64>>, format: ExportFormat },
    UpdateLibrary,
    OpenReader { comic: Arc<Comic>, chapter_id: i64, start: ReaderStart },
    ReaderPageChanged { page: u32, scroll_ratio: f32 },
    ReaderSeek { page: u32 },
    ReaderSetMode { mode: ReaderMode, direction: ReadingDirection },
    CloseReader,
    DownloadCurrentChapter { chapter_id: i64 },
    SaveConfig(Config),
}

pub enum AppEvent {
    SearchFinished(SearchSnapshot),
    ComicLoaded(Arc<Comic>),
    TaskCreated(TaskSnapshot),
    TaskUpdated(TaskSnapshot),
    TaskRemoved { chapter_id: i64 },
    SpeedChanged { bytes_per_sec: u64 },
    ReaderOpened(ReaderSnapshot),
    ReaderPageReady { page: u32 },
    ReaderPageFailed { page: u32, error: AppErrorInfo },
    ReadingProgressUpdated { chapter_id: i64, page: u32 },
    ExportProgress(ExportSnapshot),
    LibraryUpdated(LibrarySnapshot),
    Error(AppErrorInfo),
    Log(LogRecord),
}
```

规则：
- 事件只带 `Arc` 或轻量快照；禁止在事件中克隆整份 `Comic` + 全部章节。
- GUI 用 `mpsc` / `broadcast` 接收，合并到本地 UI 状态。
- CLI 可直接 `await` 命令返回结果，或订阅事件渲染进度。

阅读相关类型：

```rust
pub struct ReaderSnapshot {
    pub comic_id: i64,
    pub chapter_id: i64,
    pub pages: usize,
    pub current: u32,
    pub mode: ReaderMode,
    pub direction: ReadingDirection,
    pub source: PageSourceKind,
}

pub enum ReaderMode { Vertical, Paged }
pub enum ReadingDirection { Ltr, Rtl }
pub enum PageSourceKind { Online, Local, Mixed }

pub enum ReaderStart { FromStart, Resume, AtPage(u32) }
```

### 4.3 任务调度

- 全局 `DownloadQueue` 维护 `HashMap<ChapterId, TaskState>`。
- 调度器只负责“什么时候启动下一个任务”，实际下载由 `core::download` 状态机驱动。
- 两层信号量：章节并发、图片并发。
- 任务状态持久化到 `state/queue.json`（原子写），每 2s 或状态变化时落盘。
- 启动时读取队列：`Downloading` 降级为 `Pending`；`Pending` 保留；`Paused` 保留。

### 4.4 线程模型

| 平台 | 运行时 | 说明 |
|---|---|---|
| 桌面 | tokio multi-thread | 网络、下载、阅读预取、导出各自 task |
| Android | tokio multi-thread | 生命周期暂停时保存状态；限制后台并发 |
| 图片编解码 | rayon | 不阻塞 UI 线程 |
| 阅读预取 | tokio task + 取消令牌 | 按页请求，快速跳页取消过期任务 |

GUI 主线程只做绘制与轻量状态合并；重活全部 `spawn`。

## 5. 核心服务

### 5.1 SearchService
输入关键词/页码/排序 → 调 `JmApi` → 解密 → 规范化 → 返回 `SearchPage`。
若返回重定向（JM 号），直接返回 `Comic`。

### 5.2 ComicService
`get_comic` + 本地库合并：标记 `is_downloaded`、章节目录、导出标记。
本地合并通过 `LibraryIndex` 端口，避免每次全盘扫描。

### 5.3 DownloadEngine
状态机：

```text
Pending -> Downloading -> Completed
   |           |  |
   |           |  +-> Failed -> (retry) -> Pending
   |           +----> Paused -> (resume) -> Pending
   +----------------> Cancelled
```

一章的流程：
1. 确保漫画元数据存在。
2. 可选下载封面。
3. 拉取 `scramble_id` 与图片列表。
4. 创建临时目录 `.m18c-tmp-<chapter_id>`。
5. 并发下载图片：已存在则跳过；流式写临时文件。
6. 逐图解码、拼块、转码；失败重试。
7. 校验数量。
8. 原子重命名临时目录为正式目录。
9. 写章节元数据。
10. 标记完成。

### 5.4 LibraryService
- 扫描下载目录中的元数据文件。
- 维护内存索引 `comic_id -> ComicLocation`。
- 增量更新：文件 mtime + 大小。
- 提供查询、去重、统计、更新库存。

### 5.5 ExportService
- CBZ：zip + `ComicInfo.xml`。
- PDF：逐章生成 + 可选合并。
- 导出锁按 `comic_id` 粒度。
- 导出结果持久化到章节元数据。

### 5.6 ReaderService
- 输入：`comic` + `chapter_id` + 起始页（续读或从头）。
- 选择页面来源：
  - 已下载：`LocalSource`，直接读取章节目录。
  - 未下载：`OnlineSource`，按页请求 CDN。
- 维护 `ReaderSession`：当前页、滚动比例、模式、方向、缩放。
- 预取窗口：默认前 3 页、后 1 页；快速跳页时取消窗口外请求。
- 进度写回 `ReadingHistory`（去抖 1s）。
- 单页失败只影响该页，不中断整章。

### 5.7 ImagePipeline
阅读与下载共用的图片管线，避免两套拼块/解码逻辑：

```text
PageRef(filename)
  -> fetch bytes (HTTP / local file)
  -> decode (image)
  -> stitch (block_num)
  -> Reader: 返回可上传纹理的 RGBA
  -> Download: 按配置转码 jpg/png/webp 后落盘
```

- 块数计算与拼块实现唯一。
- 解码在 rayon 线程池执行。
- 支持 `CancellationToken`，阅读跳页时取消。
- 缓存分三层：纹理缓存 / 原始页缓存 / 可选磁盘缓存。

### 5.8 PageCache
- 纹理缓存：LRU，约 512MB 或 40 页。
- 原始页缓存：LRU，约 256MB。
- 磁盘缓存：`<cache>/pages/{chapter_id}/`，可选，按章节清理。
- 本地章节不复制到缓存，直接读文件。

## 6. 错误模型

```rust
pub struct AppError {
    pub code: ErrorCode,        // 稳定、可匹配
    pub message: String,        // 面向用户
    pub detail: Option<String>, // 技术详情
    pub retryable: bool,
    pub context: BTreeMap<String, String>,
}
```

分类：
- `Network`（超时、连接、DNS、TLS）
- `Protocol`（非 JSON、停放页、签名失败、解密失败）
- `Auth`（未登录、Cookie 过期、密码错误）
- `NotFound`（漫画/章节不存在）
- `RateLimited`（频率限制）
- `Storage`（权限、磁盘满、路径非法）
- `Export`（格式错误、图片损坏）
- `Config`（非法配置）
- `Internal`

UI 只展示 `message`，详情折叠；CLI `--json` 输出完整结构。

## 7. 配置与依赖注入

```rust
pub struct Deps {
    pub http: Arc<dyn HttpClient>,
    pub clock: Arc<dyn Clock>,
    pub fs: Arc<dyn FileStore>,
    pub image: Arc<dyn ImageCodec>,
    pub kv: Arc<dyn KeyValueStore>,
    pub secrets: Arc<dyn SecretStore>,
    pub paths: Arc<dyn PathService>,
    pub opener: Arc<dyn Opener>,
    pub notifier: Arc<dyn Notifier>,
    pub runtime: Arc<dyn Runtime>,
    pub events: Arc<dyn EventSink>,
}
```

- `Deps` 由前端在启动时组装。
- 测试用 `MockHttp` / `MemoryFs` / `FakeClock`。
- 不在业务代码里调用 `std::env`、`dirs::`、`std::fs`。

## 8. 前端职责

### 8.1 Flutter GUI
- 持有自己的页面状态（Riverpod/Bloc 待定）与图片缓存。
- 启动时 `RustLib.init()`；所有 Rust 调用经过 `m18c-bridge` 生成的 Dart API。
- 操作发命令；通过 FRB `Stream` 接收进度/事件。
- 大对象（页面图片、导出文件）通过缓存路径传递，不传 RGBA 大数组。
- 页面不直接访问网络/文件系统；平台能力用 Flutter 插件（SAF、通知等）。

### 8.2 CLI
- 解析参数 → 组装 `Deps` → 调用 app 服务 → 格式化输出。
- 进度用 `indicatif`（原生）。
- `--json` 输出稳定 schema，不输出日志噪音。

## 9. 目录结构（目标）

```text
m18c/
├── Cargo.toml                 # workspace
├── rust-toolchain.toml
├── crates/
│   ├── m18c-domain/
│   ├── m18c-core/
│   │   ├── src/ports/
│   │   └── src/reader/
│   ├── m18c-infra/
│   │   ├── src/http/
│   │   ├── src/storage/
│   │   ├── src/platform/
│   │   ├── src/image/
│   │   └── src/export/
│   ├── m18c-app/
│   ├── m18c-bridge/          # FRB API
│   ├── m18c-cli/
│   └── m18c-xtask/
├── app/                       # Flutter 应用
│   ├── lib/
│   ├── android/
│   └── linux/
├── assets/
├── dev_doc/
└── .github/workflows/
```

## 10. 关键流程示例

### 10.1 搜索
```text
GUI/CLI
  -> AppCommand::Search
  -> SearchService::search(deps, query)
  -> JmApi::search (HttpClient)
  -> 解密 + 反序列化
  -> 合并本地库状态
  -> AppEvent::SearchFinished
  -> GUI 更新列表 / CLI 打印
```

### 10.2 下载
```text
GUI/CLI -> CreateDownload
  -> DownloadQueue::enqueue
  -> Scheduler 获取章节 permit
  -> DownloadEngine::run(task)
  -> 图片任务并发 (img permit)
  -> 每张图完成 -> AppEvent::TaskUpdated
  -> 章节完成 -> 写元数据 -> TaskCompleted
  -> Queue 持久化
```

### 10.3 导出
```text
GUI/CLI -> Export
  -> ExportService 获取 comic 锁
  -> 读取章节目录
  -> 并发生成 CBZ/PDF（rayon）
  -> 写 Atomically
  -> 更新章节元数据
  -> AppEvent::ExportProgress
```

### 10.4 阅读
```text
GUI -> OpenReader(comic, chapter)
  -> ReaderService 判断本地/在线
  -> 拉取页列表（在线时含 scramble_id）
  -> 创建 ReaderSession
  -> 请求当前页 + 预取窗口
  -> ImagePipeline: fetch -> decode -> stitch
  -> AppEvent::ReaderPageReady
  -> GUI 上传纹理并显示
  -> 页码变化 -> ReadingHistory 去抖写入
```

## 11. 代码规范

- 公开类型实现 `Debug`、`Clone`（必要时）、`Send + Sync`。
- 时间统一用 `unix 秒` 或 `time::OffsetDateTime`，不混用。
- 路径统一用 `PathBuf`，跨平台路径拼接用 `Path::join`。
- 所有 IO 操作带 `tracing` span，包含 comic_id / chapter_id。
- 不在库代码里 `println!`；日志走 `tracing`。
- `unsafe` 默认禁止；确需使用时必须写 SAFETY 注释并在 PR 中说明。
