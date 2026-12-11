//! 应用设置：引擎路径、模型目录与模型站点 Token。
//!
//! 校验规则：
//! - 引擎路径必须是真实存在的 `tela.exe`；
//! - 模型目录必须是已存在的文件夹（不自动创建，避免把路径拼错时静默建出一棵空目录）；
//! - 端点必须是 http/https；
//! - Token 只做去空白与长度校验，落库为明文（见 `docs/02` 的安全说明），
//!   对外只回传「是否已配置」，不回传明文。
//! 用户显式选择的引擎可以位于任何目录（不受项目目录范围限制），
//! 但其余文件读写操作仍走 `security::ensure_within_scope`。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::adapters::database::{settings_repo, Database};
use crate::domain::model::{ModelSettings, ModelSource};
use crate::errors::{AppError, ErrorAction, ErrorCode};
use crate::services::models::http;

/// HuggingFace 默认端点：官方域名在当前网络环境下直连超时，默认走镜像。
pub const DEFAULT_HF_ENDPOINT: &str = "https://hf-mirror.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// 用户显式登记的引擎路径；None 表示未配置
    pub engine_tela_path: Option<String>,
    /// 数据库文件位置（只读，便于诊断）
    pub database_path: String,
}

pub fn load(db: &Database, database_path: &str) -> Result<AppSettings, AppError> {
    let raw = db.with_conn(|conn| settings_repo::get(conn, settings_repo::keys::ENGINE_TELA_PATH))?;

    let engine_tela_path = match raw {
        Some(json) => serde_json::from_str::<Option<String>>(&json).map_err(|e| {
            AppError::database("引擎路径配置已损坏，请重新选择 tela.exe", e.to_string())
        })?,
        None => None,
    };

    Ok(AppSettings {
        engine_tela_path,
        database_path: database_path.to_string(),
    })
}

/// 保存引擎路径。`None` 表示清除配置。
pub fn save_engine_path(
    db: &Database,
    database_path: &str,
    raw_path: Option<String>,
) -> Result<AppSettings, AppError> {
    match raw_path {
        Some(raw) => {
            let validated = validate_engine_path(&raw)?;
            let json = serde_json::to_string(&Some(validated.display().to_string()))
                .map_err(|e| AppError::internal(format!("序列化引擎路径失败：{e}")))?;

            db.with_conn(|conn| {
                settings_repo::set(conn, settings_repo::keys::ENGINE_TELA_PATH, &json)
            })?;

            tracing::info!(path = %validated.display(), "已保存引擎路径");
        }
        None => {
            db.with_conn(|conn| settings_repo::remove(conn, settings_repo::keys::ENGINE_TELA_PATH))?;
            tracing::info!("已清除引擎路径配置");
        }
    }

    load(db, database_path)
}

/// 校验用户选择的引擎可执行文件，返回规范化路径。
pub fn validate_engine_path(raw: &str) -> Result<PathBuf, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(invalid("引擎路径不能为空。"));
    }

    let path = Path::new(trimmed);
    if !path.exists() {
        return Err(invalid(&format!(
            "该路径不存在：{trimmed}。请重新选择 tela.exe。"
        )));
    }
    if path.is_dir() {
        return Err(invalid("请选择 tela.exe 文件，而不是文件夹。"));
    }

    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    if !file_name.eq_ignore_ascii_case("tela.exe") {
        return Err(invalid(&format!(
            "该文件不是 Tela 引擎（当前为 {file_name}）。请选择 tela.exe。"
        )));
    }

    path.canonicalize()
        .map(|canonical| strip_verbatim_prefix(&canonical))
        .map_err(|e| invalid(&format!("无法解析该路径：{trimmed}。")).with_detail(e.to_string()))
}

/// Windows 的 `canonicalize` 会返回 `\\?\D:\...` 形式的 verbatim 路径。
/// 这种前缀对 Rust 无害，但写进设置后既难读、也会让部分第三方工具（引擎 CLI、脚本）解析失败，
/// 因此在落盘前去掉，只保留普通绝对路径。
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path.to_path_buf()
}

