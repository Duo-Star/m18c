# 06 网络与 API 层

## 1. 协议概述

禁漫客户端协议是**签名 + AES 加密 JSON** 的 APP 接口，不是网页 HTML 解析。

请求：
```text
GET/POST https://{mirror}{path}?{query}
Headers:
  token: md5(ts + secret)
  tokenparam: "{ts},2.0.13"
  user-agent: <桌面 Chrome UA>
  cookie: <会话 Cookie>（登录后）
```

响应：
```json
{ "code": 200, "data": "<base64(AES-256-ECB)>", "errorMsg": "" }
```

`data` 解密后是真正的业务 JSON。

## 2. 接口清单

| 功能 | Method | Path | 关键参数 | 解密后类型 |
|---|---|---|---|---|
| 登录 | POST | `/login` | form: username, password | `UserProfile` |
| 用户信息 | POST | `/login` | Cookie | `UserProfile` |
| 搜索 | GET | `/search` | `main_tag=0`, `search_query`, `page`, `o` | `SearchPage` 或 `Redirect` |
| 漫画详情 | GET | `/album` | `id` | `ComicDetail` |
| 章节详情 | GET | `/chapter` | `id` | `ChapterDetail`（含 images 文件名） |
| 图片乱序参数 | GET | `/chapter_view_template` | `id`, `v`, `mode=vertical`, `page=0`, `app_img_shunt=1`, `express=off` | HTML 片段（提取 `var scramble_id = N;`） |
| 收藏夹 | GET | `/favorite` | `page`, `o`, `folder_id` | `FavoritePage` |
| 收藏/取消收藏 | POST | `/favorite` | form: `aid` | `ToggleFavorite` |
| 每周必看信息 | GET | `/week` | - | `WeeklyInfo` |
| 每周必看列表 | GET | `/week/filter` | `id`, `type` | `WeeklyList` |

排序参数：
- 搜索 `o`：`mr`（最新）、`mv`（点击）、`mp`（图片）、`tf`（爱心）。
  > 具体值以旧实现 `SearchSort::as_str()` 为准，Phase 1 用夹具确认。
- 收藏 `o`：收藏时间 / 更新时间。
- 每周：`id` 为分类，`type` 为类型。

## 3. 签名与加密

### 3.1 请求签名

```text
secret = "18comicAPP"                  # 普通接口
secret = "18comicAPPContent"           # /chapter_view_template
ts     = 当前 Unix 秒
token  = lowercase_hex(md5(ts.to_string() + secret))
```

### 3.2 响应解密

```text
key        = lowercase_hex(md5(ts.to_string() + "185Hcomic3PAPP7R"))
cipher     = AES-256-ECB(key)
plaintext  = AES_decrypt(base64_decode(data))
plaintext  = strip_pkcs7(plaintext)
json       = utf8(plaintext)
```

注意：
- 使用**请求时的 ts** 解密，不是响应时间。
- 密钥取 md5 十六进制字符串的 32 字节（不是 hex 解码后的 16 字节）。
- PKCS#7 去填充需要校验长度，防止越界/恶意数据。
- 解密失败归类为 `Protocol` 错误，不可重试（除非 ts 漂移）。

### 3.3 图片乱序还原

图片 CDN 返回纵向切块的 WebP。还原步骤：

1. 计算 `block_num`：
```text
if chapter_id < scramble_id: 0
else if chapter_id < 268850: 10
else:
    x = 10 if chapter_id < 421926 else 8
    s = md5(f"{chapter_id}{filename_without_ext}")
    block_num = (last_char_code(s) % x) * 2 + 2
```
2. 将图片纵向切成 `block_num` 块（最后一块含余数）。
3. 逆序拼接。

GIF 不参与还原，原样保存。

## 4. 线路（Mirror）管理

### 4.1 目标

- 内置线路失效不能导致应用不可用。
- 用户手动选择优先。
- 自动探测结果缓存，避免每次启动都测。
- 能识别“域名停放页”这种伪 200。

### 4.2 数据结构

```rust
pub struct Mirror {
    pub id: String,          // "domain1" / "custom"
    pub host: String,        // www.example.com
    pub source: MirrorSource,// Builtin | Custom
}

pub enum MirrorHealth {
    Unknown,
    Healthy { latency_ms: u64, checked_at: u64 },
    Unhealthy { reason: HealthFailure, checked_at: u64 },
}
```

### 4.3 探测流程

```text
启动 / 用户点“检测线路”
  -> 对候选列表并发探测（超时 3s）
  -> 请求 GET /week，带签名
  -> 判定：
       2xx 且 body 是合法 JSON（code 字段存在）      => Healthy
       2xx 但 body 是 HTML / 含 "domain is for sale" => Parked
       3xx 且跳转到外部                            => Parked/Redirect
       超时 / 连接失败 / TLS 失败                   => Unreachable
  -> 选延迟最低的 Healthy 作为当前线路
  -> 缓存到 <cache>/mirrors.json（TTL 10 分钟）
```

### 4.4 运行期切换

- 当前线路连续 N 次 `Protocol` 或 `Network` 失败 → 标记 unhealthy，立即尝试下一个。
- 切换后重放当前请求一次（仅幂等请求：GET；POST 登录不自动重放）。
- 用户手动选择线路时，忽略自动切换，但失败时提示“线路可能失效，是否自动检测”。

### 4.5 内置线路

