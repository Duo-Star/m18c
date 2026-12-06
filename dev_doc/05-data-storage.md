# 05 数据与存储

## 1. 存储总览

| 数据 | 位置 | 格式 | 是否必须持久化 |
|---|---|---|---|
| 配置 | `<config>/config.toml` | TOML | ✅ |
| 会话 | 钥匙串 / 内存 | 字符串 | 可选 |
| 下载队列 | `<data>/state/queue.json` | JSON | ✅ |
| 阅读进度 | `<data>/state/reading.json` | JSON | ✅ |
| 线路探测缓存 | `<cache>/mirrors.json` | JSON | 可重建 |
| 漫画库 | `<download_dir>/**/comic.json` | JSON | ✅ |
| 章节目录 | `<download_dir>/**/chapter.json` | JSON | ✅ |
| 导出记录 | 章节元数据 `exports` | - | ✅ |
| 图片缓存 | `<cache>/images/` | 二进制 | 可重建 |
| 阅读页缓存 | `<cache>/pages/` | 二进制 | 可重建 |
| 日志 | `<data>/日志/` | JSON lines | 可选 |
| 窗口状态 | `<config>/window.json` | JSON | 可选 |

## 2. 配置

### 2.1 文件示例

```toml
# config.toml
schema_version = 1

[download]
dir = "/home/user/漫画下载"
export_dir = "/home/user/漫画导出"
format = "jpeg"                  # jpeg | png | webp
dir_fmt = "{comic_title}/{chapter_title}"
download_cover = true

[concurrency]
chapters = 3
images = 20
chapter_interval_sec = 0
image_interval_sec = 0
favorites_interval_sec = 0
update_interval_sec = 0

[network]
mirror = "auto"                  # auto | domain1..domain5 | custom
custom_mirror = ""
proxy = "system"                 # direct | system | custom
proxy_url = "http://127.0.0.1:7897"
timeout_sec = 20
retries = 3
user_agent = "Mozilla/5.0 ..."

[export]
pdf_concurrency = 4
merge_pdf = true
skip_mode = "none"               # none | skip_existing | skip_exported

[ui]
theme = "system"                 # system | light | dark
language = "zh-CN"
density = "comfortable"          # compact | comfortable

[reader]
mode = "vertical"                # vertical | paged
direction = "ltr"                # ltr | rtl
prefetch_ahead = 3
retain_behind = 1
fit = "width"                    # width | height | original
keep_screen_on = false
page_cache_mb = 512
disk_cache_mb = 1024
```

### 2.2 设计规则

- 使用 `schema_version` 标记格式版本；本版本内升级按顺序迁移。
- 未知字段忽略，便于降级运行与后续加字段。
- 配置文件损坏时：备份为 `config.toml.bak-<timestamp>`，使用默认配置启动，并提示用户。
- 写入使用“临时文件 + fsync + rename”原子替换。
- 配置变更通过 `ConfigService` 校验后再落盘，UI 不直接写文件。
- **不读取、不迁移旧版 `config.json`**。首次启动生成全新配置。

## 3. 漫画库

### 3.1 目录结构

```text
<download_dir>/
└── {comic_title}/
    ├── comic.json
    ├── cover.jpg
    └── {chapter_title}/
        ├── chapter.json
        ├── 0001.jpg
        ├── 0002.jpg
        └── ...
```

目录模板支持多级，例如：

```text
{author}/[{author}] {comic_title}({comic_id})/{order} - {chapter_title}
```

- 最后一个层级必须能唯一定位章节；倒数第二层定位漫画。
- 模板解析结果必须经过文件名过滤。
- 临时目录命名：`.m18c-tmp-{chapter_id}`，完成后原子重命名。
- 元数据文件固定为 `comic.json` / `chapter.json`，不使用旧版文件名。

### 3.2 漫画元数据

文件：`comic.json`

```json
{
  "schema_version": 1,
  "id": 384524,
  "title": "蓦然回首",
  "author": ["藤本树"],
  "tags": ["短篇"],
  "description": "...",
  "chapter_infos": [
    {
      "chapter_id": 384525,
      "title": "第1话",
      "order": 1
    }
  ]
}
```

规则：
- 字段统一 `snake_case`。
- `chapter_infos` 只保存稳定信息；下载状态/导出状态放在章节元数据。
- 运行时字段（本地路径、是否下载）不写入文件。
- 写入前先写 `comic.json.tmp`，再 rename。
- 不读取旧版 `元数据.json`。

### 3.3 章节元数据

文件：`chapter.json`

```json
{
  "schema_version": 1,
  "chapter_id": 384525,
  "title": "第1话",
  "order": 1,
  "page_count": 42,
  "downloaded_at": "2026-12-06T16:00:00Z",
  "exports": {
    "cbz": false,
    "pdf": true
  },
  "content_hash": "sha256:..."
}
```

- `exports` 记录是否曾导出过。
- `content_hash` 可选，用于完整性校验。
- 不读取旧版 `章节元数据.json`。

### 3.4 库索引

内存索引：

```rust
pub struct LibraryIndex {
    pub by_id: HashMap<ComicId, ComicLocation>,
    pub by_mtime: Vec<(ComicId, SystemTime)>,
}

pub struct ComicLocation {
    pub comic_dir: PathBuf,
    pub metadata_path: PathBuf,
    pub chapter_dirs: HashMap<ChapterId, PathBuf>,
}
```

