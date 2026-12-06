# 12 即时漫画浏览（Reader）

> 目标：打开章节即可阅读，不等待整章下载；在线阅读与本地阅读共用同一套图片管线。
> 这是 v0.5 起的一等功能，不是“下载后的附属预览”。

## 1. 产品定义

“即时浏览”指：

1. 在漫画详情页点击某章，**立即进入阅读器**；
2. 阅读器按页/按滚动位置**按需加载**图片；
3. 已加载页面可缓存，前后页预取；
4. 已下载章节可直接从本地读取，不访问网络；
5. 阅读进度自动保存，下次打开可续读；
6. 阅读过程不产生“必须下载完整章节”的前置条件。

## 2. 范围

### P0（v0.5）
- 在线打开任意章节
- 纵向连续滚动模式
- 单页显示、适应宽度
- 页面按需加载 + 前后预取
- 阅读进度保存/恢复
- 本地已下载章节阅读
- 键盘/鼠标：滚轮、方向键、PageUp/PageDown、Home/End、Esc 退出
- 移动端：点击区域翻页/滚动、返回

### P1（v0.6）
- 横向分页模式
- 阅读方向：左→右 / 右→左（日漫）
- 双页模式（桌面宽屏）
- 缩放/平移、双击缩放、捏合缩放
- 阅读历史页
- 章节末尾“下一章”
- 阅读器设置（背景、翻页动画、预取数量）

### P2
- 书签
- 已读/未读标记
- 亮度调节
- 屏幕常亮
- 音量键翻页（Android）

## 3. 架构

```text
GUI ReaderPage
  └─ ReaderSession (m18c-core::reader)
       ├─ PageList            章节图片顺序
       ├─ ViewState           模式/当前页/滚动位置/缩放
       ├─ PrefetchPolicy      预取窗口
       ├─ ProgressStore       阅读进度
       └─ PageSource
            ├─ OnlineSource  -> ImagePipeline -> HTTP -> 解密/拼块
            └─ LocalSource   -> 已下载文件
```

### 3.1 ReaderSession

与 UI 框架无关，可在测试中直接驱动：

```rust
pub struct ReaderSession {
    pub chapter: ChapterRef,
    pub pages: Vec<PageRef>,
    pub mode: ReaderMode,          // Vertical | Paged
    pub direction: ReadingDirection, // Ltr | Rtl
    pub current: PageIndex,
    pub scroll_offset: f32,
    pub zoom: ZoomState,
    pub source: PageSourceKind,    // Online | Local
}
```

职责：
- 计算当前可见页
- 决定预取/淘汰
- 维护进度
- 处理章节切换
- 不负责绘制、不持有 Flutter 图片缓存

### 3.2 图片管线（与下载共用）

```text
PageRef(filename)
  -> fetch bytes (HTTP / local file)
  -> decode (image)
  -> stitch (scramble block_num)
  -> output:
       Reader: RGBA/纹理 or 编码后的显示图
       Download: 转码为 jpg/png/webp 后落盘
```

要求：
- 下载与阅读使用**同一套** `calculate_block_num` / `stitch` 实现，避免两套逻辑漂移。
- 阅读路径不强制转码；尽量保留原始像素，减少 CPU。
- 解码/拼块在线程池执行（原生 rayon / tokio blocking），不阻塞 UI。
- 失败重试策略与下载一致；阅读失败只影响单页，不整章失败。

### 3.3 页面缓存

| 层级 | 内容 | 上限 | 淘汰 |
|---|---|---|---|
| 纹理缓存 | 已解码 GPU 纹理 | 约 512MB 或 40 页 | LRU |
| 原始页缓存 | 解密/拼块后的图片字节 | 约 256MB | LRU |
| 磁盘缓存（可选） | 原始 webp/显示图 | 1–2GB | LRU / 按章节清理 |

说明：
- 在线阅读默认只缓存最近阅读的章节；长期缓存可作为设置项。
- 本地已下载章节直接读文件，不复制到缓存。
- 预取只下载**原始字节**，解码按需进行，避免一次性占用大量纹理。

### 3.4 预取策略

