use tauri::State;

use crate::app::state::AppState;
use crate::commands::envelope::{ensure_request_id, ApiResult};
use crate::services::settings::{self, AppSettings};

#[tauri::command]
pub fn get_app_settings(
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> ApiResult<AppSettings> {
    let request_id = ensure_request_id(request_id);
    ApiResult::from_result(
        request_id,
        settings::load(state.db(), state.db_path()),
    )
}

/// 保存或清除引擎路径。`path = null` 表示清除配置。
///
/// 校验（存在性、是否文件、是否为 tela.exe）全部在 Rust 侧完成，
/// 前端只负责把错误映射成可读提示。
#[tauri::command]
pub fn set_engine_path(
    state: State<'_, AppState>,
    path: Option<String>,
    request_id: Option<String>,
) -> ApiResult<AppSettings> {
    let request_id = ensure_request_id(request_id);
    ApiResult::from_result(
        request_id,
        settings::save_engine_path(state.db(), state.db_path(), path),
    )
}
