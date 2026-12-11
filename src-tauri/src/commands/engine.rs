use tauri::{AppHandle, State};

use crate::app::state::AppState;
use crate::commands::envelope::{ensure_request_id, ApiResult};
use crate::domain::engine::{EngineBinarySelection, EngineDiscoveryResult};
use crate::errors::AppError;
use crate::services::{engine, settings};

/// 引擎发现：返回候选路径、选中项与安装引导。
///
/// 候选顺序：设置表登记路径 → 应用托管目录 → 系统 PATH → 常见安装位置。
/// 只做存在性探测，不执行未完成契约测试的二进制。
#[tauri::command]
pub fn discover_engine(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> ApiResult<EngineDiscoveryResult> {
    let request_id = ensure_request_id(request_id);
    ApiResult::ok(request_id, engine::discover(&app, state.db()))
}

/// 弹出系统原生文件选择框，由 Rust 侧完成选择与校验。
///
/// 前端只拿到结果，不获得任意文件系统访问权限（FD-BE-001 第 12 章）。
/// 用户取消时返回 `data = null`，不是错误。
#[tauri::command]
pub async fn pick_engine_binary(
    request_id: Option<String>,
) -> Result<ApiResult<Option<EngineBinarySelection>>, AppError> {
    let request_id = ensure_request_id(request_id);

    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择 Tela 引擎（tela.exe）")
            .add_filter("Tela 可执行文件", &["exe"])
            .pick_file()
    })
    .await
    .map_err(|e| AppError::internal(format!("文件选择框线程异常：{e}")))?;

    let Some(path) = picked else {
        tracing::debug!(request_id = %request_id, "用户取消了引擎文件选择");
        return Ok(ApiResult::ok(request_id, None));
    };

    // 选中即校验：不允许把非 tela.exe 写进设置
    let raw = path.display().to_string();
    match settings::validate_engine_path(&raw) {
        Ok(validated) => {
            let size = std::fs::metadata(&validated).ok().map(|m| m.len());
            Ok(ApiResult::ok(
                request_id,
                Some(EngineBinarySelection {
                    path: validated.display().to_string(),
                    size_bytes: size,
                }),
            ))
        }
        Err(error) => {
            tracing::warn!(path = %raw, code = %error.code, "引擎文件校验未通过");
            Ok(ApiResult::fail(request_id, error))
        }
    }
}
