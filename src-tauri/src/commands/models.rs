//! 模型服务命令层：参数校验与上下文组装，业务在 `services::models`。
//!
//! 安装只接受清单条目 id；社区检索/详情只读，不写本地目录。
//! 网络调用是阻塞的（curl 子进程），统一放到 `spawn_blocking`，避免堵住 IPC 线程。

use std::path::PathBuf;

use tauri::{AppHandle, Manager, State};

use crate::app::state::AppState;
use crate::commands::envelope::{ensure_request_id, ApiResult};
use crate::domain::catalog::CatalogStatus;
use crate::domain::model::{ModelDetail, ModelDownloadJob, ModelSearchResult, ModelSettings};
use crate::errors::{AppError, ErrorAction, ErrorCode};
use crate::services::models::download::InstallRequest;
use crate::services::models::{self, catalog};
use crate::services::settings;

/// 模型默认根目录：`<应用本地数据目录>/models`，内部结构与 `TELA_MODELS` 一致。
fn default_model_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    let base = app
        .path()
        .app_local_data_dir()
        .map_err(|e| AppError::internal(format!("无法获取应用数据目录：{e}")))?;
    Ok(base.join(models::MODELS_DIR_NAME))
}

fn resolved_root(app: &AppHandle, state: &AppState) -> Result<PathBuf, AppError> {
    let default_dir = default_model_dir(app)?;
    let (root, _) = settings::resolved_model_dir(state.db(), &default_dir)?;
    Ok(root)
}