- 启动时惰性扫描；首次进入“本地库存”时全量扫描。
- 通过文件 mtime + size 判断是否变化，避免每次全量解析。
- 同一 `comic_id` 多个目录：保留最新 mtime，记录冲突并在 UI 提示。
- 不信任元数据里的路径字段，始终以实际文件位置为准。

## 4. 下载队列持久化

文件：`<data>/state/queue.json`

```json
{
  "schema_version": 1,
  "updated_at": "2026-12-06T16:00:00Z",
  "tasks": [
    {
      "chapter_id": 384525,
      "comic_id": 384524,
      "comic_title": "蓦然回首",
      "chapter_title": "第1话",
      "state": "paused",
      "downloaded_images": 12,
      "total_images": 42,
      "created_at": "2026-12-06T15:00:00Z",
      "updated_at": "2026-12-06T15:30:00Z"
    }
  ]
}
```

恢复规则：
- `downloading` → `pending`。
- `pending` / `paused` 保留。
- `completed` / `cancelled` 不进入活动队列（可保留历史，单独文件）。
- 已存在图片通过临时目录扫描恢复，不依赖计数。

写入频率：
- 任务状态变化时立即写（去抖 500ms）。
- 进度计数每 2s 写一次。
- 退出/暂停时强制写。

## 5. 导出与阅读状态

### 5.1 导出状态
- 章节级：`exports.cbz` / `exports.pdf` 写入 `chapter.json`。
- 导出文件已存在判断：以文件系统为准，元数据只作提示。
- 导出任务不持久化（可重跑），但 UI 可显示本次会话进度。

### 5.2 阅读进度

文件：`<data>/state/reading.json`

```json
{
  "schema_version": 1,
  "updated_at": "2026-12-06T16:00:00Z",
  "entries": {
    "384525": {
      "comic_id": 384524,
      "comic_title": "蓦然回首",
      "chapter_id": 384525,
      "chapter_title": "第1话",
      "page": 12,
      "scroll_ratio": 0.34,
      "mode": "vertical",
      "updated_at": "2026-12-06T16:00:00Z"
    }
  }
}
```

规则：
- key 为 `chapter_id`，避免同一章节多作品冲突。
- 写入去抖 1s；切章、退出、暂停时强制写。
- 只保留最近 200 条（按 updated_at LRU）。
- 打开章节时若存在进度，提示“继续第 N 页 / 从头开始”。
- 已读/未读标记（P2）可复用该文件，新增 `finished: true`。

### 5.3 阅读历史

- 由 `reading.json` 派生，不单独存文件。
- UI 展示最近阅读：封面（从缓存/元数据取）、标题、章节、页码、时间。
- 删除历史只删条目，不影响下载文件。

## 6. 图片缓存

### 6.1 封面/缩略图缓存
用途：封面与列表缩略图。

- 位置：`<cache>/images/`
- 命名：`{kind}-{id}-{variant}.{ext}`，例如 `cover-384524-3x4.jpg`
- 元数据：`index.json` 记录 URL → 文件、大小、mtime、ETag
- 上限：默认 512MB，LRU 淘汰
- 原子写入
- 网络失败时使用占位图，不阻塞列表

### 6.2 阅读页缓存
用途：在线章节重新打开或前后翻页时避免重复请求。

- 位置：`<cache>/pages/{chapter_id}/`
- 内容：解密/拼块后的显示图（或原始 webp + 元数据）
- 默认上限：1GB，LRU 按章节淘汰
- 本地已下载章节不进入该缓存，直接读取章节目录
- 阅读器退出时可选清理当前章节缓存（默认保留最近 5 章）
- 缓存索引：`<cache>/pages/index.json`，记录 chapter_id、大小、最后访问时间

### 6.3 内存缓存

| 层级 | 内容 | 上限 | 淘汰 |
|---|---|---|---|
| 纹理缓存 | 已解码 GPU 纹理 | 约 512MB 或 40 页 | LRU |
| 原始页缓存 | 解密/拼块后的字节 | 约 256MB | LRU |

- 移动端默认更保守（纹理 256MB、预取 2 页），可配置。
- 快速跳页时立即释放窗口外纹理。

## 7. 日志

- 目录：`<data>/日志/`
- 文件名：`m18c.YYYY-MM-DD.log`
- 格式：JSON lines，字段：timestamp、level、target、fields、spans、file、line
- GUI 实时日志：环形缓冲（默认 5000 条），不落盘
- 文件日志默认开启，可关闭
- 单文件按天滚动；总大小超过 100MB 时提示清理
- 日志中脱敏：password、cookie、token、authorization

## 8. 原子写入

所有关键文件统一走：

```rust
fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}
```

注意：
- Windows 上 rename 覆盖已存在文件需要先删除或使用 `ReplaceFile`；封装在 `FileStore`。
- 目录 rename 在同一文件系统内原子；临时目录必须与目标目录同父。
- 磁盘满、权限错误必须转为 `StorageError` 并提示。

## 9. 版本与备份

- 启动时检查 `schema_version`，执行本版本内的顺序迁移。
- 迁移前备份配置、队列、阅读进度。
- 库元数据升级只追加字段，不破坏已有文件。
- **不处理旧版（jmcomic-downloader）数据格式**；用户如需迁移，自行转换或不迁移。
- 提供 `m18c config export/import`（P2）。

## 10. 隐私与安全

- 默认不保存密码；开启“记住我”时优先写系统钥匙串。
- Android 端使用 Keystore（或 `keyring` 的 Android 适配）。
- 日志脱敏。
- 配置导出时排除凭据字段。
- 删除漫画时默认只删应用管理的目录，避免误删用户文件。
