//! 引擎发现用例：把「候选路径从哪来」这类决策留在服务层，
//! 适配器只负责按给定候选做实际探测。

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::adapters::database::{settings_repo, Database};
use crate::adapters::tela::TelaAdapter;
use crate::domain::engine::{EngineAdapter, EngineConnectionState, EngineDiscoveryResult};

/// 应用托管引擎目录：`%APPDATA%\<identifier>\engine`
pub fn managed_engine_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|dir| dir.join("engine"))
}

/// 用户显式登记的引擎路径。
///
/// 优先级：环境变量 `FRAMEDECK_TELA_PATH`（诊断/脚本注入覆盖）> 设置表。
/// 设置表中的路径在写入前已由 `services::settings` 校验过。
pub fn configured_engine_path(db: &Database) -> Option<PathBuf> {
    if let Some(env_path) = std::env::var_os("FRAMEDECK_TELA_PATH") {
        let path = PathBuf::from(env_path);
        if !path.as_os_str().is_empty() {
            tracing::debug!(path = %path.display(), "使用环境变量覆盖引擎路径");
            return Some(path);
        }
    }

    let raw = db
        .with_conn(|conn| settings_repo::get(conn, settings_repo::keys::ENGINE_TELA_PATH))
        .ok()
        .flatten()?;

    let stored: Option<String> = serde_json::from_str(&raw).ok().flatten();
    stored.map(PathBuf::from)
}

pub fn discover(app: &AppHandle, db: &Database) -> EngineDiscoveryResult {
    let adapter = TelaAdapter::new(managed_engine_dir(app), configured_engine_path(db));
    let result = adapter.discover();

    match result.state {
        EngineConnectionState::Ready => {
            if let Some(found) = &result.selected {
                tracing::info!(path = %found.path, "发现 Tela 引擎可执行文件");
            }
        }
        _ => tracing::info!("未发现 Tela 引擎，返回安装引导"),
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 环境变量优先级与设置表解析逻辑（不依赖 Tauri AppHandle）
    #[test]
    fn parses_stored_path_from_settings() {
        let db = Database::open_in_memory().unwrap();
        db.with_conn(|conn| {
            settings_repo::set(
                conn,
                settings_repo::keys::ENGINE_TELA_PATH,
                "\"D:\\\\Tela\\\\tela.exe\"",
            )
        })
        .unwrap();

        // 只有当测试环境未设置覆盖变量时才校验设置表读取
        if std::env::var_os("FRAMEDECK_TELA_PATH").is_none() {
            let path = configured_engine_path(&db).expect("应读到设置表中的路径");
            assert_eq!(path, PathBuf::from("D:\\Tela\\tela.exe"));
        }
    }

    #[test]
    fn missing_setting_yields_none() {
        let db = Database::open_in_memory().unwrap();
        if std::env::var_os("FRAMEDECK_TELA_PATH").is_none() {
            assert!(configured_engine_path(&db).is_none());
        }
    }
}
