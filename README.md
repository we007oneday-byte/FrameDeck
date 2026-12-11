<div align="center">

<img src="public/brand/framedeck-logo.svg" alt="FrameDeck 帧导台" width="760" />

### 本地 AI 视频创作工作站

把剧本、分镜、素材、生成任务、时间线与导出，收进同一个 Windows 桌面工作台。

[![Windows](https://img.shields.io/badge/platform-Windows%2011%20x64-0B0E14?style=flat-square)](#)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square)](https://tauri.app/)
[![Vue](https://img.shields.io/badge/Vue-3-42B883?style=flat-square)](https://vuejs.org/)
[![Rust](https://img.shields.io/badge/Rust-stable-B7410E?style=flat-square)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-Apache--2.0-718BFF?style=flat-square)](LICENSE)

</div>

> [!IMPORTANT]
> FrameDeck 仍在开发中，当前仓库是 MVP 工程基线，不是可直接商用的稳定版本。
> Tela 引擎、模型权重和 FFmpeg 均不随本仓库分发；生成能力是否可用取决于本机安装的引擎、模型与显卡条件。

## 项目简介

FrameDeck（中文名：帧导台）是一款面向 Windows 的本地 AI 视频创作工作站。它不把推理放到云端，而是把桌面应用、项目文件、模型管理、硬件检测和本地推理引擎组织在一个统一界面里。

项目以 **Tela** 作为核心视频推理引擎，通过独立的 Engine Adapter 适配层管理引擎安装、进程、任务和结果；前端使用 **Vue 3 + TypeScript**，桌面容器使用 **Tauri 2**，业务后端使用 **Rust**，本地数据使用 **SQLite**。

设计方向是 **Dark Cinematic Workbench**：深色背景、蓝紫强调色、专业影视后期软件的工作区组织方式。目标不是做一个传统管理后台，而是让复杂的视频生成工作流变得直观、可控、可诊断。

### 它解决什么问题

- 模型、工作流、素材、生成任务散落在不同工具里，项目状态难以复用。
- 云端生成平台依赖网络、排队和额度，本地 GPU 闲置。
- 节点式工作流学习成本高，普通用户不知道从剧本到成片该点哪里。
- 生成失败时缺少日志、硬件状态和可恢复的任务记录。

FrameDeck 的做法是把这些环节收进一个本地项目：项目保存剧本、场景、分镜、素材和生成记录；画布组织节点关系；导演台负责预览与时间线；任务中心统一管理队列、进度、取消、重试和历史。

## 当前状态

| 范围                            | 状态           | 说明                                                     |
| ------------------------------- | -------------- | -------------------------------------------------------- |
| Tauri 2 + Vue 3 + Rust 工程骨架 | 已完成         | 前后端分离，统一 `ApiResult<T>` 信封，SQLite 迁移骨架    |
| 创作工作台 / 项目入口           | 已完成 MVP     | 项目列表、项目创建、工作区入口                           |
| 设置、存储路径、引擎与模型配置  | 已完成 MVP     | 原生文件选择器、设置持久化、引擎路径检测                 |
| 模型库与下载任务                | 已完成 MVP     | Hugging Face / ModelScope 元数据、下载任务、安装状态     |
| 任务中心、日志与诊断            | 已完成 MVP     | 任务队列、进度、取消、失败记录、日志导出基础             |
| Tela 安装与检测链路             | 已完成真实链路 | `tela.exe` 选择、版本探测、`doctor` / `serve` 调用边界   |
| 无限画布与节点编辑              | 进行中         | 数据结构与页面骨架已就位，节点交互仍在迭代               |
| 导演台与时间线                  | 进行中         | 预览、场景控制、时间线管理仍在完善                       |
| ComfyUI 工作流导入              | 进行中         | UI JSON / API JSON 分流解析，未映射节点不执行            |
| 真实模型生成联调                | 待模型权重     | 当前开发机缺少约 27.86 GB 的最小 INT4 组合，未做虚假通过 |

> 项目坚持一条原则：**没有真实数据时显示“未检测 / 未知”，不伪造引擎状态、显存或生成进度。**

## 核心能力

- **创作工作台**：统一项目入口，管理剧本、场景、分镜、素材和生成任务。
- **无限画布**：用节点组织文本、图片、视频、模型与生成任务之间的关系。
- **导演台**：分镜预览、场景控制、生成状态、视频预览与时间线管理。
- **AI 视频生成**：围绕 Tela 支持 T2V、首尾帧 FL2VA、参考素材 Ref2VA 等原生能力。
- **ComfyUI 导入**：区分 UI JSON 与 API JSON，对可映射节点解析、转换和适配，输出兼容性报告。
- **模型管理**：模型下载、安装、版本管理、完整性校验、存储路径配置与硬件适配建议。
- **硬件管理**：检测 GPU、显存、驱动、WebView2、ffmpeg/ffprobe，并给出推理配置建议。
- **项目与文件**：项目创建、保存、恢复、素材管理、视频导出与目录配置。
- **任务中心**：生成队列、进度、取消、失败重试和历史记录。
- **日志诊断**：运行日志、错误堆栈、引擎调用、资源使用和诊断报告导出。
- **个性化设置**：主题、布局、工作区、存储路径和用户偏好。

## 品牌标志

<p align="center">
  <img src="public/brand/framedeck-logo.svg" alt="FrameDeck 横版标志" width="680" />
</p>

<p align="center">
  <img src="public/brand/framedeck-mark.svg" alt="FrameDeck 方形标志" width="76" />
</p>

标志由三张错位叠放的电影画框与 D 形播放符号组成，对应“Frame（画格）+ Deck（叠层/工作台）”的产品含义。主色为 `#718BFF` 到 `#9A6BFF`，深色底为 `#0B0E14`。

品牌标志仅用于 FrameDeck 项目识别展示，**当前不提供单独图标下载包，也不随 Apache-2.0 授予商标使用权**。不要在衍生项目中用该标志暗示官方合作、认证或背书。

## 技术架构

```mermaid
flowchart LR
  UI["Vue 3 + TypeScript<br/>视图 / 交互 / 画布"] <--> IPC["Tauri IPC<br/>Command + Event"]
  IPC <--> CORE["Rust Core<br/>命令 / 服务 / 适配层"]
  CORE <--> DB[("SQLite<br/>设置 / 项目 / 任务")]
  CORE <--> FS["本地文件系统<br/>项目 / 素材 / 导出"]
  CORE <--> ADAPTER["Engine Adapter<br/>进程 / 状态 / 任务"]
  ADAPTER <--> TELA["Tela<br/>CLI / HTTP"]
  CORE <--> MEDIA["媒体工具<br/>FFmpeg / FFprobe"]
  CORE <--> NET["模型源<br/>Hugging Face / ModelScope"]
```

| 层         | 技术                                         | 职责                                             |
| ---------- | -------------------------------------------- | ------------------------------------------------ |
| 桌面容器   | Tauri 2                                      | Windows 窗口、IPC、文件选择、权限边界            |
| 前端       | Vue 3 + TypeScript + Tailwind CSS + 自研组件 | 页面、状态、画布、导演台、任务视图               |
| 状态与路由 | Pinia + Vue Router                           | 全局状态、二级导航、页面切换                     |
| 业务后端   | Rust                                         | 命令编排、任务状态机、持久化、进程管理、硬件检测 |
| 数据       | SQLite（rusqlite bundled）                   | 设置、项目、任务、资产索引                       |
| 推理引擎   | Tela（可选、外部安装）                       | 本地视频生成；通过 Adapter 解耦                  |
| 媒体处理   | FFmpeg / FFprobe（外部）                     | 探测、转码、封装、导出                           |

### 模块边界

```text
src/
├─ app/                 路由、导航、应用装配
├─ components/          通用 UI、布局、图标
├─ features/            按业务域拆分的页面
│  ├─ home/             创作工作台
│  ├─ projects/         项目
│  ├─ workspace/        画布 / 工作区
│  ├─ director/         导演台
│  ├─ tasks/            任务中心
│  ├─ engine/           模型与引擎
│  ├─ resources/        资源中心
│  ├─ logs/             日志与诊断
│  ├─ settings/         设置
│  └─ setup/            首次引导
├─ services/tauri/      前端唯一 IPC 出口
├─ stores/              Pinia
└─ styles/              设计令牌与全局样式

src-tauri/src/
├─ commands/            Tauri 命令，薄编排
├─ services/            业务服务与状态机
├─ adapters/            数据库、Tela、媒体、文件系统
├─ domain/              DTO、领域模型、错误
└─ app/                 应用初始化、迁移、日志
```

约束：前端组件不直接出现 `invoke`；所有后端命令统一返回 `ApiResult<T>`；跨模块只通过已定义的接口契约通信。

## 快速开始

### 环境要求

- Windows 11 x64（首发平台）
- Node.js >= 20.19
- pnpm >= 9
- Rust stable >= 1.85
- Microsoft Edge WebView2 Runtime
- Visual Studio Build Tools（C++ 桌面开发负载）
- 可选：Tela 0.5.x
- 可选：FFmpeg / FFprobe 6.x

### 克隆与运行

```powershell
git clone https://github.com/we007oneday-byte/FrameDeck.git
cd FrameDeck
pnpm install
pnpm tauri dev
```

### 常用命令

```powershell
pnpm dev                 # 仅启动 Vite 前端
pnpm tauri dev           # 启动 Tauri 桌面开发模式
pnpm typecheck           # TypeScript / Vue 类型检查
pnpm test                # 前端单元测试
pnpm lint                # ESLint
pnpm build               # 前端生产构建
cd src-tauri
cargo test               # Rust 单元测试
cargo build              # Rust 调试构建
```

> 仓库不包含 `node_modules`、`dist`、`src-tauri/target`、模型缓存或用户项目数据。首次运行需要自行安装依赖。

## Tela 与模型

Tela 不是本仓库的普通依赖，而是一个**可选的外部本地推理引擎**：

1. 从 Tela 官方发布渠道获取与显卡/驱动匹配的 Windows 版本。
2. 在 FrameDeck 的「设置 → 引擎与模型」或首次引导中选择 `tela.exe`。
3. 通过「模型与引擎 → 运行状态」执行检测；状态只来自本机真实探测。
4. 模型权重放在单独的模型目录，不随仓库分发。

注意：

- Tela 当前使用 **BUSL-1.1**，不是 OSI 开源许可；商业使用门槛、托管推理和再分发范围以官方随版本提供的 `LICENSE` 为准。
- 模型权重有各自的许可证，不能用 Tela 的许可证替代。
- 8 GB 级显存不等同于“所有模型都能流畅运行”；请以 `tela doctor` 和实际任务预检为准。
- 仓库不包含任何 checkpoint、VAE、text encoder 或 LoRA 文件。

## ComfyUI 导入边界

FrameDeck 支持导入 ComfyUI 工作流，但必须区分两种格式：

- **UI JSON**：包含画布布局、节点位置等信息，需要先解析再映射。
- **API JSON**：更接近执行图，节点字段与 UI JSON 不同。

解析后会生成兼容性报告：

- 可映射节点：转换为 FrameDeck 的节点/任务结构。
- 未映射节点：保留但标记为不可执行，不静默丢弃。
- 脚本节点、Python 节点、来源不明的插件：不执行。
- 不承诺所有第三方节点都能无损转换。

## 数据、隐私与脱敏

FrameDeck 是本地优先的桌面应用：

- 项目、素材、任务和设置默认保存在本机。
- 不把用户项目或生成结果上传到 FrameDeck 自有云端。
- 网络仅用于模型元数据、模型文件下载或用户明确配置的外部服务。
- 不内置遥测上报。

需要注意：

- 当前版本将 Hugging Face / ModelScope Token 保存在本机 SQLite 中，未接入 Windows 凭据保险箱。请只在受信任的设备上保存长期 Token。
- 日志和诊断报告可能包含本机路径、引擎命令行和任务参数；对外提交 Issue 前请先脱敏。
- 请不要在 Issue / PR 中粘贴 Token、模型下载地址中的签名参数、私人素材或完整项目文件。

本仓库在公开发布前已做脱敏处理：移除本机绝对路径、用户名、数据库、日志、模型缓存、验收截图和内部评审文档。README 与配置中的路径均为相对路径或占位符。

## 路线图

- [x] Tauri 2 + Vue 3 + Rust 工程骨架
- [x] SQLite 设置库与迁移
- [x] 设置页与二级导航
- [x] 引擎检测、模型库、任务中心、日志诊断
- [ ] 无限画布节点编辑与连线
- [ ] 导演台时间线与分镜联动
- [ ] ComfyUI 工作流完整映射与兼容性报告
- [ ] Tela 真实模型生成联调
- [ ] 安装包、自动更新与崩溃恢复
- [ ] 更完整的测试矩阵与性能基线

## 参与贡献

欢迎提交 Issue 和 Pull Request，但请遵守以下边界：

1. 不引入未经评估的第三方依赖，不擅自替换 Tauri / Vue / Rust / Tela 技术栈。
2. 前端改动必须复用 `src/styles/tokens.css` 的设计令牌，不另起一套配色和组件规范。
3. 不提交模型权重、引擎二进制、用户项目、日志、数据库或任何 Token。
4. 提交前至少运行 `pnpm typecheck`、`pnpm test` 和 `cargo test`；涉及 UI 的改动附截图或复现步骤。
5. 对尚未验证的 Tela 能力、模型兼容性和第三方节点，明确标注“未验证”，不要用 mock 数据冒充真实结果。

## 许可证

本项目以 **Apache License 2.0** 发布，版权归 FrameDeck contributors 所有。完整文本见 [LICENSE](LICENSE)。

第三方组件、Tela、FFmpeg、模型权重和品牌资产有各自的许可或使用约束，详见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 与 [NOTICE](NOTICE)。

## 致谢

感谢 Tauri、Vue、Rust、SQLite、FFmpeg、Tela 及其生态的维护者。FrameDeck 的界面与工作流组织参考了公开的桌面创作工具和节点式工作流实践，但代码、设计稿和品牌资产均为独立实现。
