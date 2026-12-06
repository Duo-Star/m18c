# m18c 开发文档索引

> 项目：m18c（禁漫客户端重写版）
> 状态：Phase 0 完成（Flutter + Rust spike 通过）
> 平台：Windows / Linux / Android（Web 路线已放弃）
> 技术基线：Rust 1.96 / edition 2024 + Flutter 3.50 / Dart 3.14（flutter_rust_bridge 2.13）
> 文档更新时间：2026-12

## 1. 文档地图

| 文档 | 内容 | 读者 |
|---|---|---|
| [01-goals.md](01-goals.md) | 项目目标、原则、非目标、成功标准 | 所有人 |
| [02-requirements.md](02-requirements.md) | 功能需求矩阵、平台范围、CLI 需求 | 产品/开发 |
| [03-architecture.md](03-architecture.md) | 分层架构、crate 划分、端口与适配器、事件模型 | 开发 |
| [04-platform.md](04-platform.md) | 桌面 / Android 的约束与构建方式 | 开发 |
| [05-data-storage.md](05-data-storage.md) | 配置、漫画库、任务队列、缓存、日志的存储设计 | 开发 |
| [06-network-api.md](06-network-api.md) | 接口、签名、解密、线路探测、重试与错误分类 | 开发 |
| [07-ui-ux.md](07-ui-ux.md) | Material 3 设计规范、响应式布局、交互与组件 | UI/开发 |
| [08-roadmap.md](08-roadmap.md) | 分阶段路线图、里程碑、退出标准 | 所有人 |
| [09-backlog.md](09-backlog.md) | 详细任务清单（可勾选） | 开发 |
| [10-testing.md](10-testing.md) | 测试策略、夹具、CI、验收门禁 | 开发 |
| [11-risks-decisions.md](11-risks-decisions.md) | 风险登记、架构决策记录、开放问题 | 所有人 |
| [12-reader.md](12-reader.md) | 即时漫画浏览（阅读器）的设计、交互、缓存与测试 | 开发 |
| [13-phase0-verification.md](13-phase0-verification.md) | Phase 0 实施与验证记录 | 所有人 |
| [14-tech-stack-flutter.md](14-tech-stack-flutter.md) | 技术栈迁移：Flutter UI + Rust 核心（权威） | 所有人 |
| [15-rust-core-status.md](15-rust-core-status.md) | Rust 内核实现现状 | 所有人 |
| [16-handoff.md](16-handoff.md) | 上下文压缩前的交接快照与下一步 | 所有人 |

## 2. 一句话定位

一个**架构干净、轻量、鲁棒、高性能**的禁漫客户端：

- 同一套 Rust 核心，驱动 **桌面 GUI、Android、CLI** 三个前端；
- **打开章节即可在线阅读**，不强制整章下载；阅读与下载共用图片管线；
- GUI 只负责呈现与交互，业务逻辑全部可被 CLI 与测试直接调用；
- 不依赖 WebView / 浏览器内核，桌面与移动端保持原生渲染；
- 把原版踩过的坑（线路失效、任务不持久、导出状态丢失、代理语义模糊）在架构层解决。

## 3. 核心原则

1. **核心与界面分离**：`domain` / `core` 不依赖 Flutter、reqwest、tokio、文件系统。
2. **端口与适配器**：网络、文件、时钟、通知、密钥存储全部通过 trait 注入，平台差异只存在于 `infra`。
3. **CLI 是一等公民**：任何 GUI 能做的核心操作，CLI 都能做；GUI 只是 `app` 服务的一个前端。
4. **阅读即一等功能**：在线看图不是下载的附属品；页面按需加载、预取、可续读。
5. **默认鲁棒**：多线路自动探测、失败回退、任务持久化、断点续传、结构化错误。
6. **默认轻量**：不做无必要的抽象；二进制裁剪、按需加载图片、列表与页面虚拟化。
7. **移动优先的响应式 UI**：先保证窄屏可单手操作，再扩展到桌面多栏。
8. **可测试**：签名、解密、图片还原、目录模板、导出格式、阅读进度全部有确定性测试。
9. **渐进交付**：每个阶段都能独立运行、独立验收，不搞“大爆炸式重写”。

## 4. 技术基线（Phase 0 锁定）

| 领域 | 选择 | 说明 |
|---|---|---|
| 语言 | Rust 1.96+ / edition 2024 + Dart 3.14 | 核心与 UI 分离 |
| UI | Flutter 3.50 / Material 3 | 桌面 / Android 同一套 UI |
| 桥接 | `flutter_rust_bridge` 2.13 | 命令 + 事件流，不传大块 RGBA |
| HTTP | `reqwest` + `rustls-tls` | 避免 OpenSSL 平台差异 |
| 异步 | `tokio`（Rust） / Dart async | 通过桥接边界隔离 |
| 序列化 | `serde` + JSON / TOML | 配置 TOML，数据 JSON |
| 图片 | `image` + `rayon` | 解码、拼块、转码 |
| CLI | `clap` 4 | 子命令 + `--json` |
| 日志 | `tracing` + 自定义环形缓冲 | GUI 实时日志 / CLI stderr |
| 错误 | `thiserror`（库）+ `anyhow`（桥接） | 可分类、可展示、可序列化 |
| 测试 | `cargo test` + `flutter test` + FRB 集成测试 | 网络层与桥接均可离线验证 |
| 压缩/导出 | `zip` / `lopdf` | CBZ 桌面 + Android；PDF 桌面优先 |

> 版本号在 Phase 0 由 `Cargo.toml` 锁定；本文档不追每个小版本。

## 5. 里程碑一览

| 里程碑 | 内容 | 对应阶段 |
|---|---|---|
| M0 | Flutter + Rust 桥接 Hello World（Linux/Android）+ CI | Phase 0 |
| M1 | 只读核心 + CLI（搜索/详情/每周/登录/图片列表） | Phase 1 |
| M2 | 图片管线 + 在线阅读引擎（可测试，无 GUI） | Phase 2 |
| M3 | 下载引擎 + CLI 下载 + 断点续传 | Phase 3 |
| M4 | 本地库存 + CBZ/PDF 导出 | Phase 4 |
| M5 | Flutter 桌面 GUI MVP（含阅读器） | Phase 5 |
| M6 | Flutter 桌面完整对等（收藏/每周/库存/分页阅读） | Phase 6 |
| M7 | Android APK 可用（阅读 + 下载 + SAF） | Phase 7 |
| M8 | v1.0 打包、加固、文档 | Phase 8 |

## 6. 文档维护约定

- 任务状态只在 [09-backlog.md](09-backlog.md) 维护，文档其余部分不写“已完成”。
- 架构变更必须先改 [11-risks-decisions.md](11-risks-decisions.md) 的 ADR，再改代码。
- 需求变更先改 [02-requirements.md](02-requirements.md)，并标注优先级与平台。
- 阅读器相关变更同时更新 [12-reader.md](12-reader.md)。
- 每个 Phase 结束更新 [08-roadmap.md](08-roadmap.md) 的退出标准勾选情况。
