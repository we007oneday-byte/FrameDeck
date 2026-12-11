use serde::{Deserialize, Serialize};

/// 健康检查 DTO
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthReport {
    pub status: String,
    pub app_name: String,
    pub app_version: String,
    pub schema_version: u32,
    pub uptime_ms: u64,
    /// 引擎连接状态。未接入时必须为 false，前端据此显示“引擎未接入”。
    pub engine_connected: bool,
}