```rust
const BUILTIN_MIRRORS: &[&str] = &[
    "www.cdnzack.cc",
    "www.cdnhth.cc",
    "www.cdnhth.net",
    "www.cdnbea.net",
    "www.cdn-mspjmapiproxy.xyz",
];
```

要求：
- 线路列表不写死在业务逻辑里，放在 `m18c-domain::mirrors`。
- 允许通过配置追加自定义线路。
- P2：支持从远程清单更新，但必须签名/白名单，避免供应链风险。

## 5. HTTP 客户端

### 5.1 选型

- `reqwest` + `rustls-tls`（禁用默认 OpenSSL）。
- 原生：`tokio`。
- Cookie：`reqwest::cookie::Jar`。

### 5.2 客户端拆分

| 客户端 | 用途 | 超时 | 重试 |
|---|---|---|---|
| API client | JSON 接口 | 20s | 3 次退避 |
| Image client | 图片 CDN（阅读 + 下载） | 60s | 3 次，空响应加 ts 重试 |
| Probe client | 线路探测 | 3s | 0 |

阅读器要求：
- 单页请求可取消（`CancellationToken`）。
- 预取窗口最多 3–5 个并发，快速跳页立即取消窗口外请求。
- 单页失败不重试整章，只重试该页。
- 图片请求不得阻塞 UI 线程。

不要共用一个 client 的 timeout：图片和探测差异很大。

### 5.3 代理

```rust
pub enum ProxyMode {
    Direct,   // no_proxy
    System,   // 读取环境变量 + 平台系统代理
    Custom { url: Url },
}
```

行为：
- `Direct`：`builder.no_proxy()`。
- `System`：
  - 读取 `HTTPS_PROXY` / `HTTP_PROXY` / `ALL_PROXY` / `NO_PROXY`。
  - Windows 读取 WinINET 设置（P1）。
  - Linux 可读取 `gsettings`（P2）。
  - 明确在设置页显示“当前生效代理：xxx / 未检测到”。
- `Custom`：仅支持 `http://` / `socks5://`，校验 URL。
- 代理变更后重建 client，不重启应用。

### 5.4 重试策略

可重试：
- 连接超时、读超时
- 5xx
- 429（遵守 `Retry-After`）
- 图片空响应

不可重试：
- 401/403（认证）
- 404
- 解密失败 / JSON 解析失败（可能线路错误，换线而不是重试）
- 参数错误

策略：
```text
attempt = 0
loop:
  resp = send()
  if ok: return
  if !retryable or attempt >= max: return err
  delay = min(base * 2^attempt, 30s) * jitter(0.5..1.5)
  sleep(delay)
  attempt += 1
```

### 5.5 速率限制

- API：全局 token bucket，默认 5 req/s，可配置。
- 图片：由下载引擎的并发 + 间隔控制，不再额外限速。
- 429 时暂停该主机 30s，并降低速率。

## 6. 错误分类

```rust
pub enum NetworkError {
    Dns,
    Connect,
    Tls,
    Timeout,
    HttpStatus(u16),
    Decrypt,
    InvalidJson,
    ParkedPage,
    AuthRequired,
    RateLimited { retry_after: Option<u64> },
    Cancelled,
}
```

映射到 `AppError`：
- `Dns/Connect/Tls/Timeout` → `Network`，retryable=true
- `HttpStatus(5xx)` → `Network`，retryable=true
- `HttpStatus(401/403)` → `Auth`，retryable=false
- `HttpStatus(404)` → `NotFound`
- `Decrypt/InvalidJson/ParkedPage` → `Protocol`，触发换线
- `RateLimited` → `RateLimited`，retryable=true

## 7. 测试策略

### 7.1 夹具
- 在 `crates/m18c-infra/tests/fixtures/` 保存脱敏后的真实响应：
  - `search_page.json`
  - `search_redirect.json`
  - `comic.json`
  - `chapter.json`
  - `weekly_info.json`
  - `weekly_list.json`
  - `favorite_page.json`
  - `login.json`
- 每个夹具包含：请求路径、ts、原始响应、期望解析结果。

### 7.2 Mock 服务器
- 使用 `wiremock` 或 `httpmock`。
- 测试：
  - 正常 200 + 加密 body
  - 401
  - 非 JSON（停放页）
  - 超时
  - 429 + `Retry-After`
  - 图片空响应后加 ts 重试

### 7.3 确定性测试
- 签名：固定 ts → 固定 token。
- 解密：固定 ts + 密文 → 固定明文。
- 块数计算：覆盖 `id < scramble_id`、`< 268850`、`< 421926`、`>= 421926`。
- 图片还原：构造已知碎块图，断言像素顺序。

## 8. 安全

- 仅允许 HTTPS；自定义域名强制 `https://`。
- 不提供“忽略证书错误”选项。
- 日志脱敏：`token`、`cookie`、`password`、`authorization`、`set-cookie`。
- 不把完整响应体写入错误日志（可能很大/敏感）；只记录长度与状态。
- 线路自定义输入校验：禁止 IP 字面量、禁止非 443 端口（P2 可放宽）。
- 登录失败不区分“用户名不存在/密码错误”，统一提示。

## 9. 待确认事项（Phase 1 用夹具验证）

1. `SearchSort` 的 `o` 参数精确值。
2. 收藏排序参数精确值。
3. `/chapter_view_template` 返回格式是否始终为 HTML 片段。
4. 图片 CDN 是否仍只返回 webp/gif；是否需要支持 jpg。
5. 登录接口是否返回 `Set-Cookie`，Cookie 有效期。
6. API 是否需要 `Accept` / `Content-Type` 等额外头。