```text
prefetch_ahead = 3（默认，可配 1-8）
retain_behind = 1
on_page_change:
  cancel requests outside [current - retain_behind, current + prefetch_ahead]
  request missing pages in window, 并发 2
```

- 快速跳页时取消过期请求（`CancellationToken` 或 generation id）。
- 预取失败不弹错，静默重试一次。
- 网络慢时降低预取并发，优先当前页。

## 4. 阅读模式

### 4.1 纵向连续滚动（默认）
- 适合条漫/长图。
- 图片宽度适配屏幕；高度按比例。
- 滚动到视口附近才加载。
- 顶部/底部显示章节信息与“下一章”。

### 4.2 横向分页
- 一次一页（或双页）。
- 方向可配置（LTR / RTL）。
- 支持点击左右区域、滑动、键盘方向键。
- 预加载当前页前后各 N 页。

### 4.3 缩放与平移
- 双击：在“适应宽度”和“原始大小/2x”之间切换。
- 捏合：连续缩放（移动端）。
- 放大后拖拽平移；边界回弹。
- 缩放状态按会话保存，不写入全局配置（可选设置）。

## 5. 交互规范

### 5.1 桌面
- 滚轮：滚动/翻页（按模式）。
- `←/→`：上一页/下一页（分页模式）。
- `↑/↓`、`PageUp/PageDown`、`Space`：滚动（纵向模式）。
- `Home/End`：章节开头/结尾。
- `Ctrl/Cmd + + / -`：缩放。
- `F`：全屏。
- `Esc`：退出全屏 / 返回详情。
- 鼠标移动到上下边缘显示工具栏，静止 2s 隐藏。

### 5.2 Android
- 点击屏幕左/中/右：上一页 / 显示工具栏 / 下一页（分页模式）。
- 上下滑动：滚动（纵向模式）；左右滑动：翻页（分页模式）。
- 双指捏合缩放；双击缩放。
- 返回键：退出阅读器 → 详情页。
- 全屏沉浸：隐藏状态栏/导航栏，可配置。
- 阅读时保持屏幕常亮（P2）。
- 刘海/安全区适配。

## 6. 进度与历史

### 6.1 进度
文件：`<data>/state/reading.json`

```json
{
  "schema_version": 1,
  "entries": {
    "384525": {
      "comic_id": 384524,
      "chapter_id": 384525,
      "page": 12,
      "scroll_ratio": 0.34,
      "mode": "vertical",
      "updated_at": "2026-12-06T16:00:00Z"
    }
  }
}
```

- 按 `chapter_id` 记录。
- 写入去抖 1s；退出/切章时强制写。
- 打开章节时若存在进度，提示“从第 N 页继续 / 从头开始”。
- 章节读完标记为已读（P2）。

### 6.2 历史
- 最近阅读列表：漫画封面、标题、章节、进度、时间。
- 可从历史直接继续阅读。
- 上限 200 条，LRU。

## 7. 与下载/库存的关系

- 阅读器可打开：
  - 在线章节（未下载）
  - 已下载章节（本地）
  - 下载中的章节（已下载的页可读，缺失页在线补）
- 下载完成后，阅读器自动切换到本地源（无需重启）。
- 阅读不会修改下载状态；可单独“下载本章”按钮。
- 本地章节缺失图片时，提示损坏并提供重新下载。

## 8. 错误与降级

| 场景 | 行为 |
|---|---|
| 单页加载失败 | 显示重试占位，不中断整章 |
| 线路失效 | 自动换线，当前页重试 |
| 图片解密失败 | 标记该页损坏，可重试 |
| 本地文件缺失 | 提示“文件缺失”，提供在线读取/重新下载 |
| 内存不足 | 降低预取、淘汰纹理；提示关闭其他应用（移动端） |
| 网络断开 | 已缓存页可继续阅读；未加载页显示离线提示 |

## 9. 性能目标

| 指标 | 目标 |
|---|---|
| 打开章节到首屏 | < 1.5s（正常网络） |
| 翻页到下一页显示 | < 100ms（已预取） |
| 连续滚动 | ≥ 55fps |
| 纹理内存 | < 512MB |
| 预取请求 | 不超过配置窗口，快速跳页能取消 |
| 冷启动阅读历史 | < 200ms |

