use std::path::PathBuf;
use std::sync::Arc;

use tauri::Manager;

use crate::adapters::database::Database;
use crate::app::state::AppState;

/// 装配 Tauri 应用：日志、数据库、全局状态、命令注册。
///
/// 数据库在 setup 阶段初始化：迁移失败会阻止应用继续启动，
/// 避免带着不完整 schema 进入业务逻辑。
pub fn build() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .setup(|app| {
            // 日志初始化需要日志目录，因此放到 setup：此前不得产生业务日志
            let log_dir = app.path().app_log_dir().ok();
            crate::logging::init(log_dir);

            let data_dir = app.path().app_data_dir()?;
            let db_path: PathBuf = data_dir.join("framedeck.db");

            tracing::info!(path = %db_path.display(), "初始化本地数据库");
            let database = Database::open(&db_path)?;
            let db_path_display = db_path.display().to_string();

            app.manage(AppState::new(Arc::new(database), db_path_display));

            let state = app.state::<AppState>();
            // 代理策略要在任何网络请求之前生效（模型站点直连在国内网络下会直接超时）
            if let Err(error) = crate::services::settings::apply_proxy_setting(state.db()) {
                tracing::warn!(code = ?error.code, "读取模型下载代理配置失败，按自动探测处理");
            }
            tracing::info!(
                app = "FrameDeck",
                version = env!("CARGO_PKG_VERSION"),
                schema_version = state.schema_version(),
                started_at = %state.started_at_utc(),
                "应用启动完成"
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            crate::commands::app::health,
            crate::commands::app::get_app_info,
            crate::commands::app::get_environment_report,
            crate::commands::engine::discover_engine,
            crate::commands::engine::pick_engine_binary,
            crate::commands::settings::get_app_settings,
            crate::commands::settings::set_engine_path,
            crate::commands::logs::read_recent_logs,
            crate::commands::logs::list_log_files,
            crate::commands::models::get_model_library,
            crate::commands::models::install_model_items,
            crate::commands::models::cancel_model_install,
            crate::commands::models::list_model_jobs,
            crate::commands::models::search_community_models,
            crate::commands::models::get_community_model_detail,
            crate::commands::models::get_model_settings,
            crate::commands::models::set_model_dir,
            crate::commands::models::set_model_hf_endpoint,
            crate::commands::models::set_model_token,
            crate::commands::models::set_model_proxy,
            crate::commands::models::pick_model_dir,
            crate::commands::models::reveal_model_dir,
            crate::commands::setup::get_setup_bootstrap,
            crate::commands::setup::pick_setup_directory,
            crate::commands::setup::inspect_setup_directory,
            crate::commands::setup::save_setup_directories,
            crate::commands::setup::resolve_tela_release,
            crate::commands::setup::start_tela_install,
            crate::commands::setup::cancel_tela_install,
            crate::commands::setup::pick_and_install_tela_archive,
            crate::commands::setup::detect_installed_tela,
            crate::commands::setup::pick_and_register_tela,
            crate::commands::setup::get_setup_config,
            crate::commands::setup::get_tela_health,
            crate::commands::setup::start_tela_runtime,
            crate::commands::setup::stop_tela_runtime,
            crate::commands::setup::get_setup_summary,
            crate::commands::setup::complete_setup,
            crate::commands::setup::reset_setup,
            crate::commands::setup::open_setup_directory,
            crate::commands::setup::open_official_url,
            crate::commands::setup::get_tela_deploy_brief,
        ])
}