/// 读取一个以 JSON 字符串保存的可选项。
fn read_string(db: &Database, key: &str) -> Result<Option<String>, AppError> {
    match db.with_conn(|conn| settings_repo::get(conn, key))? {
        Some(json) => serde_json::from_str::<Option<String>>(&json)
            .map_err(|e| AppError::database("设置项已损坏，请重新配置", e.to_string())),
        None => Ok(None),
    }
}

fn write_string(db: &Database, key: &str, value: Option<&str>) -> Result<(), AppError> {
    match value {
        Some(value) => {
            let json = serde_json::to_string(&Some(value))
                .map_err(|e| AppError::internal(format!("序列化设置失败：{e}")))?;
            db.with_conn(|conn| settings_repo::set(conn, key, &json)).map(|_| ())
        }
        None => db
            .with_conn(|conn| settings_repo::remove(conn, key))
            .map(|_| ()),
    }
}

/// 模型根目录：未配置时回落到应用默认目录，并用 `bool` 标记是否来自默认值。
pub fn resolved_model_dir(
    db: &Database,
    default_dir: &Path,
) -> Result<(PathBuf, bool), AppError> {
    match read_string(db, settings_repo::keys::MODEL_DIR)? {
        Some(raw) => Ok((PathBuf::from(raw), false)),
        None => Ok((default_dir.to_path_buf(), true)),
    }
}

/// HuggingFace 端点：未配置时使用镜像默认值。
pub fn resolved_hf_endpoint(db: &Database) -> Result<(String, bool), AppError> {
    match read_string(db, settings_repo::keys::MODEL_HF_ENDPOINT)? {
        Some(raw) => Ok((raw, false)),
        None => Ok((DEFAULT_HF_ENDPOINT.to_string(), true)),
    }
}

pub fn hf_token(db: &Database) -> Result<Option<String>, AppError> {
    read_string(db, settings_repo::keys::MODEL_HF_TOKEN)
}

pub fn modelscope_token(db: &Database) -> Result<Option<String>, AppError> {
    read_string(db, settings_repo::keys::MODEL_MODELSCOPE_TOKEN)
}

/// 读取代理配置：(模式, 手动地址)。未配置时默认 `auto`。
pub fn resolved_proxy(db: &Database) -> Result<(String, Option<String>), AppError> {
    let mode = read_string(db, settings_repo::keys::MODEL_PROXY_MODE)?
        .unwrap_or_else(|| "auto".to_string());
    let url = read_string(db, settings_repo::keys::MODEL_PROXY_URL)?;
    Ok((mode, url))
}

/// 把已保存的代理配置同步到 HTTP 层（启动与保存设置后调用）。
pub fn apply_proxy_setting(db: &Database) -> Result<(), AppError> {
    let (mode, url) = resolved_proxy(db)?;
    http::set_proxy_mode(http::ProxyMode::from_setting(Some(&mode), url.as_deref()));
    Ok(())
}

pub fn load_models(db: &Database, default_dir: &Path) -> Result<ModelSettings, AppError> {
    let (dir, dir_is_default) = resolved_model_dir(db, default_dir)?;
    let (endpoint, endpoint_is_default) = resolved_hf_endpoint(db)?;
    let (proxy_mode, proxy_url) = resolved_proxy(db)?;

    Ok(ModelSettings {
        model_dir: dir.display().to_string(),
        model_dir_is_default: dir_is_default,
        hf_endpoint: endpoint,
        hf_endpoint_is_default: endpoint_is_default,
        hf_token_set: hf_token(db)?.is_some(),
        modelscope_token_set: modelscope_token(db)?.is_some(),
        proxy_mode,
        proxy_url,
        // 如实回报真正生效的地址，避免「以为走了代理其实直连超时」
        proxy_effective: http::effective_proxy(),
    })
}

