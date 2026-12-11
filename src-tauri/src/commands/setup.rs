//! 首次引导命令层（薄层）：只做参数校验、线程调度与信封包装。
//!
//! 所有阻塞操作（doctor、解压、/health 轮询）都放进 `spawn_blocking`，
//! 避免 Tauri 主线程被卡住导致窗口无响应。
//! 异步命令统一返回 `Result<ApiResult<T>, AppError>`：Tauri 对带借用入参的
//! async command 有此约束，前端仍只看到统一信封。

use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::app::state::AppState;
use crate::commands::envelope::{ensure_request_id, ApiResult};
use crate::domain::setup::{
    DirectoryInspection, PreflightReport, SetupConfig, SetupDirectories, SetupSaveResult,
    SetupSummary, TelaHealth, TelaProbe, TelaRelease,
};
use crate::errors::{AppError, ErrorCode};
use crate::services::setup::{self, InstallRequest};

#[derive(Debug, Clone, serde::Serialize)]
pub struct SetupBootstrap {
    pub preflight: PreflightReport,
    pub config: SetupConfig,
    pub defaults: SetupDirectories,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDirsPayload {
    pub directories: SetupDirectories,
    #[serde(default)]
    pub allow_system_drive: bool,
}

fn join_error(error: impl std::fmt::Display, label: &str) -> AppError {
    AppError::internal(format!("{label}线程异常：{error}"))
}

#[tauri::command]
pub async fn get_setup_bootstrap(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> Result<ApiResult<SetupBootstrap>, AppError> {
    let request_id = ensure_request_id(request_id);
    let app_handle = app.clone();
    let db = state.db_handle();

    let result = tauri::async_runtime::spawn_blocking(move || {
        let preflight = setup::preflight(&app_handle, &db)?;
        let defaults = setup::default_directories(&preflight);
        let config = setup::load_config(&db)?;
        Ok::<_, AppError>(SetupBootstrap {
            preflight,
            config,
            defaults,
        })
    })
    .await
    .map_err(|error| join_error(error, "预检任务"))?;

    Ok(ApiResult::from_result(request_id, result))
}

/// 弹出 Windows 原生目录选择器；取消返回 null，不是错误。
#[tauri::command]
pub async fn pick_setup_directory(
    title: Option<String>,
    initial: Option<String>,
    request_id: Option<String>,
) -> Result<ApiResult<Option<String>>, AppError> {
    let request_id = ensure_request_id(request_id);
    let title = title.unwrap_or_else(|| "选择目录".to_string());
    let initial = initial.filter(|value| !value.trim().is_empty());

    let picked = tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = rfd::FileDialog::new().set_title(&title);
        if let Some(initial) = initial {
            let path = PathBuf::from(initial);
            if path.is_dir() {
                dialog = dialog.set_directory(path);
            }
        }
        dialog.pick_folder()
    })
    .await
    .map_err(|error| join_error(error, "目录选择"))?;

    Ok(ApiResult::ok(
        request_id,
        picked.map(|path| path.display().to_string()),
    ))
}

#[tauri::command]
pub async fn inspect_setup_directory(
    path: String,
    request_id: Option<String>,
) -> Result<ApiResult<DirectoryInspection>, AppError> {
    let request_id = ensure_request_id(request_id);
    Ok(ApiResult::from_result(request_id, setup::inspect_directory(&path)))
}

#[tauri::command]
pub async fn save_setup_directories(
    state: State<'_, AppState>,
    payload: SaveDirsPayload,
    request_id: Option<String>,
) -> Result<ApiResult<SetupSaveResult>, AppError> {
    let request_id = ensure_request_id(request_id);
    let db = state.db_handle();
    let result = tauri::async_runtime::spawn_blocking(move || {
        setup::save_directories(&db, &payload.directories, payload.allow_system_drive)
    })
    .await
    .map_err(|error| join_error(error, "保存目录"))?;

    Ok(ApiResult::from_result(request_id, result))
}

#[tauri::command]
pub async fn resolve_tela_release(
    force_variant: Option<String>,
    request_id: Option<String>,
) -> Result<ApiResult<TelaRelease>, AppError> {
    let request_id = ensure_request_id(request_id);
    let result = tauri::async_runtime::spawn_blocking(move || {
        setup::resolve_release(force_variant.as_deref())
    })
    .await
    .map_err(|error| join_error(error, "解析发布包"))?;

    Ok(ApiResult::from_result(request_id, result))
}

#[tauri::command]
pub async fn start_tela_install(
    app: AppHandle,
    state: State<'_, AppState>,
    install_dir: String,
    force_variant: Option<String>,
    allow_system_drive: bool,
    acknowledge_unsupported: bool,
    request_id: Option<String>,
) -> Result<ApiResult<String>, AppError> {
    let request_id = ensure_request_id(request_id);
    let result = setup::start_install(
        app,
        state.db_handle(),
        InstallRequest {
            install_dir,
            force_variant,
            allow_system_drive,
            acknowledge_unsupported,
        },
    );

    Ok(ApiResult::from_result(request_id, result))
}