## 10. 测试

### 单元
- 页面顺序与索引边界
- 预取窗口计算（首/中/尾页）
- 快速跳页取消旧请求
- 进度保存/恢复
- 纵向滚动位置 → 当前页映射
- 分页方向（LTR/RTL）

### 集成
- mock 图片服务器：正常、慢速、失败、空响应
- 在线章节打开 → 首屏 → 翻页 → 进度写入
- 已下载章节本地读取
- 下载中章节混合读取

### 手动
- 长条漫连续滚动
- 快速连续翻页
- 双指缩放/平移
- 切后台再回来
- 弱网/断网
- 大图/超长图内存观察

## 11. 任务映射

- Phase 2：图片管线、ReaderSession、进度、预取（CLI `pages` 在 Phase 1 已提供数据）
- Phase 5：桌面阅读器 MVP
- Phase 6：分页/双页/缩放/历史/设置
- Phase 7：Android 手势/沉浸/常亮


## 12. 进度条/跳页性能

快速拖动底部 Slider 卡顿的根因通常不是 Slider 本身，而是把 `onChanged` 直接绑定到
`PageController.animateToPage`：

- 每移动一像素就启动一次动画；
- `PageView` 会尝试构建/加载经过的页面；
- 每页触发一次 `getPagePath`（下载/解码/拼块）；
- `onPageChanged` 又触发 `setState`、预取和进度保存。

成熟做法是“**拖动预览与最终跳转分离**”：

1. Slider 内部维护 `_dragValue`，`onChanged` 只刷新自己的显示，不改变页面。
2. `onChangeEnd` 才提交跳转。
3. 相邻页用 `animateToPage`，远距离用 `jumpToPage`，避免动画穿过几十页。
4. Slider 独立成子组件，拖动时不重建 `PageView`。
5. 只在页面真正切换后预取下一页，并限制预取窗口。
6. 页面图片已落盘（`Image.file`），避免重复网络/解码。

目前实现已升级为自绘 `PageScrubber`：

- 不再使用 Material `Slider` 的离散 `divisions`（避免档位吸附/延迟感）；
- 手指位置直接映射比值，`CustomPainter` 绘制轨道/进度/圆形拇指；
- 拖动时在拇指上方显示 `当前页 / 总页数` 气泡；
- 松手才提交 `jumpToPage`/`animateToPage`；
- 拖动开始会取消自动隐藏计时器，松手后重新计时。

后续可加：
- 页面加载的 generation/cancellation token；
- `precacheImage` 预热相邻页；
- 更细的拖动惯性/吸附动画（可选）。


## 13. 预取、取消与解码尺寸

### 13.1 拖动预取
- `PageScrubber` 增加 `onPreview(page)`；
- 拖动时按 ~120ms 节流，而不是每像素或纯防抖；
- 目标页调用 `getPagePathCancellable` 写入磁盘缓存；
- 解析路径后用 `precacheImage(ResizeImage(FileImage(...)))` 预热 Flutter 图片缓存；
- 松手跳页时目标页大概率命中，减少黑屏等待。

### 13.2 取消令牌
```text
Dart: getPagePathCancellable(requestId, chapterId, filename)
      cancelPageLoad(requestId)
Rust: page_cache::CancellationToken registry
      tokio::select! { fetch_page, token.cancelled() }
```
- 每个页面请求分配单调递增 `requestId`；
- 页码变化/远跳/拖动预览时，取消窗口外请求；
- Rust 用 `CancellationToken` 真正中止 `reqwest` 请求；
- 用 `PRE_CANCELLED` 集合处理“取消先于注册”的竞态；
- 取消返回 `Ok(None)`，Flutter 侧不展示错误。

### 13.3 解码尺寸
- 显示与 `precacheImage` 共用 `ResizeImage(width: screenPhysicalWidth * 1.5)`；
- 降低大图解码后的内存占用；
- 与取消/预取共享同一个 provider key，避免重复解码。