/// 保存模型目录。`None` 表示恢复默认目录。
pub fn save_model_dir(
    db: &Database,
    default_dir: &Path,
    raw: Option<String>,
) -> Result<ModelSettings, AppError> {
    match raw {
        Some(raw) => {
            let validated = validate_model_dir(&raw)?;
            write_string(
                db,
                settings_repo::keys::MODEL_DIR,
                Some(&validated.display().to_string()),
            )?;
            tracing::info!(path = %validated.display(), "已保存模型目录");
        }
        None => {
            write_string(db, settings_repo::keys::MODEL_DIR, None)?;
            tracing::info!("模型目录已恢复默认");
        }
    }
    load_models(db, default_dir)
}

/// 保存 HuggingFace 端点。`None` 表示恢复镜像默认值。
pub fn save_hf_endpoint(
    db: &Database,
    default_dir: &Path,
    raw: Option<String>,
) -> Result<ModelSettings, AppError> {
    match raw {
        Some(raw) => {
            let endpoint = validate_endpoint(&raw)?;
            write_string(db, settings_repo::keys::MODEL_HF_ENDPOINT, Some(&endpoint))?;
            tracing::info!(endpoint = %endpoint, "已保存 HuggingFace 端点");
        }
        None => {
            write_string(db, settings_repo::keys::MODEL_HF_ENDPOINT, None)?;
        }
    }
    load_models(db, default_dir)
}

/// 保存或清除某个来源的访问 Token（`None`/空串表示清除）。
pub fn save_token(
    db: &Database,
    default_dir: &Path,
    source: ModelSource,
    token: Option<String>,
) -> Result<ModelSettings, AppError> {
    let key = match source {
        ModelSource::HuggingFace => settings_repo::keys::MODEL_HF_TOKEN,
        ModelSource::ModelScope => settings_repo::keys::MODEL_MODELSCOPE_TOKEN,
    };

    match token {
        Some(raw) if !raw.trim().is_empty() => {
            let value = validate_token(raw.trim())?;
            write_string(db, key, Some(&value))?;
            // 只记录来源与长度，绝不把 Token 写进日志
            tracing::info!(source = source.key(), len = value.len(), "已保存模型站点 Token");
        }
        _ => {
            write_string(db, key, None)?;
            tracing::info!(source = source.key(), "已清除模型站点 Token");
        }
    }

    load_models(db, default_dir)
}

/// 保存代理策略（`mode` 为 auto / off / manual；manual 时必须给合法地址）。
pub fn save_proxy(
    db: &Database,
    default_dir: &Path,
    mode: &str,
    url: Option<String>,
) -> Result<ModelSettings, AppError> {
    let mode = mode.trim().to_ascii_lowercase();
    match mode.as_str() {
        "auto" | "off" => {
            write_string(db, settings_repo::keys::MODEL_PROXY_MODE, Some(&mode))?;
            write_string(db, settings_repo::keys::MODEL_PROXY_URL, None)?;
        }
        "manual" => {
            let url = validate_proxy_url(url.as_deref().unwrap_or(""))?;
            write_string(db, settings_repo::keys::MODEL_PROXY_MODE, Some("manual"))?;
            write_string(db, settings_repo::keys::MODEL_PROXY_URL, Some(&url))?;
        }
        _ => {
            return Err(invalid(
                "代理模式只能是 auto（跟随系统）、off（直连）或 manual（手动地址）。",
            ))
        }
    }

    tracing::info!(mode = %mode, "已保存模型下载代理设置");
    apply_proxy_setting(db)?;
    load_models(db, default_dir)
}

/// 代理地址校验：支持 `host:port` 与带协议的 `http://`/`socks5://` 形式。
pub fn validate_proxy_url(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(invalid("手动代理需要填写地址，例如 127.0.0.1:7890。"));
    }
    if trimmed.contains(char::is_whitespace) {
        return Err(invalid("代理地址不能包含空格。"));
    }

    let (scheme, rest) = match trimmed.split_once("://") {
        Some((scheme, rest)) => (scheme.to_ascii_lowercase(), rest),
        None => ("http".to_string(), trimmed),
    };
    if !matches!(scheme.as_str(), "http" | "https" | "socks4" | "socks5") {
        return Err(invalid("代理协议只支持 http、https、socks4、socks5。"));
    }
    let Some((host, port)) = rest.rsplit_once(':') else {
        return Err(invalid("代理地址需要带端口，例如 127.0.0.1:7890。"));
    };
    if host.is_empty() {
        return Err(invalid("代理地址缺少主机名。"));
    }
    match port.parse::<u16>() {
        Ok(port) if port > 0 => Ok(format!("{scheme}://{rest}")),
        _ => Err(invalid("代理端口必须是 1-65535 之间的数字。")),
    }
}

