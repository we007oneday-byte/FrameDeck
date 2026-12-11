# 架构说明

## 目标

FrameDeck 是一个本地优先的 Windows 桌面应用。核心约束是：前端只负责视图和交互，Rust 负责业务编排、持久化、文件与进程管理，Tela 作为独立推理引擎通过适配层接入。

## 分层

```text
Vue 3 + TypeScript
        │  Tauri IPC（Command / Event）
        ▼
Rust Core
  ├─ commands/     薄编排，参数校验，返回 ApiResult<T>
  ├─ services/     任务状态机、设置、模型、项目、日志
  ├─ adapters/     SQLite、Tela、媒体工具、文件系统
  └─ domain/       DTO、领域模型、错误映射
        │
        ├─ SQLite（设置、项目、任务、资产索引）
        ├─ 本地文件系统（项目、素材、导出）
        └─ Tela（CLI / HTTP，外部安装）
```

### 前端

- `src/app`：路由、导航、应用装配。
- `src/features`：按业务域拆分页面。
- `src/components`：通用 UI 与布局组件。
- `src/services/tauri`：前端唯一 IPC 出口；组件内不直接 `invoke`。
- `src/stores`：Pinia 状态。
- `src/styles/tokens.css`：颜色、字体、间距、圆角、阴影等设计令牌。

所有页面复用统一设计系统，不单独定义全局配色、组件尺寸和交互逻辑。

### 后端

- `commands` 只做薄编排，不承载业务状态机。
- `services` 负责业务规则、任务生命周期、模型安装流程和日志。
- `adapters` 隔离 SQLite、Tela、FFmpeg、文件系统等外部实现。
- 所有命令返回统一信封：`ok`、`data`、`error`、`request_id`、`schema_version`。
- 任务提交只返回 `task_id`，长任务通过事件推送状态。

## Tela 适配

Tela 是可选的本地推理引擎，不是 Rust 进程内的库。适配层负责：

1. 解析用户配置的 `tela.exe` 路径与版本。
2. 启动/探测 `doctor`、`serve`、`/health` 等能力。
3. 把 Tela 的任务状态映射为 FrameDeck 的任务状态。
4. 管理进程退出、取消、超时和错误日志。

不得在 Rust 中重写 Tela 的推理逻辑，也不得引入独立 Python 服务作为核心后端。

## 数据

| 数据       | 位置                    | 说明                                 |
| ---------- | ----------------------- | ------------------------------------ |
| 设置       | 本机 SQLite             | 引擎路径、模型目录、下载源、用户偏好 |
| 项目       | 用户选择的项目目录      | 项目元数据、画布、分镜、引用         |
| 素材与导出 | 用户选择的资源/导出目录 | 不进入仓库                           |
| 日志       | 本机应用日志目录        | 诊断用，导出前需脱敏                 |
| 模型权重   | 用户选择的模型目录      | 不随仓库分发                         |

SQLite 使用 WAL，`user_version` 记录迁移版本。模型移动采用复制、校验、原子切换、旧目录清理的顺序，失败时保留原目录。

## 任务状态

```text
draft → validating → ready → queued → submitting → running → succeeded → archived
                              │           │           │
                              │           │           └→ failed → retryable
                              │           └→ cancel_requested → cancelled
                              └→ blocked
```

任务状态与 Tela 原始状态分离。前端只展示 FrameDeck 的任务状态；Tela 的返回值由适配层映射，不直接泄漏到 UI。

## 构建与测试

```powershell
pnpm typecheck
pnpm test
pnpm build
cd src-tauri
cargo test
```

前端测试使用 Vitest，Rust 使用 Cargo test。涉及 UI 的改动应提供截图或可复现步骤；涉及引擎的改动必须标注真实、未验证或阻塞状态。

## 安全边界

- Tauri capability 只开放必要的命令。
- 文件选择由 Rust 侧原生对话框完成，前端不获得任意文件系统权限。
- ComfyUI 只解析 JSON，不执行 Python 节点、脚本节点或来源不明的插件。
- Token 当前保存在本机 SQLite，未接入系统凭据保险箱；共享设备上不建议保存长期 Token。
- 日志可能包含本机路径和任务参数，对外提交前必须脱敏。
