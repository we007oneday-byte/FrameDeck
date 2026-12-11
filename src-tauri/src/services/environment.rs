//! 环境预检服务（FR-001 / FR-002 / FR-003 的最小可交付实现）。
//!
//! 原则：只输出本进程真实可得的证据，并标注 `source`。
//! 拿不到的项目返回 `unknown` 并说明原因，绝不用默认值伪装成“通过”。

use std::fs;
use std::path::Path;

use chrono::{SecondsFormat, Utc};
use tauri::{AppHandle, Manager};

use crate::adapters::database::Database;
use crate::adapters::{hardware, media, webview2};
use crate::domain::environment::{
    CheckStatus, DirectoryStatus, EnvironmentCheck, EnvironmentReport,
};
use crate::domain::engine::EngineConnectionState;
use crate::errors::AppError;
use crate::services::engine as engine_service;

pub fn collect(app: &AppHandle, db: &Database) -> Result<EnvironmentReport, AppError> {
    let paths = app.path();

    let data_dir = paths
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("无法解析应用数据目录：{e}")))?;
    let cache_dir = paths
        .app_cache_dir()
        .map_err(|e| AppError::internal(format!("无法解析应用缓存目录：{e}")))?;
    let log_dir = paths
        .app_log_dir()
        .map_err(|e| AppError::internal(format!("无法解析应用日志目录：{e}")))?;

    let mut directories = Vec::with_capacity(3);
    let mut checks = Vec::with_capacity(8);

    for (label, dir) in [
        ("应用数据", &data_dir),
        ("缓存", &cache_dir),
        ("日志", &log_dir),
    ] {
        let writable = probe_writable(dir);
        directories.push(DirectoryStatus {
            label: label.to_string(),
            path: dir.display().to_string(),
            exists: dir.exists(),
            writable,
        });

        let check_id = format!("dir-{}", label);
        checks.push(if writable {
            EnvironmentCheck::pass(
                &check_id,
                &format!("{label}目录可写"),
                dir.display().to_string(),
                "filesystem-probe",
            )
        } else {
            EnvironmentCheck::fail(
                &check_id,
                &format!("{label}目录不可写"),
                format!(
                    "FrameDeck 无法写入该目录：{}。请检查 Windows 文件权限或更换目录。",
                    dir.display()
                ),
                "filesystem-probe",
            )
        });
    }

    checks.insert(
        0,
        EnvironmentCheck::pass(
            "os-platform",
            "操作系统与架构",
            format!("{} / {}", std::env::consts::OS, std::env::consts::ARCH),
            "std::env::consts",
        ),
    );

    checks.push(webview_check());
    checks.push(gpu_check());
    checks.push(engine_check(app, db));
    checks.push(media_check("ffmpeg"));
    checks.push(media_check("ffprobe"));

    if checks.iter().any(|c| c.status == CheckStatus::Fail) {
        tracing::warn!("环境预检存在未通过项");
    }

    tracing::debug!(
        summary = ?checks
            .iter()
            .map(|c| format!("{}={:?}", c.id, c.status))
            .collect::<Vec<_>>(),
        "环境预检完成"
    );

    Ok(EnvironmentReport {
        os_name: std::env::consts::OS.to_string(),
        os_version: std::env::var("OS").unwrap_or_else(|_| "unknown".to_string()),
        arch: std::env::consts::ARCH.to_string(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        directories,
        checks,
        detected_at: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
    })
}

fn webview_check() -> EnvironmentCheck {
    match webview2::detect_version() {
        Some(version) => EnvironmentCheck::pass(
            "webview2-runtime",
            "WebView2 运行时",
            version,
            "registry:EdgeUpdate",
        ),
        None => EnvironmentCheck::warn(
            "webview2-runtime",
            "WebView2 运行时",
            "未从注册表读取到 Evergreen 运行时版本。若窗口能正常打开可忽略；否则请安装 Microsoft Edge WebView2 Runtime。",
            "registry:EdgeUpdate",
        ),
    }
}