#[tauri::command]
pub fn cancel_tela_install(request_id: Option<String>) -> ApiResult<bool> {
    let request_id = ensure_request_id(request_id);
    ApiResult::ok(request_id, setup::cancel_install())
}

/// 用户手动从官方 Releases 下载 ZIP 后的本地安装入口。
#[tauri::command]
pub async fn pick_and_install_tela_archive(
    state: State<'_, AppState>,
    install_dir: String,
    allow_system_drive: bool,
    request_id: Option<String>,
) -> Result<ApiResult<Option<TelaProbe>>, AppError> {
    let request_id = ensure_request_id(request_id);

    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择已下载的 Tela 官方 ZIP 安装包")
            .add_filter("Tela 官方安装包", &["zip"])
            .pick_file()
    })
    .await
    .map_err(|error| join_error(error, "文件选择"))?;

    let Some(archive) = picked else {
        return Ok(ApiResult::ok(request_id, None));
    };

    let db = state.db_handle();
    let result = tauri::async_runtime::spawn_blocking(move || {
        setup::install_from_archive(&db, &archive, &install_dir, allow_system_drive)
    })
    .await
    .map_err(|error| join_error(error, "本地安装包部署"))?;

    Ok(match result {
        Ok(probe) => ApiResult::ok(request_id, Some(probe)),
        Err(error) => ApiResult::fail(request_id, error),
    })
}

/// 「我已经安装 Tela」：自动扫描 PATH 与常见位置并探测。
#[tauri::command]
pub async fn detect_installed_tela(
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> Result<ApiResult<Option<TelaProbe>>, AppError> {
    let request_id = ensure_request_id(request_id);
    let db = state.db_handle();

    let result = tauri::async_runtime::spawn_blocking(move || {
        for candidate in setup::discover_installed() {
            if let Ok(probe) = setup::probe_tela(&candidate, "system-path") {
                setup::register_tela(&db, &probe, "system-path")?;
                return Ok::<_, AppError>(Some(probe));
            }
        }
        Ok::<_, AppError>(None)
    })
    .await
    .map_err(|error| join_error(error, "Tela 自动探测"))?;

    Ok(ApiResult::from_result(request_id, result))
}

/// 用文件选择器定位 tela.exe，探测成功后立即登记。
#[tauri::command]
pub async fn pick_and_register_tela(
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> Result<ApiResult<Option<TelaProbe>>, AppError> {
    let request_id = ensure_request_id(request_id);

    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("定位已安装的 Tela（tela.exe）")
            .add_filter("Tela 可执行文件", &["exe"])
            .pick_file()
    })
    .await
    .map_err(|error| join_error(error, "文件选择"))?;

    let Some(exe) = picked else {
        return Ok(ApiResult::ok(request_id, None));
    };

    let db = state.db_handle();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let probe = setup::probe_tela(&exe, "located")?;
        setup::register_tela(&db, &probe, "located")?;
        Ok::<_, AppError>(probe)
    })
    .await
    .map_err(|error| join_error(error, "Tela 探测"))?;

    Ok(match result {
        Ok(probe) => ApiResult::ok(request_id, Some(probe)),
        Err(error) => ApiResult::fail(request_id, error),
    })
}

#[tauri::command]
pub async fn get_setup_config(
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> Result<ApiResult<SetupConfig>, AppError> {
    let request_id = ensure_request_id(request_id);
    Ok(ApiResult::from_result(request_id, setup::load_config(state.db())))
}

#[tauri::command]
pub async fn get_tela_health(
    state: State<'_, AppState>,
    port: Option<u16>,
    request_id: Option<String>,
) -> Result<ApiResult<TelaHealth>, AppError> {
    let request_id = ensure_request_id(request_id);
    let db = state.db_handle();
    let result = tauri::async_runtime::spawn_blocking(move || setup::health(&db, port))
        .await
        .map_err(|error| join_error(error, "健康检查"))?;
    Ok(ApiResult::ok(request_id, result))
}

#[tauri::command]
pub async fn start_tela_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
    port: Option<u16>,
    request_id: Option<String>,
) -> Result<ApiResult<TelaHealth>, AppError> {
    let request_id = ensure_request_id(request_id);
    let db = state.db_handle();
    let result = tauri::async_runtime::spawn_blocking(move || setup::ensure_runtime(&app, &db, port))
        .await
        .map_err(|error| join_error(error, "启动运行时"))?;

    Ok(match result {
        Ok(health) => ApiResult::ok(request_id, health),
        Err(error) => ApiResult::fail(request_id, error),
    })
}

#[tauri::command]
pub fn stop_tela_runtime(request_id: Option<String>) -> ApiResult<bool> {
    let request_id = ensure_request_id(request_id);
    ApiResult::ok(request_id, setup::stop_runtime())
}