/// 模型目录必须已存在且是文件夹。
pub fn validate_model_dir(raw: &str) -> Result<PathBuf, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(invalid("模型目录不能为空。"));
    }

    let path = Path::new(trimmed);
    if !path.exists() {
        return Err(invalid(&format!(
            "模型目录不存在：{trimmed}。请先创建该文件夹或选择已有目录。"
        )));
    }
    if !path.is_dir() {
        return Err(invalid("请选择文件夹，而不是文件。"));
    }

    path.canonicalize()
        .map(|canonical| strip_verbatim_prefix(&canonical))
        .map_err(|e| invalid(&format!("无法解析该目录：{trimmed}。")).with_detail(e.to_string()))
}

/// 端点只允许 http/https，且去掉结尾斜杠保持拼接一致。
pub fn validate_endpoint(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(invalid("端点不能为空。"));
    }
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err(invalid("端点必须以 https:// 或 http:// 开头。"));
    }
    if trimmed.len() > 200 || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(invalid("端点包含空格、控制字符或长度超限。"));
    }
    Ok(trimmed.to_string())
}

fn validate_token(raw: &str) -> Result<String, AppError> {
    if raw.len() > 512 {
        return Err(invalid("Token 过长（超过 512 字符）。"));
    }
    if raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(invalid("Token 不能包含空格或换行。"));
    }
    Ok(raw.to_string())
}

