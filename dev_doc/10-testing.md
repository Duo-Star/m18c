# 10 测试与质量

## 1. 测试金字塔

```text
        E2E / 手动真机
       /              \
  集成测试（mock 网络 + 临时目录）
 /                                \
单元测试（domain/core，纯函数/状态机）
```

原则：
- 业务逻辑优先单测，不依赖网络与磁盘。
- 网络层用录制夹具 + mock 服务器。
- 下载/导出用临时目录做真实 IO 集成测试。
- GUI 以 Flutter widget test + 手动/截图验收为主。

## 2. 单元测试范围

| 模块 | 测试点 |
|---|---|
| 签名 | 固定 ts → token；secret 区分 |
| 解密 | 固定密文；坏 base64；坏 padding；非法 UTF-8 |
| 块数计算 | 四个分支边界 |
| 图片拼块 | 已知碎块 → 期望像素 |
| 目录模板 | 多级、空段、非法字符、Windows 保留名 |
| 配置 | 默认值、反序列化、损坏文件恢复 |
| 错误映射 | 每个 NetworkError → AppError |
| 任务状态机 | 所有合法/非法转换 |
| 队列持久化 | 序列化往返、恢复规则 |
| 导出跳过策略 | 三种模式矩阵 |
| 分页计算 | 边界值（0、1、整除） |
| 阅读会话 | 当前页/滚动映射、首尾页、切章 |
| 预取策略 | 窗口计算、快速跳页取消 |
| 阅读进度 | 保存/恢复、LRU 上限 |
| 页面缓存 | 命中/淘汰/上限 |

## 3. 网络测试

### 3.1 夹具

目录：`crates/m18c-infra/tests/fixtures/`

每个夹具包含：

```json
{
  "name": "search_page",
  "request": { "method": "GET", "path": "/search", "query": "..." },
  "ts": 1733558400,
  "response": { "status": 200, "body": "..." },
  "expected": "search_page.json"
}
```

要求：
- 脱敏：Cookie、token、用户名、头像 URL。
- 固定 `ts`，保证解密可复现。
- 覆盖：正常、空结果、JM 号重定向、401、非 JSON、停放页、429。

### 3.2 Mock 服务器

使用 `wiremock`（或 `httpmock`）：

```rust
#[tokio::test]
async fn search_retries_on_timeout() { ... }

#[tokio::test]
async fn parked_page_switches_mirror() { ... }

#[tokio::test]
async fn image_empty_response_retries_with_ts() { ... }
```

### 3.3 录制流程

1. 用 `m18c doctor --record`（开发专用）发起真实请求。
2. 保存原始响应到 `fixtures/raw/`（不提交）。
3. 脱敏脚本生成可提交夹具。
4. 人工检查无敏感信息。
5. 更新期望解析结果。

## 4. 下载、导出与阅读测试

### 4.1 下载
- 用本地 HTTP 服务器提供 1x1 PNG / 已知 WebP 碎块。
- 场景：
  - 正常下载完整章节
  - 中间断开 → 重启恢复
  - 已存在图片跳过
  - 图片 404 → 重试 → 失败
  - 数量不一致 → 任务失败且无正式目录
  - 暂停时无新请求
  - 并发上限断言（记录最大并发数）

### 4.2 导出
- 构造 3 章、每章 3 张图。
- 断言：
  - CBZ 内文件顺序与数量
  - ComicInfo.xml 字段
  - PDF 页数
  - 合并 PDF 书签
  - 跳过策略
  - 同作品并发导出被拒绝

### 4.3 阅读器
- 使用已知碎块 WebP 构造测试章节。
- 场景：
  - 在线打开 → 首屏页显示
  - 预取窗口按配置请求，窗口外不请求
  - 快速跳页取消旧请求
  - 单页失败重试，不阻塞其他页
  - 本地章节与在线章节拼块结果一致
  - 纵向滚动位置 ↔ 当前页映射
  - 分页模式 LTR/RTL 顺序
  - 阅读进度保存/恢复（模拟强杀）
  - 缓存上限与 LRU 淘汰
  - 长条漫内存峰值受控

## 5. CLI 测试

- `assert_cmd` + `predicates`。
- 覆盖：
  - `--help`
  - `--json` schema
  - 退出码
  - 非 TTY 无 ANSI
  - 错误信息不泄露凭据
  - `config set` 校验失败

