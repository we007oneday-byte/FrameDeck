use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::commands::envelope::{ensure_request_id, ApiResult};
use crate::services::logs::{self, LogFileInfo, LogTail};

/// 读取最新日志文件尾部。`lines` 缺省 400，上限 2000。
#[tauri::command]
pub fn read_recent_logs(
    app: AppHandle,
    lines: Option<usize>,
    request_id: Option<String>,
) -> ApiResult<LogTail> {
    let request_id = ensure_request_id(request_id);
    ApiResult::from_result(request_id, read(&app, lines.unwrap_or(400)))
}

/// 列出滚动日志文件（用于诊断页选择文件）
#[tauri::command]
pub fn list_log_files(app: AppHandle, request_id: Option<String>) -> ApiResult<Vec<LogFileInfo>> {
    let request_id = ensure_request_id(request_id);
    ApiResult::from_result(request_id, write_dir(&app).and_then(|dir| logs::list_files(&dir)))
}

fn write_dir(app: &AppHandle) -> Result<PathBuf, crate::errors::AppError> {
    app.path()
        .app_log_dir()
        .map_err(|e| crate::errors::AppError::internal(format!("无法解析日志目录：{e}")))
}

fn read(app: &AppHandle, lines: usize) -> Result<LogTail, crate::errors::AppError> {
    let dir = write_dir(app)?;
    logs::read_tail(&dir, lines)
}