/// 模型库：官方清单 + 本机文件探测（含解码器依赖是否齐全）。
#[tauri::command]
pub fn get_model_library(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> ApiResult<CatalogStatus> {
    let request_id = ensure_request_id(request_id);
    let result = resolved_root(&app, &state).and_then(|root| models::library_status(&root));
    ApiResult::from_result(request_id, result)
}

/// 安装清单条目。一次可以选多条（例如生成模型 + 视频 VAE + 音频 VAE + 文本编码器）。
#[tauri::command]
pub fn install_model_items(
    app: AppHandle,
    state: State<'_, AppState>,
    item_ids: Vec<String>,
    label: Option<String>,
    request_id: Option<String>,
) -> ApiResult<ModelDownloadJob> {
    let request_id = ensure_request_id(request_id);

    let result = (|| -> Result<ModelDownloadJob, AppError> {
        if item_ids.is_empty() {
            return Err(AppError::new(
                ErrorCode::AppInvalidArgument,
                "请选择至少一个模型条目。",
            ));
        }

        let catalog = catalog::load()?;
        let root = resolved_root(&app, &state)?;
        let files = catalog::download_plan(&catalog, &item_ids, &root)?;

        let curl = state.curl()?.clone();
        let (hf_endpoint, _) = settings::resolved_hf_endpoint(state.db())?;
        let token = settings::hf_token(state.db())?;

        let label = label.unwrap_or_else(|| {
            item_ids
                .iter()
                .filter_map(|id| catalog.items.iter().find(|item| &item.id == id))
                .map(|item| item.label.clone())
                .collect::<Vec<_>>()
                .join(" + ")
        });

        let total: u64 = files.iter().filter_map(|f| f.size_bytes).sum();
        tracing::info!(
            items = ?item_ids,
            files = files.len(),
            bytes = total,
            "开始安装模型"
        );

        state.downloads().start(
            app.clone(),
            curl,
            InstallRequest {
                item_ids,
                label,
                files,
                root,
                hf_endpoint,
                token,
            },
        )
    })();

    ApiResult::from_result(request_id, result)
}

/// 取消安装任务。任务已结束或不存在时返回 false。
#[tauri::command]
pub fn cancel_model_install(
    state: State<'_, AppState>,
    job_id: String,
    request_id: Option<String>,
) -> ApiResult<bool> {
    let request_id = ensure_request_id(request_id);
    let cancelled = state.downloads().cancel(&job_id);
    if cancelled {
        tracing::info!(job_id = %job_id, "已请求取消模型安装");
    }
    ApiResult::ok(request_id, cancelled)
}

/// 当前进程内的安装任务快照（含已完成/失败的历史）。
#[tauri::command]
pub fn list_model_jobs(
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> ApiResult<Vec<ModelDownloadJob>> {
    let request_id = ensure_request_id(request_id);
    ApiResult::ok(request_id, state.downloads().snapshots())
}

/// 社区检索（HuggingFace 镜像 / 魔搭）。只读，不提供安装。
#[tauri::command]
pub async fn search_community_models(
    state: State<'_, AppState>,
    source: String,
    query: String,
    limit: Option<u32>,
    request_id: Option<String>,
) -> Result<ApiResult<ModelSearchResult>, AppError> {
    let request_id = ensure_request_id(request_id);

    let prepared = (|| -> Result<_, AppError> {
        let curl = state.curl()?.clone();
        let (endpoint, _) = settings::resolved_hf_endpoint(state.db())?;
        let hf_token = settings::hf_token(state.db())?;
        let ms_token = settings::modelscope_token(state.db())?;
        let source = models::parse_source(&source)?;
        Ok((curl, endpoint, hf_token, ms_token, source))
    })();

    let (curl, endpoint, hf_token, ms_token, source) = match prepared {
        Ok(values) => values,
        Err(error) => return Ok(ApiResult::fail(request_id, error)),
    };

    let limit = limit.unwrap_or(20) as usize;
    let result = tauri::async_runtime::spawn_blocking(move || {
        models::search(
            &curl,
            &endpoint,
            hf_token.as_deref(),
            ms_token.as_deref(),
            source,
            &query,
            limit,
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("检索线程异常：{e}")))?;

    Ok(ApiResult::from_result(request_id, result))
}

/// 社区详情（只读）。
#[tauri::command]
pub async fn get_community_model_detail(
    state: State<'_, AppState>,
    source: String,
    repo_id: String,
    request_id: Option<String>,
) -> Result<ApiResult<ModelDetail>, AppError> {
    let request_id = ensure_request_id(request_id);

    let prepared = (|| -> Result<_, AppError> {
        let curl = state.curl()?.clone();
        let (endpoint, _) = settings::resolved_hf_endpoint(state.db())?;
        let hf_token = settings::hf_token(state.db())?;
        let ms_token = settings::modelscope_token(state.db())?;
        let source = models::parse_source(&source)?;
        Ok((curl, endpoint, hf_token, ms_token, source))
    })();

    let (curl, endpoint, hf_token, ms_token, source) = match prepared {
        Ok(values) => values,
        Err(error) => return Ok(ApiResult::fail(request_id, error)),
    };

    let result = tauri::async_runtime::spawn_blocking(move || {
        models::detail(
            &curl,
            &endpoint,
            hf_token.as_deref(),
            ms_token.as_deref(),
            source,
            &repo_id,
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("详情线程异常：{e}")))?;

    Ok(ApiResult::from_result(request_id, result))
}

/// 模型相关设置（目录、端点、Token 是否已配置）。
#[tauri::command]
pub fn get_model_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> ApiResult<ModelSettings> {
    let request_id = ensure_request_id(request_id);
    let result = default_model_dir(&app).and_then(|dir| settings::load_models(state.db(), &dir));
    ApiResult::from_result(request_id, result)
}

/// 保存或恢复默认模型目录（`path = null` 表示恢复默认）。
#[tauri::command]
pub fn set_model_dir(
    app: AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
    request_id: Option<String>,
) -> ApiResult<ModelSettings> {
    let request_id = ensure_request_id(request_id);
    let result =
        default_model_dir(&app).and_then(|dir| settings::save_model_dir(state.db(), &dir, path));
    ApiResult::from_result(request_id, result)
}

/// 保存或恢复默认 HuggingFace 端点（`endpoint = null` 表示恢复镜像默认值）。
#[tauri::command]
pub fn set_model_hf_endpoint(
    app: AppHandle,
    state: State<'_, AppState>,
    endpoint: Option<String>,
    request_id: Option<String>,
) -> ApiResult<ModelSettings> {
    let request_id = ensure_request_id(request_id);
    let result = default_model_dir(&app)
        .and_then(|dir| settings::save_hf_endpoint(state.db(), &dir, endpoint));
    ApiResult::from_result(request_id, result)
}

/// 保存或清除 Token（`token = null` 或空串表示清除）。
#[tauri::command]
pub fn set_model_token(
    app: AppHandle,
    state: State<'_, AppState>,
    source: String,
    token: Option<String>,
    request_id: Option<String>,
) -> ApiResult<ModelSettings> {
    let request_id = ensure_request_id(request_id);
    let result = (|| -> Result<ModelSettings, AppError> {
        let source = models::parse_source(&source)?;
        let dir = default_model_dir(&app)?;
        settings::save_token(state.db(), &dir, source, token)
    })();
    ApiResult::from_result(request_id, result)
}

/// 保存代理策略（`mode`：auto / off / manual；manual 需同时给 `url`）。
#[tauri::command]
pub fn set_model_proxy(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: String,
    url: Option<String>,
    request_id: Option<String>,
) -> ApiResult<ModelSettings> {
    let request_id = ensure_request_id(request_id);
    let result =
        default_model_dir(&app).and_then(|dir| settings::save_proxy(state.db(), &dir, &mode, url));
    ApiResult::from_result(request_id, result)
}

/// 弹出原生目录选择框。取消时返回 null。
#[tauri::command]
pub async fn pick_model_dir(
    request_id: Option<String>,
) -> Result<ApiResult<Option<String>>, AppError> {
    let request_id = ensure_request_id(request_id);

    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择模型存储目录")
            .pick_folder()
    })
    .await
    .map_err(|e| AppError::internal(format!("目录选择框线程异常：{e}")))?;

    let Some(path) = picked else {
        return Ok(ApiResult::ok(request_id, None));
    };

    Ok(ApiResult::ok(request_id, Some(path.display().to_string())))
}

/// 在资源管理器中打开模型目录；`subdir` 可选（如 `vae` / `diffusion_models`）。
#[tauri::command]
pub fn reveal_model_dir(
    app: AppHandle,
    state: State<'_, AppState>,
    subdir: Option<String>,
    request_id: Option<String>,
) -> ApiResult<String> {
    let request_id = ensure_request_id(request_id);

    let result = (|| -> Result<String, AppError> {
        let root = resolved_root(&app, &state)?;
        let target = match subdir.as_deref() {
            Some(sub) => {
                let allowed = ["diffusion_models", "text_encoders", "vae", "loras", "plato_keys", "refmods"];
                if !allowed.contains(&sub) {
                    return Err(AppError::new(
                        ErrorCode::AppInvalidArgument,
                        format!("不支持的子目录：{sub}。"),
                    )
                    .with_action(ErrorAction::RelocatePath));
                }
                root.join(sub)
            }
            None => root.clone(),
        };

        if !target.exists() {
            return Err(AppError::new(
                ErrorCode::ModelMissing,
                "该目录还不存在：还没有安装过模型。",
            )
            .with_action(ErrorAction::RelocatePath));
        }

        std::process::Command::new("explorer.exe")
            .arg(target.display().to_string())
            .spawn()
            .map_err(|e| AppError::internal(format!("无法打开资源管理器：{e}")))?;

        Ok(target.display().to_string())
    })();

    ApiResult::from_result(request_id, result)
}
