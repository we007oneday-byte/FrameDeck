use tauri::{AppHandle, State};

use crate::app::state::AppState;
use crate::commands::envelope::{ensure_request_id, ApiResult};
use crate::domain::app_info::AppInfo;
use crate::domain::environment::EnvironmentReport;
use crate::domain::health::HealthReport;
use crate::services::environment;

/// 连通性健康检查：S1 阶段前后端唯一必须打通的命令
#[tauri::command]
pub fn health(
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> ApiResult<HealthReport> {
    let request_id = ensure_request_id(request_id);
    let report = HealthReport {
        status: "ok".to_string(),
        app_name: "FrameDeck".to_string(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        schema_version: state.schema_version(),
        uptime_ms: state.uptime_ms(),
        // 引擎尚未接入，必须显式表达为 false，不允许伪造成已连接
        engine_connected: false,
    };
    tracing::debug!(request_id = %request_id, "health 命令返回");
    ApiResult::ok(request_id, report)
}

#[tauri::command]
pub fn get_app_info(
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> ApiResult<AppInfo> {
    let request_id = ensure_request_id(request_id);
    ApiResult::ok(request_id, AppInfo::current(state.schema_version()))
}

#[tauri::command]
pub fn get_environment_report(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> ApiResult<EnvironmentReport> {
    let request_id = ensure_request_id(request_id);
    let result = environment::collect(&app, state.db());
    if let Err(error) = &result {
        tracing::warn!(request_id = %request_id, code = %error.code, "环境预检失败");
    }
    ApiResult::from_result(request_id, result)
}
