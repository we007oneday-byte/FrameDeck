use std::sync::{Arc, OnceLock};
use std::time::Instant;

use chrono::{DateTime, Utc};

use crate::adapters::database::Database;
use crate::services::models::download::DownloadManager;

/// 全局应用状态：跨命令共享的基础设施句柄。
/// 后续接入任务队列、引擎适配器实例时在此扩展。
pub struct AppState {
    started_at: Instant,
    started_at_utc: DateTime<Utc>,
    schema_version: u32,
    db: Arc<Database>,
    db_path: String,
    /// 模型站点访问客户端。curl 路径解析失败时会返回明确错误，
    /// 因此缓存 `Option`，避免每次命令都去探测 PATH。
    curl: OnceLock<Option<crate::services::models::http::CurlClient>>,
    /// 进程内模型安装任务表
    downloads: Arc<DownloadManager>,
}

impl AppState {
    pub fn new(db: Arc<Database>, db_path: String) -> Self {
        Self {
            started_at: Instant::now(),
            started_at_utc: Utc::now(),
            schema_version: crate::commands::envelope::IPC_SCHEMA_VERSION,
            db,
            db_path,
            curl: OnceLock::new(),
            downloads: Arc::new(DownloadManager::new()),
        }
    }

    pub fn uptime_ms(&self) -> u64 {
        self.started_at.elapsed().as_millis() as u64
    }

    pub fn started_at_utc(&self) -> DateTime<Utc> {
        self.started_at_utc
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn db(&self) -> &Database {
        &self.db
    }

    /// 后台任务（部署/下载）需要拥有数据库句柄时的克隆入口。
    /// `Database` 内部是单一连接 + 互斥锁，克隆 Arc 不会复制连接。
    pub fn db_handle(&self) -> Arc<Database> {
        Arc::clone(&self.db)
    }

    /// 数据库文件位置，仅用于设置页与诊断包展示
    pub fn db_path(&self) -> &str {
        &self.db_path
    }

    /// 系统 curl 客户端（模型站点访问与权重下载都走它）。
    pub fn curl(&self) -> Result<&crate::services::models::http::CurlClient, crate::errors::AppError>
    {
        let cached = self.curl.get_or_init(|| {
            crate::services::models::http::CurlClient::discover().ok()
        });
        cached.as_ref().ok_or_else(|| {
            crate::errors::AppError::new(
                crate::errors::ErrorCode::AppInternal,
                "系统缺少 curl.exe，无法访问模型站点。Windows 10 1803 及以上版本自带该组件。",
            )
            .with_action(crate::errors::ErrorAction::ViewLogs)
        })
    }

    pub fn downloads(&self) -> &DownloadManager {
        &self.downloads
    }
}
