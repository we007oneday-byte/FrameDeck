use serde::{Deserialize, Serialize};
use std::fmt;

/// 稳定机器可读错误码（FD-IC-001 6）。
///
/// 序列化后为大写下划线形式，例如 `APP_INVALID_ARGUMENT`。
/// 新增错误码必须同步前端 `AppErrorCode` 联合类型，视为契约变更。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    AppInvalidArgument,
    AppPermissionDenied,
    AppPathOutsideScope,
    EngineNotFound,
    EngineVersionUnsupported,
    EngineCapabilityMissing,
    EngineStartFailed,
    EngineProcessCrashed,
    ResourceInsufficient,
    ModelMissing,
    ModelCorrupt,
    WorkflowInvalid,
    WorkflowNodeUnsupported,
    TaskCancelTimeout,
    MediaExportFailed,
    StorageDiskFull,
    DbMigrationFailed,
    AppInternal,
}

impl ErrorCode {
    /// 对应错误码的稳定字符串，便于日志与诊断包解析
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::AppInvalidArgument => "APP_INVALID_ARGUMENT",
            ErrorCode::AppPermissionDenied => "APP_PERMISSION_DENIED",
            ErrorCode::AppPathOutsideScope => "APP_PATH_OUTSIDE_SCOPE",
            ErrorCode::EngineNotFound => "ENGINE_NOT_FOUND",
            ErrorCode::EngineVersionUnsupported => "ENGINE_VERSION_UNSUPPORTED",
            ErrorCode::EngineCapabilityMissing => "ENGINE_CAPABILITY_MISSING",
            ErrorCode::EngineStartFailed => "ENGINE_START_FAILED",
            ErrorCode::EngineProcessCrashed => "ENGINE_PROCESS_CRASHED",
            ErrorCode::ResourceInsufficient => "RESOURCE_INSUFFICIENT",
            ErrorCode::ModelMissing => "MODEL_MISSING",
            ErrorCode::ModelCorrupt => "MODEL_CORRUPT",
            ErrorCode::WorkflowInvalid => "WORKFLOW_INVALID",
            ErrorCode::WorkflowNodeUnsupported => "WORKFLOW_NODE_UNSUPPORTED",
            ErrorCode::TaskCancelTimeout => "TASK_CANCEL_TIMEOUT",
            ErrorCode::MediaExportFailed => "MEDIA_EXPORT_FAILED",
            ErrorCode::StorageDiskFull => "STORAGE_DISK_FULL",
            ErrorCode::DbMigrationFailed => "DB_MIGRATION_FAILED",
            ErrorCode::AppInternal => "APP_INTERNAL",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 前端据此决定展示的恢复入口
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorAction {
    OpenSettings,
    OpenEngineSettings,
    ViewLogs,
    Retry,
    RelocatePath,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<ErrorAction>,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
            retryable: false,
            action: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn retryable(mut self) -> Self {
        self.retryable = true;
        self
    }

    pub fn with_action(mut self, action: ErrorAction) -> Self {
        self.action = Some(action);
        self
    }

    pub fn internal(detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::AppInternal, "发生未分类的内部错误，请查看日志或导出诊断包。")
            .with_detail(detail)
            .with_action(ErrorAction::ViewLogs)
    }

    /// 数据层错误的统一出口：保留底层 detail，前端只看到可读说明
    pub fn database(message: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::AppInternal, message)
            .with_detail(detail)
            .with_action(ErrorAction::ViewLogs)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_code_serializes_as_screaming_snake_case() {
        let json = serde_json::to_string(&ErrorCode::AppPathOutsideScope).unwrap();
        assert_eq!(json, "\"APP_PATH_OUTSIDE_SCOPE\"");
    }

    #[test]
    fn app_error_omits_empty_fields() {
        let err = AppError::new(ErrorCode::EngineNotFound, "未检测到 Tela。");
        let value = serde_json::to_value(&err).unwrap();
        assert!(value.get("detail").is_none());
        assert!(value.get("action").is_none());
        assert_eq!(value["retryable"], false);
    }

    #[test]
    fn action_serializes_snake_case() {
        let err = AppError::internal("boom").with_action(ErrorAction::RelocatePath);
        let value = serde_json::to_value(&err).unwrap();
        assert_eq!(value["action"], "relocate_path");
        assert_eq!(value["code"], "APP_INTERNAL");
    }
}
