//! SQLite 连接与迁移。
//!
//! 设计要点（FD-BE-001 6.2）：
//!   - 单一数据库文件位于应用数据目录，使用 WAL 模式
//!   - 迁移以 `PRAGMA user_version` 记录版本，逐条事务化执行
//!   - 迁移失败只报告 `DB_MIGRATION_FAILED` 并保留现场，不静默重建
//!   - `domain` 不接触 rusqlite 类型，仓储只暴露领域 DTO

pub mod migrations;
pub mod settings_repo;

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::Connection;

use crate::errors::{AppError, ErrorAction, ErrorCode};

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// 打开（或创建）磁盘数据库并执行迁移
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                AppError::new(
                    ErrorCode::AppPermissionDenied,
                    format!("无法创建数据目录：{}", parent.display()),
                )
                .with_detail(e.to_string())
                .with_action(ErrorAction::OpenSettings)
            })?;
        }

        let conn = Connection::open(path)
            .map_err(|e| AppError::database("无法打开本地数据库", e.to_string()))?;

        configure(&conn, true)?;
        migrations::run(&conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// 内存数据库，仅用于测试与契约验证
    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory()
            .map_err(|e| AppError::database("无法创建内存数据库", e.to_string()))?;

        configure(&conn, false)?;
        migrations::run(&conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// 在持有连接锁的情况下执行一次仓储操作。
    /// 所有仓储方法都接收 `&Connection`，保证语句与事务集中在适配层。
    pub fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("数据库连接锁已损坏，请重启应用"))?;
        f(&guard)
    }

    /// 退出前把 WAL 内容并回主库。
    /// Tauri 退出时不会执行 `Drop`，因此必须显式调用，否则 WAL 会随每次启动累积。
    pub fn checkpoint(&self) {
        let Ok(guard) = self.conn.lock() else {
            return;
        };
        if let Err(error) = guard.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);") {
            tracing::warn!(error = %error, "数据库 WAL 检查点失败");
        }
    }
}

fn configure(conn: &Connection, persistent: bool) -> Result<(), AppError> {
    if persistent {
        // WAL 只对磁盘库有意义；内存库会忽略该 PRAGMA，因此容错处理
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
    }
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| AppError::database("初始化数据库 PRAGMA 失败", e.to_string()))?;
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|e| AppError::database("设置数据库忙等待超时失败", e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_memory_database_and_migrates() {
        let db = Database::open_in_memory().expect("内存库应能初始化");
        let version = db
            .with_conn(|conn| migrations::current_version(conn))
            .unwrap();
        assert_eq!(version, migrations::LATEST_VERSION);
    }

    #[test]
    fn migration_is_idempotent() {
        let db = Database::open_in_memory().unwrap();

        // 模拟第二次启动：再次执行迁移不应报错，也不应重复写入版本记录
        db.with_conn(|conn| migrations::run(conn)).unwrap();

        let rows: i64 = db
            .with_conn(|conn| {
                conn.query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
                    .map_err(|e| AppError::database("统计迁移记录失败", e.to_string()))
            })
            .unwrap();

        assert_eq!(rows, migrations::MIGRATIONS.len() as i64);
    }

    #[test]
    fn settings_table_exists_after_migration() {
        let db = Database::open_in_memory().unwrap();
        let exists: i64 = db
            .with_conn(|conn| {
                conn.query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='settings'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| AppError::database("检查表结构失败", e.to_string()))
            })
            .unwrap();
        assert_eq!(exists, 1);
    }
}
