//! 结构化日志（tracing）。
//!
//! 字段约定（FD-BE-001 第 10 章）：timestamp / level / module / correlation_id / task_id。
//! 敏感内容（完整提示词、素材路径）不得进入日志，除非用户显式开启调试采集。
//!
//! 落盘策略：按天滚动到 `app_log_dir/framedeck.log.YYYY-MM-DD`。
//! 使用同步写入的 rolling appender（不需要守卫对象），避免 Tauri 退出时不执行 `Drop`
//! 导致最后一段日志丢失。

use std::path::{Path, PathBuf};
use std::sync::Once;

use tracing_subscriber::EnvFilter;

static INIT: Once = Once::new();

/// 幂等初始化：重复调用不会重复注册 subscriber。
/// 传入日志目录时同时写文件与 stdout，传 `None` 只写 stdout（测试/无目录场景）。
pub fn init(log_dir: Option<PathBuf>) {
    INIT.call_once(|| {
        let filter = EnvFilter::try_from_env("FRAMEDECK_LOG")
            .unwrap_or_else(|_| EnvFilter::new("info,framedeck_lib=debug"));

        let base = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(true)
            .with_thread_ids(false)
            .compact();

        let file_ready = log_dir
            .as_deref()
            .map(ensure_dir)
            .filter(|ready| *ready)
            .map(|_| ())
            .and_then(|_| log_dir.clone());

        match file_ready {
            Some(dir) => {
                let appender = tracing_appender::rolling::daily(&dir, "framedeck.log");
                let _ = base.with_writer(appender).with_ansi(false).try_init();
            }
            None => {
                let _ = base.with_ansi(cfg!(debug_assertions)).try_init();
            }
        }

        tracing::debug!("日志子系统已初始化");
    });
}

fn ensure_dir(dir: &Path) -> bool {
    std::fs::create_dir_all(dir).is_ok()
}