fn gpu_check() -> EnvironmentCheck {
    match hardware::detect_gpu() {
        Some(gpu) => EnvironmentCheck::pass(
            "gpu-driver",
            "GPU 与驱动",
            format!(
                "{} / 驱动 {} / {} MiB",
                gpu.name, gpu.driver_version, gpu.memory_mib
            ),
            &gpu.source,
        ),
        None => EnvironmentCheck::unknown(
            "gpu-driver",
            "GPU 与驱动",
            "未通过 nvidia-smi 获取到 GPU 信息；最终能力以 Tela doctor 结果为准（BE-WP05）。",
            "nvidia-smi",
        ),
    }
}

fn engine_check(app: &AppHandle, db: &Database) -> EnvironmentCheck {
    // 与「模型与引擎」页共用同一条发现逻辑，避免两处判定不一致
    let result = engine_service::discover(app, db);

    match &result.selected {
        Some(found) => EnvironmentCheck {
            id: "engine-binary".to_string(),
            label: "Tela 引擎".to_string(),
            status: engine_state_label(result.state),
            value: Some(found.path.clone()),
            message: None,
            source: "engine-discovery".to_string(),
        },
        None => EnvironmentCheck {
            id: "engine-binary".to_string(),
            label: "Tela 引擎".to_string(),
            status: engine_state_label(result.state),
            value: None,
            message: Some(
                "未检测到 Tela。可在初始化引导中选择 tela.exe，或按引导步骤安装后重新检测。"
                    .to_string(),
            ),
            source: "engine-discovery".to_string(),
        },
    }
}

fn media_check(tool: &str) -> EnvironmentCheck {
    let report = media::probe_tools(None);
    let found = if tool == "ffmpeg" {
        report.ffmpeg
    } else {
        report.ffprobe
    };

    match found {
        Some(item) => EnvironmentCheck::pass(
            &format!("media-{tool}"),
            &format!("{tool} 可用"),
            format!("{}（{}）", item.version, item.path),
            &item.source,
        ),
        None => EnvironmentCheck::warn(
            &format!("media-{tool}"),
            &format!("{tool} 未检测到"),
            format!(
                "未在应用托管目录或系统 PATH 中找到 {tool}。影响视频探测、拼接与导出（BE-WP11）；开发阶段请安装，发布版本需使用经审查的固定版本。"
            ),
            "path-scan",
        ),
    }
}

/// 真实写入探针：创建目录 → 写入临时文件 → 删除。
/// 只判断“本进程能否写入”，不修改用户已有文件。
fn probe_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }

    let probe = dir.join(format!(".fd-write-probe-{}", uuid::Uuid::new_v4()));
    let ok = fs::write(&probe, b"framedeck").is_ok();
    if ok {
        let _ = fs::remove_file(&probe);
    }
    ok
}

/// 供引擎命令复用：把发现结果映射为环境检查项状态
pub fn engine_state_label(state: EngineConnectionState) -> CheckStatus {
    match state {
        EngineConnectionState::Ready => CheckStatus::Pass,
        EngineConnectionState::NotFound => CheckStatus::Warning,
        EngineConnectionState::Error => CheckStatus::Fail,
        EngineConnectionState::Unknown => CheckStatus::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_reports_true_for_writable_temp_dir() {
        let dir = std::env::temp_dir().join(format!("fd-probe-{}", uuid::Uuid::new_v4()));
        assert!(probe_writable(&dir));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn probe_cleans_up_its_file() {
        let dir = std::env::temp_dir().join(format!("fd-probe-{}", uuid::Uuid::new_v4()));
        assert!(probe_writable(&dir));
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(".fd-write-probe"))
            .collect();
        assert!(leftovers.is_empty(), "写入探针不得残留临时文件");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn engine_state_mapping_is_explicit() {
        assert_eq!(
            engine_state_label(EngineConnectionState::NotFound),
            CheckStatus::Warning
        );
        assert_eq!(
            engine_state_label(EngineConnectionState::Ready),
            CheckStatus::Pass
        );
        assert_eq!(
            engine_state_label(EngineConnectionState::Unknown),
            CheckStatus::Unknown
        );
    }
}
