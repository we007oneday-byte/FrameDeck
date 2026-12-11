//! settings 仓储：键值对存储，值为 JSON 文本。
//!
//! 只负责读写，不做业务校验；校验放在 services 层，避免仓储耦合业务规则。

use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, OptionalExtension};

use crate::errors::AppError;

pub mod keys {
    /// 用户显式登记的 Tela 可执行文件路径
    pub const ENGINE_TELA_PATH: &str = "engine.tela_path";
    /// 模型下载根目录（未配置时使用应用默认目录）
    pub const MODEL_DIR: &str = "model.dir";
    /// HuggingFace 端点（默认镜像，可改回官方域名）
    pub const MODEL_HF_ENDPOINT: &str = "model.hf_endpoint";
    /// HuggingFace 访问 Token（私有/受限仓库与限流时需要）
    pub const MODEL_HF_TOKEN: &str = "model.huggingface_token";
    /// 魔搭访问 Token
    pub const MODEL_MODELSCOPE_TOKEN: &str = "model.modelscope_token";
    /// 代理策略：auto / off / manual
    pub const MODEL_PROXY_MODE: &str = "model.proxy_mode";
    /// manual 模式下的代理地址
    pub const MODEL_PROXY_URL: &str = "model.proxy_url";
    /// 首次引导：项目目录
    pub const SETUP_PROJECT_DIR: &str = "setup.project_dir";
    /// 首次引导：资源库目录
    pub const SETUP_ASSETS_DIR: &str = "setup.assets_dir";
    /// 首次引导：视频导出目录
    pub const SETUP_EXPORTS_DIR: &str = "setup.exports_dir";
    /// 首次引导：临时缓存目录
    pub const SETUP_CACHE_DIR: &str = "setup.cache_dir";
    /// 首次引导：Tela Runtime 安装目录
    pub const SETUP_TELA_DIR: &str = "setup.tela_dir";
    /// 首次引导：Tela 版本（doctor / --version 的真实输出）
    pub const SETUP_TELA_VERSION: &str = "setup.tela_version";
    /// 首次引导：Tela 来源（downloaded / located）
    pub const SETUP_TELA_SOURCE: &str = "setup.tela_source";
    /// 首次引导完成时间（RFC3339）；空表示未完成
    pub const SETUP_COMPLETED_AT: &str = "setup.completed_at";
    /// 首次引导最近一次保存时间
    pub const SETUP_UPDATED_AT: &str = "setup.updated_at";
}

pub fn get(conn: &Connection, key: &str) -> Result<Option<String>, AppError> {
    conn.query_row(
        "SELECT value_json FROM settings WHERE key = ?1",
        [key],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map_err(|e| AppError::database("读取设置失败", e.to_string()))
}

pub fn set(conn: &Connection, key: &str, value_json: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json,
                                        updated_at = excluded.updated_at",
        rusqlite::params![
            key,
            value_json,
            Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
        ],
    )
    .map_err(|e| AppError::database("写入设置失败", e.to_string()))?;
    Ok(())
}

pub fn remove(conn: &Connection, key: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM settings WHERE key = ?1", [key])
        .map_err(|e| AppError::database("删除设置失败", e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::database::Database;

    #[test]
    fn set_then_get_round_trips() {
        let db = Database::open_in_memory().unwrap();

        db.with_conn(|conn| {
            assert!(get(conn, keys::ENGINE_TELA_PATH)?.is_none());
            set(conn, keys::ENGINE_TELA_PATH, "\"D:\\\\Tela\\\\tela.exe\"")?;
            let value = get(conn, keys::ENGINE_TELA_PATH)?.expect("应能读回");
            assert_eq!(value, "\"D:\\\\Tela\\\\tela.exe\"");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn set_overwrites_existing_key() {
        let db = Database::open_in_memory().unwrap();

        db.with_conn(|conn| {
            set(conn, "k", "\"a\"")?;
            set(conn, "k", "\"b\"")?;
            assert_eq!(get(conn, "k")?.unwrap(), "\"b\"");

            let count: i64 = conn
                .query_row("SELECT COUNT(*) FROM settings WHERE key = 'k'", [], |r| {
                    r.get(0)
                })
                .map_err(|e| AppError::database("统计失败", e.to_string()))?;
            assert_eq!(count, 1, "同键写入必须覆盖而不是新增行");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn remove_deletes_key() {
        let db = Database::open_in_memory().unwrap();

        db.with_conn(|conn| {
            set(conn, "k", "\"a\"")?;
            remove(conn, "k")?;
            assert!(get(conn, "k")?.is_none());
            Ok(())
        })
        .unwrap();
    }
}