## 6. GUI 测试

### 6.0 Flutter / FRB
- `flutter analyze` 必须零 issue。
- `flutter test`：widget 测试（页面状态、表单校验、空/错误状态）。
- `RUST_BACKTRACE=0 flutter test integration_test/bridge_test.dart -d linux --no-dds`：验证 FRB 命令、异步、流、错误映射。
  - 必须关闭 Rust backtrace：FRB 2.13 在错误路径格式化 anyhow backtrace 时会卡住集成测试 app。
- Rust 侧单测覆盖桥接 DTO 与纯逻辑。
- 真机 Android 用 `flutter run` / 安装 APK 做冒烟。

### 6.1 Widget 测试
- 重点覆盖：表单校验、状态机渲染、空/错误状态、响应式断点。

### 6.2 截图验收
- 每个页面：浅色/深色、窄屏/宽屏。
- 保存到 `dev_doc/assets/screens/`。
- 使用固定测试数据，避免接口变化导致截图漂移。

### 6.3 手动清单
- 桌面：Windows / Linux 各一台。
- Android：至少一台 arm64 真机。
- 场景：首次启动、搜索、打开章节阅读、翻页/缩放、续读、下载、暂停、强杀恢复、导出、打开目录、切换主题。

## 7. CI

```yaml
jobs:
  rust-fmt:      cargo fmt --check
  rust-clippy:   cargo clippy --workspace --all-targets -- -D warnings
  rust-test:     cargo test --workspace
  rust-layers:   cargo run -p m18c-xtask -- check-layers
  rust-audit:    cargo audit
  flutter:       flutter analyze && flutter test
  flutter-frb:   RUST_BACKTRACE=0 xvfb-run -a flutter test integration_test/bridge_test.dart -d linux --no-dds
  build-linux:   flutter build linux --release
  build-android: flutter build apk --release --target-platform android-arm64
```

阶段门禁：

| 阶段 | 必须通过 |
|---|---|
| 每个 PR | fmt、clippy、test、layers |
| Phase 1+ | 网络夹具测试 |
| Phase 2+ | 阅读引擎集成测试 |
| Phase 3+ | 下载集成测试 |
| Phase 4+ | 导出集成测试 |
| Phase 5+ | Flutter Linux release 构建 |
| Phase 7+ | Android 编译 job |
| Phase 7+ | Flutter Android 真机冒烟 |
| Release | 全部 + 手动清单 |

## 8. 性能测试

| 指标 | 方法 | 阈值 |
|---|---|---|
| 启动时间 | 进程启动 → 首帧 | < 1.5s |
| 空载内存 | 启动后 10s RSS | < 150MB |
| 列表滚动 | 1000 条，统计 frame time | p95 < 18ms |
| 下载吞吐 | 固定测试集 | ≥ 原版 |
| 单章峰值内存 | 200 张图 | < 200MB |
| 阅读首屏 | 打开章节到第一页 | < 1.5s |
| 翻页延迟 | 已预取页 | < 100ms |
| 阅读纹理内存 | 连续滚动 100 页 | < 512MB |
| 库扫描 | 1000 部 | 冷 < 5s，热 < 500ms |

工具：
- `hyperfine`（启动）
- `dhat` / `heaptrack`（内存）
- Flutter DevTools timeline / `FrameTiming`
- `criterion`（核心算法）

> 基准数据写入 `dev_doc/perf-baseline.md`（后续创建）。

## 9. 模糊测试

- `cargo-fuzz`：
  - `decrypt_data`（任意 base64/密文）
  - `JmResp` 解析（任意 JSON）
  - 图片头部解析（`image::guess_format` 前置）
  - 目录模板格式化
  - 阅读进度 JSON（损坏/超大）
- 目标：不 panic、不越界、错误可控。

## 10. 发布前检查

- [ ] 三端产物可安装/运行
- [ ] 版本号一致
- [ ] 配置迁移（本版本 schema）测试通过
- [ ] 库格式往返测试通过
- [ ] 日志无敏感信息
- [ ] 许可证与第三方声明
- [ ] 用户文档更新
- [ ] CHANGELOG
- [ ] 回滚方案（保留上一版本下载链接）
