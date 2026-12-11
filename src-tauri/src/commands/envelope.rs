use serde::Serialize;

use crate::errors::AppError;

/// 契约版本：与前端 `IPC_SCHEMA_VERSION` 必须一致。
/// 任何破坏性字段变更都必须同时提升两侧版本号。
pub const IPC_SCHEMA_VERSION: u32 = 1;

/// 统一返回信封（FD-IC-001 2.1）。
///
/// `Err` 分支不通过 Tauri 的 `Result` 返回，避免前端收到裸字符串；
/// 一律走本结构，保证前端只需处理一种形状。
#[derive(Debug, Serialize)]
pub struct ApiResult<T> {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<AppError>,
    pub request_id: String,
    pub schema_version: u32,
}

impl<T> ApiResult<T> {
    pub fn ok(request_id: impl Into<String>, data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
            request_id: request_id.into(),
            schema_version: IPC_SCHEMA_VERSION,
        }
    }

    pub fn fail(request_id: impl Into<String>, error: AppError) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(error),
            request_id: request_id.into(),
            schema_version: IPC_SCHEMA_VERSION,
        }
    }

    /// 命令内部统一用 `Result<T, AppError>`，在此一次性转成信封
    pub fn from_result(request_id: impl Into<String>, result: Result<T, AppError>) -> Self {
        let request_id = request_id.into();
        match result {
            Ok(data) => ApiResult::ok(request_id, data),
            Err(error) => ApiResult::fail(request_id, error),
        }
    }
}

/// 前端未传 request_id 时兜底生成，保证日志可串联
pub fn ensure_request_id(request_id: Option<String>) -> String {
    match request_id {
        Some(id) if !id.trim().is_empty() => id,
        _ => uuid::Uuid::new_v4().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::{AppError, ErrorCode};

    #[test]
    fn success_envelope_has_data_and_no_error() {
        let result = ApiResult::ok("req-1", 42);
        let value = serde_json::to_value(&result).unwrap();
        assert_eq!(value["ok"], true);
        assert_eq!(value["data"], 42);
        assert_eq!(value["schema_version"], IPC_SCHEMA_VERSION);
        assert!(value.get("error").is_none());
    }

    #[test]
    fn failure_envelope_carries_error_code() {
        let err = AppError::new(ErrorCode::EngineNotFound, "未检测到 Tela。");
        let result: ApiResult<u8> = ApiResult::fail("req-2", err);
        let value = serde_json::to_value(&result).unwrap();
        assert_eq!(value["ok"], false);
        assert_eq!(value["error"]["code"], "ENGINE_NOT_FOUND");
        assert!(value.get("data").is_none());
    }
}
