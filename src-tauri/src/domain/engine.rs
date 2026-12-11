use serde::{Deserialize, Serialize};

/// 引擎连接状态。`Unknown` / `NotFound` 都是合法结果，
/// 只有真实探测成功才允许 `Ready`（FD-BE-001 4.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineConnectionState {
    Unknown,
    NotFound,
    Ready,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatus {
    pub state: EngineConnectionState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl EngineStatus {
    pub fn not_configured() -> Self {
        Self {
            state: EngineConnectionState::Unknown,
            engine_id: None,
            version: None,
            message: Some("尚未执行引擎发现（等待 BE-WP05 接入）。".to_string()),
        }
    }
}

/// 候选来源，按可信度从高到低排列：用户显式指定 > 应用托管 > 系统 PATH > 常见安装位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoverySource {
    UserConfigured,
    AppManaged,
    SystemPath,
    CommonLocation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineCandidate {
    pub source: DiscoverySource,
    /// 展示用路径，前端只用于显示，不作为可写句柄
    pub path: String,
    pub exists: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    /// 版本探测需针对锁定版本完成 CLI 契约测试后才启用，当前恒为 None
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// 用户在文件选择框中选中的引擎文件（已通过校验）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineBinarySelection {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
}

/// 引导安装步骤（FD-REQ-001 首次启动旅程第 2 阶段）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuidanceStep {
    pub order: u32,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineDiscoveryResult {
    pub state: EngineConnectionState,
    pub selected: Option<EngineCandidate>,
    pub candidates: Vec<EngineCandidate>,
    /// 未找到引擎时给出的安装引导；已找到时为空
    pub guidance: Vec<GuidanceStep>,
    pub doc_url: String,
    /// RFC3339 UTC
    pub probed_at: String,
    /// 本次探测是否包含版本读取（当前为 false，BE-WP05 完成后置 true）
    pub version_probe_enabled: bool,
}

/// 引擎适配器端口：由 adapters/tela 实现，domain 只声明契约。
/// 这样 domain 与具体 CLI/HTTP 实现解耦（Ports & Adapters）。
pub trait EngineAdapter: Send + Sync {
    fn discover(&self) -> EngineDiscoveryResult;
}

/// 能力矩阵：由探测结果驱动，前端据此渲染可用模式与参数
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineCapabilities {
    pub engine_version: String,
    pub supported_tasks: Vec<String>,
    pub supports_streaming_progress: bool,
    pub supports_cancel: bool,
    pub supports_audio: bool,
    pub detected_at: String,
}

/// 预检问题项（FD-BE-001 5.3）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightIssue {
    pub code: String,
    pub message: String,
    pub level: crate::domain::environment::CheckStatus,
}