fn invalid(message: &str) -> AppError {
    AppError::new(ErrorCode::AppInvalidArgument, message).with_action(ErrorAction::OpenEngineSettings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_url_accepts_host_port_and_schemes() {
        assert_eq!(validate_proxy_url("127.0.0.1:7890").unwrap(), "http://127.0.0.1:7890");
        assert_eq!(
            validate_proxy_url(" socks5://127.0.0.1:1080 ").unwrap(),
            "socks5://127.0.0.1:1080"
        );
    }

    #[test]
    fn proxy_url_rejects_bad_input() {
        for bad in ["", "127.0.0.1", "ftp://127.0.0.1:21", "127.0.0.1:abc", "127.0.0.1:0"] {
            assert!(validate_proxy_url(bad).is_err(), "应拒绝非法代理地址：{bad}");
        }
    }

    fn temp_exe(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("fd-settings-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(name);
        std::fs::write(&exe, b"fake").unwrap();
        (dir, exe)
    }

    #[test]
    fn accepts_tela_exe() {
        let (dir, exe) = temp_exe("tela.exe");
        let resolved = validate_engine_path(&exe.display().to_string()).expect("应接受 tela.exe");
        assert!(resolved.is_absolute());
        let text = resolved.display().to_string();
        assert!(
            !text.starts_with(r"\\?\"),
            "落盘路径不应带 verbatim 前缀：{text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_other_executables() {
        let (dir, exe) = temp_exe("other.exe");
        let err = validate_engine_path(&exe.display().to_string()).unwrap_err();
        assert_eq!(err.code, ErrorCode::AppInvalidArgument);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_directory() {
        let (dir, _) = temp_exe("tela.exe");
        let err = validate_engine_path(&dir.display().to_string()).unwrap_err();
        assert_eq!(err.code, ErrorCode::AppInvalidArgument);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_missing_path() {
        let err = validate_engine_path("Z:\\nope\\tela.exe").unwrap_err();
        assert_eq!(err.code, ErrorCode::AppInvalidArgument);
    }

    #[test]
    fn rejects_blank_path() {
        assert_eq!(
            validate_engine_path("   ").unwrap_err().code,
            ErrorCode::AppInvalidArgument
        );
    }

    #[test]
    fn save_then_load_round_trip() {
        let db = Database::open_in_memory().unwrap();
        let (dir, exe) = temp_exe("tela.exe");

        let saved = save_engine_path(&db, "mem", Some(exe.display().to_string())).unwrap();
        assert!(saved.engine_tela_path.is_some());

        let loaded = load(&db, "mem").unwrap();
        assert_eq!(loaded.engine_tela_path, saved.engine_tela_path);

        let cleared = save_engine_path(&db, "mem", None).unwrap();
        assert!(cleared.engine_tela_path.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn model_settings_default_to_mirror_and_app_dir() {
        let db = Database::open_in_memory().unwrap();
        let default_dir = std::env::temp_dir();

        let settings = load_models(&db, &default_dir).unwrap();
        assert!(settings.model_dir_is_default);
        assert!(settings.hf_endpoint_is_default);
        assert_eq!(settings.hf_endpoint, DEFAULT_HF_ENDPOINT);
        assert!(!settings.hf_token_set);
        assert!(!settings.modelscope_token_set);
    }

    #[test]
    fn model_dir_must_exist_and_be_folder() {
        let dir = std::env::temp_dir().join(format!("fd-model-dir-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(validate_model_dir(&dir.display().to_string()).is_ok());

        let file = dir.join("a.txt");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(
            validate_model_dir(&file.display().to_string())
                .unwrap_err()
                .code,
            ErrorCode::AppInvalidArgument
        );
        assert!(validate_model_dir("Z:\\nope-models").is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn endpoint_requires_http_scheme() {
        assert_eq!(
            validate_endpoint(" https://hf-mirror.com/ ").unwrap(),
            "https://hf-mirror.com"
        );
        assert!(validate_endpoint("hf-mirror.com").is_err());
        assert!(validate_endpoint("ftp://x").is_err());
        assert!(validate_endpoint("https://a b.com").is_err());
    }

    #[test]
    fn token_round_trip_never_returns_plaintext() {
        let db = Database::open_in_memory().unwrap();
        let default_dir = std::env::temp_dir();

        let saved = save_token(
            &db,
            &default_dir,
            ModelSource::HuggingFace,
            Some("hf_abcdef".to_string()),
        )
        .unwrap();
        assert!(saved.hf_token_set);
        assert_eq!(hf_token(&db).unwrap().as_deref(), Some("hf_abcdef"));

        let cleared = save_token(&db, &default_dir, ModelSource::HuggingFace, Some("  ".into()))
            .unwrap();
        assert!(!cleared.hf_token_set);
        assert!(hf_token(&db).unwrap().is_none());
    }

    #[test]
    fn token_rejects_whitespace_inside() {
        let db = Database::open_in_memory().unwrap();
        let err = save_token(
            &db,
            &std::env::temp_dir(),
            ModelSource::ModelScope,
            Some("abc def".to_string()),
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::AppInvalidArgument);
    }

    #[test]
    fn save_model_settings_round_trip() {
        let db = Database::open_in_memory().unwrap();
        let dir = std::env::temp_dir().join(format!("fd-models-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();

        let saved = save_model_dir(&db, &std::env::temp_dir(), Some(dir.display().to_string()))
            .unwrap();
        assert!(!saved.model_dir_is_default);
        assert!(
            !saved.model_dir.starts_with(r"\\?\"),
            "落盘目录不应带 verbatim 前缀：{}",
            saved.model_dir
        );
        assert_eq!(
            PathBuf::from(&saved.model_dir),
            strip_verbatim_prefix(&dir.canonicalize().unwrap())
        );

        let endpoint = save_hf_endpoint(
            &db,
            &std::env::temp_dir(),
            Some("https://huggingface.co/".into()),
        )
        .unwrap();
        assert_eq!(endpoint.hf_endpoint, "https://huggingface.co");

        let reset = save_hf_endpoint(&db, &std::env::temp_dir(), None).unwrap();
        assert_eq!(reset.hf_endpoint, DEFAULT_HF_ENDPOINT);
        assert!(reset.hf_endpoint_is_default);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
