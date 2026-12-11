//! Rust 业务后端（Tauri 2 单一后端）。
//!
//! 分层：commands（薄层）→ services（用例编排）→ domain（领域契约）→ adapters（外部实现）。
//! 依据 FD-BE-001 第 3 章，domain 不得依赖 Tauri / SQLite / 平台 API。

pub mod adapters;
pub mod app;
pub mod commands;
pub mod domain;
pub mod errors;
pub mod events;
pub mod logging;
pub mod security;
pub mod services;

use tauri::Manager;

/// 启动 FrameDeck 桌面应用
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = app::builder::build()
        .build(tauri::generate_context!())
        .expect("FrameDeck 启动失败");

    // Tauri 退出时不会执行托管状态的 Drop，数据库需要在进程结束前显式收尾
    app.run(|app_handle, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            if let Some(state) = app_handle.try_state::<app::state::AppState>() {
                state.db().checkpoint();
                tracing::info!("数据库已收尾，进程退出");
            }
        }
    });
}