#[tauri::command]
pub async fn get_setup_summary(
    app: AppHandle,
    state: State<'_, AppState>,
    port: Option<u16>,
    request_id: Option<String>,
) -> Result<ApiResult<SetupSummary>, AppError> {
    let request_id = ensure_request_id(request_id);
    let db = state.db_handle();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let preflight = setup::preflight(&app, &db)?;
        let health = setup::health(&db, port);
        let config = setup::load_config(&db)?;
        Ok::<_, AppError>(setup::summarize(&db, &preflight, &health, &config))
    })
    .await
    .map_err(|error| join_error(error, "能力摘要"))?;

    Ok(ApiResult::from_result(request_id, result))
}

#[tauri::command]
pub async fn complete_setup(
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> Result<ApiResult<SetupConfig>, AppError> {
    let request_id = ensure_request_id(request_id);
    let db = state.db_handle();
    let result = tauri::async_runtime::spawn_blocking(move || setup::complete_setup(&db))
        .await
        .map_err(|error| join_error(error, "保存完成状态"))?;
    Ok(ApiResult::from_result(request_id, result))
}

#[tauri::command]
pub async fn reset_setup(
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> Result<ApiResult<SetupConfig>, AppError> {
    let request_id = ensure_request_id(request_id);
    let db = state.db_handle();
    let result = tauri::async_runtime::spawn_blocking(move || setup::reset_setup(&db))
        .await
        .map_err(|error| join_error(error, "重置引导"))?;
    Ok(ApiResult::from_result(request_id, result))
}

/// 在资源管理器中打开目录（用于第三步「打开目录」）。
#[tauri::command]
pub async fn open_setup_directory(
    path: String,
    request_id: Option<String>,
) -> Result<ApiResult<bool>, AppError> {
    let request_id = ensure_request_id(request_id);
    let target = PathBuf::from(path.trim());
    if !target.is_dir() {
        return Ok(ApiResult::fail(
            request_id,
            AppError::new(ErrorCode::AppInvalidArgument, "目录不存在，无法打开。"),
        ));
    }

    let result = tauri::async_runtime::spawn_blocking(move || {
        crate::adapters::common::hidden_command("explorer.exe")
            .arg(&target)
            .spawn()
            .map(|_| true)
            .map_err(|error| AppError::internal(format!("无法打开资源管理器：{error}")))
    })
    .await
    .map_err(|error| join_error(error, "打开目录"))?;

    Ok(ApiResult::from_result(request_id, result))
}

/// 只允许打开 Tela 官方 GitHub 页面，避免把任意 URL 变成系统级执行入口。
#[tauri::command]
pub fn open_official_url(url: String, request_id: Option<String>) -> ApiResult<bool> {
    let request_id = ensure_request_id(request_id);
    let allowed = [
        "https://github.com/sfumato-ai/tela",
        "https://raw.githubusercontent.com/sfumato-ai/tela/",
    ];
    if !allowed.iter().any(|prefix| url.starts_with(prefix)) {
        return ApiResult::fail(
            request_id,
            AppError::new(
                ErrorCode::AppInvalidArgument,
                "只允许打开 Tela 官方 GitHub 地址。",
            ),
        );
    }

    match crate::adapters::common::hidden_command("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", &url])
        .spawn()
    {
        Ok(_) => ApiResult::ok(request_id, true),
        Err(error) => ApiResult::fail(
            request_id,
            AppError::internal(format!("无法调用系统浏览器：{error}")),
        ),
    }
}

/// 供前端构造「豆包工作协助部署」指令：只引用官方仓库与脚本，不含第三方源。
#[tauri::command]
pub fn get_tela_deploy_brief(
    install_dir: Option<String>,
    request_id: Option<String>,
) -> ApiResult<String> {
    let request_id = ensure_request_id(request_id);
    let install_dir = install_dir
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "D:\\Tela".to_string());

    let brief = format!(
        "请在这台 Windows 电脑上协助部署 Tela 推理引擎，并把结果逐项回报。\n\
         1. 只使用官方来源：https://github.com/sfumato-ai/tela （README：https://github.com/sfumato-ai/tela/blob/main/README.md）。\n\
         2. 安装目录固定为：{install_dir}。执行官方 install.ps1 时必须显式设置环境变量 TELA_INSTALL_DIR 为该目录，避免落到 %LOCALAPPDATA%\\tela。\n\
         3. 依据 nvidia-smi 报告的 CUDA Version 选择发布包：>=13.0 用 cu134，其余用 cu128；检测不到时按官方回退 cu128 并说明。\n\
         4. 安装完成后运行：tela --help、tela doctor --json，并回报真实输出。\n\
         5. 启动服务：tela serve --models <模型目录> --listen 127.0.0.1:18765，并请求 GET /health 与 GET /v1/models。\n\
         6. 如果没有权限直接操作本机，请给出逐步人工命令，不要声称已经安装完成。\n\
         7. 不得从任何非官方地址下载安装包，不得未经确认下载模型权重。"
    );

    ApiResult::ok(request_id, brief)
}
