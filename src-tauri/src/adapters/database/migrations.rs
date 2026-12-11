//! 数据库迁移定义。
//!
//! 规则：
//!   - 每次结构变更追加一条记录，**不修改已发布的历史迁移**
//!   - 版本号连续递增，版本由 `PRAGMA user_version` 持久化
//!   - 单条迁移在事务内完成，包含结构变更与版本号更新

use chrono::{SecondsFormat, Utc};
use rusqlite::Connection;

use crate::errors::{AppError, ErrorCode};

/// `(版本号, SQL)`。只允许在末尾追加。
pub const MIGRATIONS: &[(u32, &str)] = &[(1, MIGRATION_001_INIT)];

pub const LATEST_VERSION: u32 = 1;

const MIGRATION_001_INIT: &str = r#"
CREATE TABLE IF NOT EXISTS settings (
    key        TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS schema_migrations (
    version    INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_settings_updated_at ON settings (updated_at);
"#;

/// 执行所有未应用的迁移
pub fn run(conn: &Connection) -> Result<(), AppError> {
    let mut version = current_version(conn)?;

    for (target, sql) in MIGRATIONS {
        if *target <= version {
            continue;
        }

        let tx = conn
            .unchecked_transaction()
            .map_err(|e| migration_error("无法开启迁移事务", e.to_string()))?;

        tx.execute_batch(sql)
            .map_err(|e| migration_error(&format!("迁移 v{target} 执行失败"), e.to_string()))?;

        tx.execute(
            "INSERT OR REPLACE INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![
                *target,
                Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
            ],
        )
        .map_err(|e| migration_error("写入迁移记录失败", e.to_string()))?;

        // PRAGMA 不能参数化，版本号来自代码常量，无注入风险
        tx.execute_batch(&format!("PRAGMA user_version = {target};"))
            .map_err(|e| migration_error("更新 user_version 失败", e.to_string()))?;

        tx.commit()
            .map_err(|e| migration_error("提交迁移事务失败", e.to_string()))?;

        tracing::info!(version = target, "数据库迁移已应用");
        version = *target;
    }

    Ok(())
}

pub fn current_version(conn: &Connection) -> Result<u32, AppError> {
    conn.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
        .map_err(|e| migration_error("读取数据库版本失败", e.to_string()))
}

fn migration_error(message: &str, detail: String) -> AppError {
    AppError::new(ErrorCode::DbMigrationFailed, message)
        .with_detail(detail)
        .with_action(crate::errors::ErrorAction::ViewLogs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        run(&conn).unwrap();
        conn
    }

    #[test]
    fn latest_version_advances_after_run() {
        let conn = fresh();
        assert_eq!(current_version(&conn).unwrap(), LATEST_VERSION);
    }

    #[test]
    fn second_run_is_noop() {
        let conn = fresh();
        run(&conn).unwrap();

        let applied: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(applied, MIGRATIONS.len() as i64);
    }

    #[test]
    fn settings_primary_key_is_enforced() {
        let conn = fresh();
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at) VALUES ('k', '\"a\"', 't')",
            [],
        )
        .unwrap();

        let duplicate = conn.execute(
            "INSERT INTO settings (key, value_json, updated_at) VALUES ('k', '\"b\"', 't')",
            [],
        );

        assert!(duplicate.is_err(), "settings.key 必须是主键，不允许重复插入");
    }

    /// 落盘往返：真实文件 + 重开后版本号仍在，且不会重复建表
    #[test]
    fn version_survives_reopen_on_disk() {
        let dir = std::env::temp_dir().join(format!("framedeck-mig-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("t.db");

        {
            let conn = Connection::open(&db_path).unwrap();
            conn.pragma_update(None, "journal_mode", "WAL").unwrap();
            run(&conn).unwrap();
            assert_eq!(current_version(&conn).unwrap(), LATEST_VERSION);
        }

        {
            let conn = Connection::open(&db_path).unwrap();
            assert_eq!(
                current_version(&conn).unwrap(),
                LATEST_VERSION,
                "重开后 user_version 必须持久化为最新版本"
            );
            run(&conn).unwrap();

            let applied: i64 = conn
                .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
                .unwrap();
            assert_eq!(applied, MIGRATIONS.len() as i64, "重开不应重复应用迁移");

            let settings_exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='settings'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(settings_exists, 1);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
