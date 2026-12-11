use serde::{Deserialize, Serialize};

/// 检测项状态：`Unknown` 必须作为显式状态存在，
/// 不允许把“未检测”当成 `Pass` 展示（FD-FE-001 8.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Warning,
    Fail,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentCheck {
    pub id: String,
    pub label: String,
    pub status: CheckStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// 数据来源，便于诊断追溯（NFR-08）
    pub source: String,
}

impl EnvironmentCheck {
    pub fn pass(id: &str, label: &str, value: impl Into<String>, source: &str) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            status: CheckStatus::Pass,
            value: Some(value.into()),
            message: None,
            source: source.to_string(),
        }
    }

    pub fn unknown(id: &str, label: &str, message: impl Into<String>, source: &str) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            status: CheckStatus::Unknown,
            value: None,
            message: Some(message.into()),
            source: source.to_string(),
        }
    }

    pub fn warn(
        id: &str,
        label: &str,
        message: impl Into<String>,
        source: &str,
    ) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            status: CheckStatus::Warning,
            value: None,
            message: Some(message.into()),
            source: source.to_string(),
        }
    }

    pub fn fail(
        id: &str,
        label: &str,
        message: impl Into<String>,
        source: &str,
    ) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            status: CheckStatus::Fail,
            value: None,
            message: Some(message.into()),
            source: source.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectoryStatus {
    pub label: String,
    pub path: String,
    pub exists: bool,
    pub writable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentReport {
    pub os_name: String,
    pub os_version: String,
    pub arch: String,
    pub app_version: String,
    pub directories: Vec<DirectoryStatus>,
    pub checks: Vec<EnvironmentCheck>,
    /// RFC3339 UTC
    pub detected_at: String,
}
