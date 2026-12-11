//! 首次引导用例：真实环境预检、目录校验、Tela 部署、运行时健康检查。
//!
//! 设计约束（来自 09 需求文档）：
//! - FrameDeck 不内置 Tela，安装包必须来自官方 GitHub Releases；
//! - 所有目录由 Windows 原生目录选择器产生，前端不接收手输路径；
//! - CUDA 变体严格按官方 `install.ps1` 规则推导：驱动 CUDA ≥ 13 → cu134，否则 cu128，
//!   检测不到 → cu128 并明确提示这是官方回退策略；
//! - 下载、解压、`--help`、`doctor` 全部是真实执行结果，失败绝不写成成功；
//! - Runtime 安装成功 ≠ 模型已安装，两者在返回值里始终分开。

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use chrono::{SecondsFormat, Utc};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use crate::adapters::common::{find_in_path, hidden_command};
use crate::adapters::database::{settings_repo, Database};
use crate::adapters::hardware;
use crate::domain::environment::{CheckStatus, EnvironmentCheck};
use crate::domain::setup::{
    DirectoryCreation, DirectoryInspection, InstallPhase, InstallProgress, PreflightReport,
    SetupConfig, SetupDirectories, SetupSaveResult, SetupSummary, SummaryItem, SummaryLevel,
    TelaHealth, TelaProbe, TelaRelease,
};
use crate::errors::{AppError, ErrorCode, ErrorAction};
use crate::services::{environment, settings};

pub const DEFAULT_PORT: u16 = 18_765;
pub const INSTALL_TOTAL_ESTIMATE: u64 = 2 * 1024 * 1024 * 1024;
const INSTALL_EVENT: &str = "setup:install";

static INSTALL_CANCEL: AtomicBool = AtomicBool::new(false);
static INSTALL_RUNNING: AtomicBool = AtomicBool::new(false);
static JOB_SEQ: AtomicU32 = AtomicU32::new(1);
static RUNTIME: OnceLock<Mutex<Option<Child>>> = OnceLock::new();

fn runtime_slot() -> &'static Mutex<Option<Child>> {
    RUNTIME.get_or_init(|| Mutex::new(None))
}

fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn invalid(message: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::AppInvalidArgument, message).with_action(ErrorAction::OpenSettings)
}

// ---------------------------------------------------------------------------
// 第一步：环境预检
// ---------------------------------------------------------------------------

pub fn preflight(app: &AppHandle, db: &Database) -> Result<PreflightReport, AppError> {
    let base = environment::collect(app, db)?;

    let mut checks: Vec<EnvironmentCheck> = base
        .checks
        .into_iter()
        // 目录写入探针属于第三步，第一步只展示运行条件
        .filter(|check| !check.id.starts_with("dir-"))
        .collect();

    let windows_version = hardware::detect_windows_version()
        .unwrap_or_else(|| format!("{}（注册表未读取到产品名）", base.os_version));

    if let Some(first) = checks.iter_mut().find(|c| c.id == "os-platform") {
        first.value = Some(format!("{windows_version} / {}", base.arch));
        first.source = "registry:CurrentVersion + std::env::consts".to_string();
    }

    let cpu = hardware::detect_cpu();
    checks.push(match &cpu {
        Some(cpu) => EnvironmentCheck::pass(
            "cpu",
            "CPU",
            if cpu.logical_cores > 0 {
                format!("{} / {} 逻辑核心", cpu.name, cpu.logical_cores)
            } else {
                cpu.name.clone()
            },
            &cpu.source,
        ),
        None => EnvironmentCheck::unknown(
            "cpu",
            "CPU",
            "未能从注册表读取 CPU 型号；不影响安装，但无法给出编码性能建议。",
            "registry:CentralProcessor",
        ),
    });

    let gpu_detail = hardware::detect_gpu_detail();
    // 用带兼容性判定的结果替换基础 GPU 项，避免“有 N 卡就显示通过”
    checks.retain(|c| c.id != "gpu-driver");
    checks.push(match &gpu_detail {
        Some(gpu) => {
            let value = format!(
                "{} / 驱动 {} / {} MiB{}",
                gpu.name,
                gpu.driver_version,
                gpu.memory_mib,
                gpu.compute_cap
                    .as_ref()
                    .map(|cap| format!(" / sm {cap}"))
                    .unwrap_or_default()
            );
            match gpu.supported {
                Some(true) => EnvironmentCheck::pass("gpu-driver", "NVIDIA GPU", value, &gpu.source)
                    .with_message_if(gpu.support_note.clone()),
                Some(false) => EnvironmentCheck {
                    id: "gpu-driver".to_string(),
                    label: "NVIDIA GPU".to_string(),
                    status: CheckStatus::Fail,
                    value: Some(value),
                    message: Some(format!(
                        "{}。Tela 仅支持 RTX 30/40/50 系、RTX PRO 6000 与 DGX Spark。",
                        gpu.support_note
                    )),
                    source: gpu.source.clone(),
                },
                None => EnvironmentCheck {
                    id: "gpu-driver".to_string(),
                    label: "NVIDIA GPU".to_string(),
                    status: CheckStatus::Warning,
                    value: Some(value),
                    message: Some(gpu.support_note.clone()),
                    source: gpu.source.clone(),
                },
            }
        }
        None => EnvironmentCheck::unknown(
            "gpu-driver",
            "NVIDIA GPU",
            "未通过 nvidia-smi 读取到 NVIDIA 显卡。Tela 需要受支持的 NVIDIA GPU；若本机确实没有独显，将无法进行本地生成。",
            "nvidia-smi",
        ),
    });

    checks.push(match gpu_detail.as_ref().and_then(|gpu| gpu.cuda_version.clone()) {
        Some(version) => {
            let variant = cuda_variant_for(&version);
            EnvironmentCheck::pass(
                "cuda-driver",
                "CUDA Driver 能力",
                format!("驱动报告 CUDA {version} → 安装 {variant}"),
                "nvidia-smi",
            )
        }
        None => EnvironmentCheck::warn(
            "cuda-driver",
            "CUDA Driver 能力",
            "nvidia-smi 未报告 CUDA 版本，将按官方回退策略选择 cu128；若安装失败请先更新 NVIDIA 驱动。",
            "nvidia-smi",
        ),
    });

    let disks = hardware::list_disks();
    checks.push(if disks.is_empty() {
        EnvironmentCheck::unknown(
            "disk-space",
            "磁盘空间",
            "未能枚举本地磁盘；目录选择前无法预估剩余空间。",
            "Win32_LogicalDisk",
        )
    } else {
        let system = disks.iter().find(|disk| disk.is_system);
        let summary = disks
            .iter()
            .map(|disk| {
                format!(
                    "{} {} / 剩余 {}",
                    disk.root,
                    disk.label.clone().unwrap_or_else(|| "本地磁盘".to_string()),
                    format_bytes(disk.free_bytes)
                )
            })
            .collect::<Vec<_>>()
            .join("；");
        let enough = disks.iter().any(|disk| !disk.is_system && disk.free_bytes >= 20 * 1024 * 1024 * 1024);
        if enough {
            EnvironmentCheck::pass("disk-space", "磁盘空间", summary, "Win32_LogicalDisk")
        } else if system.map(|d| d.free_bytes >= 20 * 1024 * 1024 * 1024).unwrap_or(false) {
            EnvironmentCheck::warn(
                "disk-space",
                "磁盘空间",
                format!("{summary}。没有剩余 20 GiB 以上的非系统盘；模型与缓存建议放在外接盘或先清理空间。"),
                "Win32_LogicalDisk",
            )
        } else {
            EnvironmentCheck::warn(
                "disk-space",
                "磁盘空间",
                format!("{summary}。可用空间不足以容纳 Tela 运行时与模型权重（模型通常数十 GB）。"),
                "Win32_LogicalDisk",
            )
        }
    });

    let model_dir = settings::resolved_model_dir(db, &default_model_dir(app))
        .map(|(dir, _)| dir)
        .unwrap_or_else(|_| default_model_dir(app));
    checks.push(model_check(&model_dir));

    Ok(PreflightReport {
        os_name: base.os_name,
        os_version: windows_version,
        arch: base.arch,
        app_version: base.app_version,
        cpu,
        gpu: gpu_detail,
        disks,
        checks,
        system_drive: std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string()),
        detected_at: now(),
    })
}

impl EnvironmentCheck {
    fn with_message_if(mut self, message: String) -> Self {
        self.message = Some(message);
        self
    }
}

fn model_check(model_dir: &Path) -> EnvironmentCheck {
    let found = scan_models(model_dir);
    let checkpoints = found
        .iter()
        .filter(|path| path.to_string_lossy().contains("diffusion_models"))
        .count();
    if checkpoints > 0 {
        EnvironmentCheck::pass(
            "models",
            "模型权重",
            format!("{} / 已发现 {checkpoints} 个 diffusion_models 检查点", model_dir.display()),
            "filesystem-scan",
        )
    } else if model_dir.exists() {
        EnvironmentCheck::warn(
            "models",
            "模型权重",
            format!(
                "模型目录 {} 内没有 diffusion_models 检查点。Tela Runtime 可以安装，但在安装权重前不能生成视频。",
                model_dir.display()
            ),
            "filesystem-scan",
        )
    } else {
        EnvironmentCheck::unknown(
            "models",
            "模型权重",
            format!(
                "当前配置的模型目录尚不存在：{}。安装权重前无法生成视频；可在第三步改到非系统盘。",
                model_dir.display()
            ),
            "filesystem-scan",
        )
    }
}

/// 扫描 `$TELA_MODELS` 官方布局中的权重文件（只读，不创建目录）。
pub fn scan_models(model_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for sub in ["diffusion_models", "text_encoders", "vae", "loras"] {
        let dir = model_dir.join(sub);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("safetensors"))
                    .unwrap_or(false)
            {
                out.push(path);
            }
        }
    }
    out
}

pub fn default_model_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("models"))
        .unwrap_or_else(|_| std::env::temp_dir().join("framedeck").join("models"))
}

// ---------------------------------------------------------------------------
// 第三步：目录
// ---------------------------------------------------------------------------

/// 推荐目录：优先空间充足的非系统盘；只有 C 盘时退回 C 盘并由前端要求明确确认。
pub fn default_directories(preflight: &PreflightReport) -> SetupDirectories {
    let system = preflight.system_drive.trim_end_matches('\\').to_string();
    let best = preflight
        .disks
        .iter()
        .filter(|disk| !disk.is_system)
        .max_by_key(|disk| disk.free_bytes)
        .map(|disk| disk.root.clone())
        .unwrap_or(system);

    let project_root = if best.eq_ignore_ascii_case("C:") {
        "C:\\FrameDeck".to_string()
    } else {
        format!("{best}\\FrameDeck")
    };
    let data_root = if best.eq_ignore_ascii_case("C:") {
        "C:\\FrameDeckData".to_string()
    } else {
        format!("{best}\\FrameDeckData")
    };

    SetupDirectories {
        project_dir: format!("{project_root}\\Projects"),
        assets_dir: format!("{data_root}\\Assets"),
        exports_dir: format!("{data_root}\\Exports"),
        cache_dir: format!("{data_root}\\Cache"),
        tela_dir: format!("{project_root}\\Runtime\\Tela"),
        model_dir: format!("{data_root}\\Models"),
    }
}

pub fn inspect_directory(path: &str) -> Result<DirectoryInspection, AppError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(invalid("目录不能为空。"));
    }
    let path = PathBuf::from(trimmed);
    let system_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let is_system_drive = trimmed
        .to_ascii_uppercase()
        .starts_with(&system_drive.to_ascii_uppercase());

    let exists = path.exists();
    let is_dir = path.is_dir();
    let writable = if exists && is_dir {
        probe_writable(&path)
    } else {
        false
    };

    let parent_writable = if exists {
        None
    } else {
        first_existing_parent(&path).map(|parent| probe_writable(&parent))
    };

    let free_bytes = hardware::free_space_for(&path);
    let has_existing_content = exists
        && is_dir
        && fs::read_dir(&path)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false);

    let message = if exists && !is_dir {
        Some("该路径是文件，不是文件夹。".to_string())
    } else if exists && !writable {
        Some("目录存在但不可写，请检查 Windows 权限或选择其他位置。".to_string())
    } else if !exists && parent_writable == Some(false) {
        Some("目标目录不存在，且所在磁盘的上级目录不可写，无法创建。".to_string())
    } else if is_system_drive {
        Some("该目录位于系统盘。Tela 运行时、模型与缓存可能占用数十 GB，建议选择其他磁盘。".to_string())
    } else {
        None
    };

    Ok(DirectoryInspection {
        path: trimmed.to_string(),
        exists,
        is_dir,
        writable,
        is_system_drive,
        free_bytes,
        has_existing_content,
        parent_writable,
        message,
    })
}

/// 保存配置前逐项目校验。C 盘只有在 `allow_system_drive` 为 true 且明确警告时才接受。
pub fn save_directories(
    db: &Database,
    dirs: &SetupDirectories,
    allow_system_drive: bool,
) -> Result<SetupSaveResult, AppError> {
    let mut warnings = Vec::new();
    let mut blocked = false;

    for (label, path) in directory_entries(dirs) {
        let inspection = inspect_directory(&path)?;
        if inspection.is_system_drive {
            if allow_system_drive {
                warnings.push(format!(
                    "{label}位于系统盘 {}。模型与缓存增长后可能挤占系统空间。",
                    inspection.path
                ));
            } else {
                blocked = true;
                warnings.push(format!(
                    "{label}位于系统盘，默认不允许部署。请选择其他磁盘，或在明确风险后勾选“仍使用系统盘”。"
                ));
            }
        }
        if !inspection.exists && inspection.parent_writable == Some(false) {
            blocked = true;
            warnings.push(format!("{label}无法创建：上级目录不可写。"));
        }
        if inspection.exists && !inspection.writable {
            blocked = true;
            warnings.push(format!("{label}不可写：{}。", inspection.path));
        }
    }

    if blocked {
        return Ok(SetupSaveResult {
            config: load_config(db).unwrap_or_else(|_| empty_config(dirs)),
            directories: Vec::new(),
            blocked: true,
            warnings,
        });
    }

    let mut creations = Vec::new();
    for (label, path) in directory_entries(dirs) {
        let path_buf = PathBuf::from(&path);
        let existed = path_buf.exists();
        let result = fs::create_dir_all(&path_buf);
        let writable = result.is_ok() && probe_writable(&path_buf);
        creations.push(DirectoryCreation {
            path: path.clone(),
            created: !existed && result.is_ok(),
            existed,
            writable,
            error: result.err().map(|e| format!("{label}创建失败：{e}")),
        });
    }

    if creations.iter().any(|item| !item.writable) {
        let failed: Vec<String> = creations
            .iter()
            .filter(|item| !item.writable)
            .map(|item| item.path.clone())
            .collect();
        return Ok(SetupSaveResult {
            config: empty_config(dirs),
            directories: creations,
            blocked: true,
            warnings: vec![format!("以下目录无法写入：{}", failed.join("、"))],
        });
    }

    write_string(db, settings_repo::keys::SETUP_PROJECT_DIR, Some(&dirs.project_dir))?;
    write_string(db, settings_repo::keys::SETUP_ASSETS_DIR, Some(&dirs.assets_dir))?;
    write_string(db, settings_repo::keys::SETUP_EXPORTS_DIR, Some(&dirs.exports_dir))?;
    write_string(db, settings_repo::keys::SETUP_CACHE_DIR, Some(&dirs.cache_dir))?;
    write_string(db, settings_repo::keys::SETUP_TELA_DIR, Some(&dirs.tela_dir))?;
    // 与「模型与引擎」页共用同一个键，避免两处显示不同目录
    write_string(db, settings_repo::keys::MODEL_DIR, Some(&dirs.model_dir))?;
    write_string(db, settings_repo::keys::SETUP_UPDATED_AT, Some(&now()))?;

    tracing::info!(
        project = %dirs.project_dir,
        models = %dirs.model_dir,
        tela = %dirs.tela_dir,
        "首次引导目录已保存"
    );

    Ok(SetupSaveResult {
        config: load_config(db)?,
        directories: creations,
        blocked: false,
        warnings,
    })
}

fn directory_entries(dirs: &SetupDirectories) -> [(&'static str, String); 6] {
    [
        ("项目目录", dirs.project_dir.clone()),
        ("资源库", dirs.assets_dir.clone()),
        ("视频导出", dirs.exports_dir.clone()),
        ("临时缓存", dirs.cache_dir.clone()),
        ("Tela 运行目录", dirs.tela_dir.clone()),
        ("Tela 模型目录", dirs.model_dir.clone()),
    ]
}

pub fn load_config(db: &Database) -> Result<SetupConfig, AppError> {
    let mut dirs = SetupDirectories {
        project_dir: String::new(),
        assets_dir: String::new(),
        exports_dir: String::new(),
        cache_dir: String::new(),
        tela_dir: String::new(),
        model_dir: String::new(),
    };

    // 没有保存过时，dirs 保持空，由前端用 preflight 推荐的默认值填充
    dirs.project_dir = read_string(db, settings_repo::keys::SETUP_PROJECT_DIR)?.unwrap_or_default();
    dirs.assets_dir = read_string(db, settings_repo::keys::SETUP_ASSETS_DIR)?.unwrap_or_default();
    dirs.exports_dir = read_string(db, settings_repo::keys::SETUP_EXPORTS_DIR)?.unwrap_or_default();
    dirs.cache_dir = read_string(db, settings_repo::keys::SETUP_CACHE_DIR)?.unwrap_or_default();
    dirs.tela_dir = read_string(db, settings_repo::keys::SETUP_TELA_DIR)?.unwrap_or_default();
    dirs.model_dir = read_string(db, settings_repo::keys::MODEL_DIR)?.unwrap_or_default();

    let tela_exe = read_engine_path(db)?;
    Ok(SetupConfig {
        directories: dirs,
        tela_exe,
        tela_version: read_string(db, settings_repo::keys::SETUP_TELA_VERSION)?,
        tela_source: read_string(db, settings_repo::keys::SETUP_TELA_SOURCE)?,
        completed_at: read_string(db, settings_repo::keys::SETUP_COMPLETED_AT)?,
        updated_at: read_string(db, settings_repo::keys::SETUP_UPDATED_AT)?,
    })
}

/// 只由「完成并进入」调用；写入时间戳表示引导正式结束。
pub fn complete_setup(db: &Database) -> Result<SetupConfig, AppError> {
    write_string(db, settings_repo::keys::SETUP_COMPLETED_AT, Some(&now()))?;
    write_string(db, settings_repo::keys::SETUP_UPDATED_AT, Some(&now()))?;
    tracing::info!("首次引导已完成");
    load_config(db)
}

/// 允许用户显式重跑引导（设置页入口使用）。
pub fn reset_setup(db: &Database) -> Result<SetupConfig, AppError> {
    write_string(db, settings_repo::keys::SETUP_COMPLETED_AT, None)?;
    load_config(db)
}

fn empty_config(dirs: &SetupDirectories) -> SetupConfig {
    SetupConfig {
        directories: dirs.clone(),
        tela_exe: None,
        tela_version: None,
        tela_source: None,
        completed_at: None,
        updated_at: None,
    }
}

fn read_engine_path(db: &Database) -> Result<Option<String>, AppError> {
    let raw = db.with_conn(|conn| settings_repo::get(conn, settings_repo::keys::ENGINE_TELA_PATH))?;
    match raw {
        Some(json) => serde_json::from_str::<Option<String>>(&json)
            .map_err(|e| AppError::database("引擎路径配置已损坏", e.to_string())),
        None => Ok(None),
    }
}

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
        None => db.with_conn(|conn| settings_repo::remove(conn, key)).map(|_| ()),
    }
}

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

fn first_existing_parent(path: &Path) -> Option<PathBuf> {
    let mut current = path.parent();
    while let Some(candidate) = current {
        if candidate.exists() {
            return Some(candidate.to_path_buf());
        }
        current = candidate.parent();
    }
    None
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

// ---------------------------------------------------------------------------
// 第二步：官方发布包与部署
// ---------------------------------------------------------------------------

/// 官方 install.ps1 的变体规则：驱动 CUDA ≥ 13 → cu134，其余 → cu128。
pub fn cuda_variant_for(cuda_version: &str) -> &'static str {
    let major = cuda_version
        .trim()
        .split('.')
        .next()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    if major >= 13 {
        "cu134"
    } else {
        "cu128"
    }
}

/// 读取 `nvidia-smi` 头部报告的 CUDA 版本（与 install.ps1 同源）。
///
/// 注意：`nvidia-smi` 第一行是日期，CUDA 版本在带边框的头部行里，必须逐行扫描；
/// 617+ 驱动还可能输出 `CUDA UMD Version: N/A`，此时返回 None 交给官方回退策略。
pub fn driver_cuda_version() -> Option<String> {
    let smi = find_nvidia_smi()?;
    let output = hidden_command(smi).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_smi_cuda(&text)
}

fn parse_smi_cuda(text: &str) -> Option<String> {
    text.lines().find_map(hardware::parse_cuda_version)
}

fn find_nvidia_smi() -> Option<PathBuf> {
    if let Some(root) = std::env::var_os("SystemRoot") {
        let direct = Path::new(&root).join("System32").join("nvidia-smi.exe");
        if direct.is_file() {
            return Some(direct);
        }
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        let fallback = Path::new(&program_files)
            .join("NVIDIA Corporation")
            .join("NVSMI")
            .join("nvidia-smi.exe");
        if fallback.is_file() {
            return Some(fallback);
        }
    }
    find_in_path("nvidia-smi.exe")
}

fn curl_exe() -> Option<PathBuf> {
    if let Some(root) = std::env::var_os("SystemRoot") {
        let direct = Path::new(&root).join("System32").join("curl.exe");
        if direct.is_file() {
            return Some(direct);
        }
    }
    find_in_path("curl.exe")
}

fn tar_exe() -> Option<PathBuf> {
    if let Some(root) = std::env::var_os("SystemRoot") {
        let direct = Path::new(&root).join("System32").join("tar.exe");
        if direct.is_file() {
            return Some(direct);
        }
    }
    find_in_path("tar.exe")
}

/// 解析官方最新发布包。
///
/// 首选 GitHub API 取真实资产名与大小；API 失败（限流/网络）时退回官方
/// `releases/latest/download/<asset>` 直链，并把大小留空，前端显示不确定进度，
/// 不编造百分比。
pub fn resolve_release(force_variant: Option<&str>) -> Result<TelaRelease, AppError> {
    let mut notes = Vec::new();

    let (variant, source, cuda_version) = match force_variant
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(value) => {
            let value = value.to_ascii_lowercase();
            if value != "cu134" && value != "cu128" {
                return Err(invalid("CUDA 变体只能是 cu134 或 cu128。"));
            }
            (value, "explicit".to_string(), driver_cuda_version())
        }
        None => match driver_cuda_version() {
            Some(version) => (
                cuda_variant_for(&version).to_string(),
                "driver-cuda".to_string(),
                Some(version),
            ),
            None => {
                notes.push(
                    "nvidia-smi 未报告 CUDA 版本，按官方回退策略选择 cu128。若运行失败请更新 NVIDIA 驱动。"
                        .to_string(),
                );
                ("cu128".to_string(), "official-fallback".to_string(), None)
            }
        },
    };

    let asset_name = format!("tela-windows-x86_64-{variant}.zip");
    let direct_url = format!(
        "https://github.com/sfumato-ai/tela/releases/latest/download/{asset_name}"
    );

    match query_latest_release(&asset_name) {
        Ok((tag, size, published, url, route_note)) => {
            notes.extend(route_note);
            Ok(TelaRelease {
                tag,
                asset_name,
                download_url: url,
                size_bytes: size,
                published_at: published,
                cuda_variant: variant,
                cuda_source: source,
                cuda_version,
                notes,
            })
        }
        Err(error) => {
            notes.push(format!(
                "GitHub API 查询失败（{}），已退回官方 latest 直链；文件大小未知，下载进度按不确定态展示。",
                error.message
            ));
            Ok(TelaRelease {
                tag: "latest".to_string(),
                asset_name,
                download_url: direct_url,
                size_bytes: None,
                published_at: None,
                cuda_variant: variant,
                cuda_source: source,
                cuda_version,
                notes,
            })
        }
    }
}

fn query_latest_release(
    asset_name: &str,
) -> Result<(String, Option<u64>, Option<String>, String, Vec<String>), AppError> {
    let curl = curl_exe().ok_or_else(|| {
        AppError::new(ErrorCode::AppInternal, "系统缺少 curl.exe，无法访问 GitHub。")
            .with_action(ErrorAction::ViewLogs)
    })?;

    // 系统代理可能来自 WinINET 注册表，但代理进程未必在运行。先按配置走，
    // 失败后自动直连重试一次；两条路径都失败才回报错误，避免把可直连的网络误判为断网。
    let mut notes = Vec::new();
    let proxied = crate::services::models::http::effective_proxy();
    let mut attempts: Vec<Option<String>> = Vec::new();
    if proxied.is_some() {
        attempts.push(proxied.clone());
        attempts.push(None);
    } else {
        attempts.push(None);
    }

    let mut last_error = None;
    for (index, proxy) in attempts.iter().enumerate() {
        let mut command = hidden_command(curl.clone());
        command.args([
            "-sS",
            "-L",
            "--fail",
            "--connect-timeout",
            "20",
            "--max-time",
            "40",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: FrameDeck-Setup",
            "https://api.github.com/repos/sfumato-ai/tela/releases/latest",
        ]);
        if let Some(proxy) = proxy {
            command.arg("--proxy").arg(proxy);
        }

        match command.output() {
            Ok(output) if output.status.success() => {
                if index > 0 && proxied.is_some() {
                    notes.push(
                        "系统代理连接失败，已自动改为直连 GitHub 完成查询；如需代理请在设置中检查代理地址。"
                            .to_string(),
                    );
                }
                let value: Value = serde_json::from_slice(&output.stdout).map_err(|e| {
                    AppError::internal(format!("GitHub API 返回了无法解析的 JSON：{e}"))
                })?;
                let tag = value
                    .get("tag_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("latest")
                    .to_string();
                let published = value
                    .get("published_at")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);

                let asset = value
                    .get("assets")
                    .and_then(|v| v.as_array())
                    .and_then(|assets| {
                        assets.iter().find(|asset| {
                            asset.get("name").and_then(|v| v.as_str()) == Some(asset_name)
                        })
                    })
                    .ok_or_else(|| {
                        AppError::new(
                            ErrorCode::EngineNotFound,
                            format!(
                                "官方最新发布中没有 {asset_name} 资产，可能尚未发布该 CUDA 变体。"
                            ),
                        )
                        .with_action(ErrorAction::Retry)
                    })?;

                let size = asset.get("size").and_then(|v| v.as_u64());
                let url = asset
                    .get("browser_download_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                if url.is_empty() {
                    return Err(AppError::internal("发布资产缺少下载地址。"));
                }
                return Ok((tag, size, published, url, notes));
            }
            Ok(output) => {
                last_error = Some(format!(
                    "curl 退出码 {:?}：{}",
                    output.status.code(),
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            Err(error) => {
                last_error = Some(format!("无法启动 curl：{error}"));
            }
        }
    }

    Err(AppError::new(
        ErrorCode::AppInternal,
        format!(
            "GitHub API 返回失败：{}",
            last_error.unwrap_or_else(|| "未知网络错误".to_string())
        ),
    ))
}

fn apply_proxy(command: &mut Command) {
    if let Some(proxy) = crate::services::models::http::effective_proxy() {
        command.args(["--proxy", &proxy]);
    }
}

pub struct InstallRequest {
    pub install_dir: String,
    pub force_variant: Option<String>,
    pub allow_system_drive: bool,
    pub acknowledge_unsupported: bool,
}

/// 启动部署任务，立即返回 job_id；所有真实进度通过 `setup:install` 事件推送。
pub fn start_install(app: AppHandle, db: std::sync::Arc<Database>, request: InstallRequest) -> Result<String, AppError> {
    // 先把所有前置校验做完，再占用单任务槽；否则校验失败会把槽永久占住
    if INSTALL_RUNNING.load(Ordering::SeqCst) {
        return Err(AppError::new(
            ErrorCode::AppInvalidArgument,
            "已有部署任务在进行，请等待完成或先取消。",
        ));
    }

    if request.install_dir.trim().is_empty() {
        return Err(invalid("请先选择 Tela 安装目录。"));
    }

    let inspection = inspect_directory(&request.install_dir)?;
    if inspection.is_system_drive && !request.allow_system_drive {
        return Err(invalid(
            "默认不允许把 Tela 部署到系统盘。请选择其他磁盘，或在确认风险后允许使用系统盘。",
        ));
    }
    if inspection.exists && !inspection.is_dir {
        return Err(invalid("安装位置是一个文件，请选择文件夹。"));
    }

    if let Some(gpu) = hardware::detect_gpu_detail() {
        if gpu.supported == Some(false) && !request.acknowledge_unsupported {
            return Err(AppError::new(
                ErrorCode::EngineCapabilityMissing,
                format!("当前 GPU 不在 Tela 官方支持范围内：{}。", gpu.support_note),
            ));
        }
    }

    if INSTALL_RUNNING.swap(true, Ordering::SeqCst) {
        return Err(AppError::new(
            ErrorCode::AppInvalidArgument,
            "已有部署任务在进行，请等待完成或先取消。",
        ));
    }
    INSTALL_CANCEL.store(false, Ordering::SeqCst);

    let job_id = format!("tela-{}", JOB_SEQ.fetch_add(1, Ordering::SeqCst));
    let job = job_id.clone();

    std::thread::spawn(move || {
        let mut reporter = Reporter {
            app: app.clone(),
            job_id: job,
            last_emit: Instant::now(),
        };

        let result = run_install(&app, &db, &request, &mut reporter);
        match result {
            Ok(done) => reporter.finish(done.0, done.1, done.2, done.3),
            Err(InstallFailure::Cancelled) => {
                reporter.emit(InstallPhase::Cancelled, None, 0, None, None, None);
            }
            Err(InstallFailure::Error(error)) => {
                tracing::warn!(code = %error.code, message = %error.message, "Tela 部署失败");
                reporter.emit(
                    InstallPhase::Failed,
                    None,
                    0,
                    None,
                    None,
                    Some(format!("{}：{}", error.message, error.detail.unwrap_or_default())),
                );
            }
        }
        INSTALL_RUNNING.store(false, Ordering::SeqCst);
    });

    Ok(job_id)
}

#[derive(Debug)]
enum InstallFailure {
    Cancelled,
    Error(AppError),
}

impl From<AppError> for InstallFailure {
    fn from(error: AppError) -> Self {
        InstallFailure::Error(error)
    }
}

struct Reporter {
    app: AppHandle,
    job_id: String,
    last_emit: Instant,
}

impl Reporter {
    fn emit(
        &mut self,
        phase: InstallPhase,
        percent: Option<f64>,
        downloaded: u64,
        total: Option<u64>,
        speed: Option<u64>,
        error: Option<String>,
    ) {
        let payload = InstallProgress {
            job_id: self.job_id.clone(),
            phase,
            percent,
            downloaded_bytes: downloaded,
            total_bytes: total,
            bytes_per_second: speed,
            message: None,
            error,
            install_dir: None,
            tela_exe: None,
            version: None,
            doctor_ok: None,
        };
        if let Err(err) = self.app.emit(INSTALL_EVENT, &payload) {
            tracing::warn!(error = %err, "推送部署进度失败");
        }
        self.last_emit = Instant::now();
    }

    fn progress(
        &mut self,
        phase: InstallPhase,
        percent: Option<f64>,
        downloaded: u64,
        total: Option<u64>,
        speed: Option<u64>,
        message: Option<String>,
    ) {
        let payload = InstallProgress {
            job_id: self.job_id.clone(),
            phase,
            percent,
            downloaded_bytes: downloaded,
            total_bytes: total,
            bytes_per_second: speed,
            message,
            error: None,
            install_dir: None,
            tela_exe: None,
            version: None,
            doctor_ok: None,
        };
        if let Err(err) = self.app.emit(INSTALL_EVENT, &payload) {
            tracing::warn!(error = %err, "推送部署进度失败");
        }
        self.last_emit = Instant::now();
    }

    fn finish(
        &mut self,
        install_dir: String,
        tela_exe: String,
        version: Option<String>,
        doctor_ok: bool,
    ) {
        let payload = InstallProgress {
            job_id: self.job_id.clone(),
            phase: InstallPhase::Done,
            percent: Some(100.0),
            downloaded_bytes: 0,
            total_bytes: None,
            bytes_per_second: None,
            message: Some(if doctor_ok {
                "Tela 已安装，--help 与 doctor 均通过".to_string()
            } else {
                "Tela 已安装且 --help 通过，但 doctor 未通过；请查看诊断详情".to_string()
            }),
            error: None,
            install_dir: Some(install_dir),
            tela_exe: Some(tela_exe),
            version,
            doctor_ok: Some(doctor_ok),
        };
        if let Err(err) = self.app.emit(INSTALL_EVENT, &payload) {
            tracing::warn!(error = %err, "推送部署完成事件失败");
        }
    }
}

fn run_install(
    app: &AppHandle,
    db: &Database,
    request: &InstallRequest,
    reporter: &mut Reporter,
) -> Result<(String, String, Option<String>, bool), InstallFailure> {
    reporter.emit(InstallPhase::Resolving, None, 0, None, None, None);
    let release = resolve_release(request.force_variant.as_deref())?;
    tracing::info!(
        tag = %release.tag,
        asset = %release.asset_name,
        variant = %release.cuda_variant,
        "解析到 Tela 官方发布包"
    );

    if INSTALL_CANCEL.load(Ordering::SeqCst) {
        return Err(InstallFailure::Cancelled);
    }

    let install_dir = PathBuf::from(request.install_dir.trim());
    fs::create_dir_all(&install_dir).map_err(|e| {
        AppError::new(
            ErrorCode::AppPermissionDenied,
            format!("无法创建安装目录：{}", install_dir.display()),
        )
        .with_detail(e.to_string())
    })?;

    let temp_dir = std::env::temp_dir().join(format!("framedeck-tela-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&temp_dir).map_err(|e| {
        AppError::internal(format!("无法创建临时目录：{}", temp_dir.display())).with_detail(e.to_string())
    })?;
    let archive = temp_dir.join(&release.asset_name);

    let download_result = download_archive(&release, &archive, reporter);
    if let Err(error) = download_result {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(error);
    }

    reporter.emit(InstallPhase::Verifying, Some(100.0), file_size(&archive), release.size_bytes, None, None);

    if INSTALL_CANCEL.load(Ordering::SeqCst) {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(InstallFailure::Cancelled);
    }

    verify_archive(&archive, &release.asset_name)?;

    reporter.emit(InstallPhase::Extracting, None, file_size(&archive), release.size_bytes, None, None);
    extract_archive(&archive, &install_dir)?;

    reporter.emit(InstallPhase::CheckingBinary, None, 0, None, None, None);
    let exe = locate_installed_binary(&install_dir).ok_or_else(|| {
        AppError::new(
            ErrorCode::EngineNotFound,
            "解压完成但未找到 tela.exe；官方包结构可能已变化，请手动检查安装目录。",
        )
    })?;

    let help = run_capture_timeout(&exe, &["--help"], Duration::from_secs(30));
    if !help.map(|out| out.success()).unwrap_or(false) {
        return Err(InstallFailure::Error(
            AppError::new(
                ErrorCode::EngineStartFailed,
                "tela.exe 无法正常执行 --help，安装文件可能损坏或缺少运行库。",
            )
            .with_action(ErrorAction::Retry),
        ));
    }

    // doctor 失败不否定安装本身：Runtime 已落盘，但需要把诊断结果如实上报
    let doctor = run_capture_timeout(&exe, &["doctor", "--json"], Duration::from_secs(120));
    let mut version = None;
    let mut doctor_ok = false;
    if let Some(out) = doctor {
        doctor_ok = out.success();
        version = parse_version_from_json(&out.stdout).or_else(|| parse_version_from_text(&out.stdout));
        if !doctor_ok {
            tracing::warn!(stderr = %out.stderr.chars().take(500).collect::<String>(), "tela doctor 未通过");
        }
    }
    if version.is_none() {
        // doctor 没有给版本时，再用官方支持的 --version 读取；失败则保持 None
        if let Some(out) = run_capture_timeout(&exe, &["--version"], Duration::from_secs(15)) {
            version = parse_version_from_text(&out.stdout).or_else(|| parse_version_from_text(&out.stderr));
        }
    }

    reporter.emit(InstallPhase::Registering, None, 0, None, None, None);
    settings::save_engine_path(db, "", Some(exe.display().to_string()))
        .map_err(InstallFailure::Error)?;
    if let Some(version) = &version {
        write_string(db, settings_repo::keys::SETUP_TELA_VERSION, Some(version))
            .map_err(InstallFailure::Error)?;
    }
    write_string(db, settings_repo::keys::SETUP_TELA_SOURCE, Some("downloaded"))
        .map_err(InstallFailure::Error)?;
    write_string(db, settings_repo::keys::SETUP_TELA_DIR, Some(&install_dir.display().to_string()))
        .map_err(InstallFailure::Error)?;
    write_string(db, settings_repo::keys::SETUP_UPDATED_AT, Some(&now()))
        .map_err(InstallFailure::Error)?;

    let _ = fs::remove_dir_all(&temp_dir);

    // 记录真实安装日志，供诊断包读取
    if let Ok(log_dir) = app.path().app_log_dir() {
        let _ = fs::create_dir_all(&log_dir);
        let _ = fs::write(
            log_dir.join("tela-install.log"),
            format!(
                "time={}\nasset={}\nurl={}\ninstall_dir={}\nexe={}\ndoctor_ok={}\nversion={:?}\n",
                now(),
                release.asset_name,
                release.download_url,
                install_dir.display(),
                exe.display(),
                doctor_ok,
                version
            ),
        );
    }

    tracing::info!(exe = %exe.display(), version = ?version, doctor_ok, "Tela 部署完成");
    Ok((
        install_dir.display().to_string(),
        exe.display().to_string(),
        version,
        doctor_ok,
    ))
}

fn download_archive(
    release: &TelaRelease,
    archive: &Path,
    reporter: &mut Reporter,
) -> Result<(), InstallFailure> {
    let curl = curl_exe().ok_or_else(|| {
        InstallFailure::Error(AppError::new(
            ErrorCode::AppInternal,
            "系统缺少 curl.exe，无法下载 Tela。",
        ))
    })?;

    let mut command = hidden_command(curl.clone());
    command.args([
        "-L",
        "--fail",
        "--retry",
        "2",
        "--retry-delay",
        "2",
        "--connect-timeout",
        "20",
        "--silent",
        "--show-error",
        "--output",
    ]);
    command.arg(archive);
    command.arg(&release.download_url);

    // 代理预检：系统代理进程可能已经退出，但注册表仍保留配置。先用 HEAD 探测，
    // 代理不可用时切直连，避免 600 MB 下载在第一步就必然失败。
    if let Some(proxy) = crate::services::models::http::effective_proxy() {
        let mut probe = hidden_command(curl);
        probe.args([
            "-sS",
            "-L",
            "--fail",
            "--head",
            "--connect-timeout",
            "8",
            "--max-time",
            "12",
        ]);
        probe.arg(&release.download_url);
        probe.arg("--proxy").arg(&proxy);
        let reachable = matches!(probe.output(), Ok(output) if output.status.success());
        if reachable {
            command.arg("--proxy").arg(proxy);
        } else {
            reporter.progress(
                InstallPhase::Downloading,
                Some(0.0),
                file_size(archive),
                release.size_bytes,
                None,
                Some("系统代理不可用，已自动切换为直连下载。".to_string()),
            );
        }
    }

    let mut child = command.spawn().map_err(|e| {
        InstallFailure::Error(
            AppError::new(ErrorCode::AppInternal, "无法启动下载进程。").with_detail(e.to_string()),
        )
    })?;

    let started = Instant::now();
    let mut last_bytes = 0u64;
    let mut last_sample = Instant::now();
    let mut last_speed = None;

    loop {
        if INSTALL_CANCEL.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(InstallFailure::Cancelled);
        }

        match child.try_wait() {
            Ok(Some(status)) => {
                let downloaded = file_size(archive);
                if !status.success() {
                    return Err(InstallFailure::Error(
                        AppError::new(
                            ErrorCode::AppInternal,
                            "Tela 安装包下载失败。请检查网络或代理设置后重试；也可以手动下载 ZIP 后选择本地安装包。",
                        )
                        .with_detail(format!("curl 退出码：{:?}", status.code()))
                        .retryable()
                        .with_action(ErrorAction::Retry),
                    ));
                }
                if let Some(expected) = release.size_bytes {
                    if downloaded != expected {
                        return Err(InstallFailure::Error(
                            AppError::new(
                                ErrorCode::ModelCorrupt,
                                "下载文件大小与官方发布不一致，安装包可能不完整。",
                            )
                            .with_detail(format!("期望 {expected} 字节，实际 {downloaded} 字节"))
                            .retryable(),
                        ));
                    }
                }
                reporter.emit(
                    InstallPhase::Downloading,
                    Some(100.0),
                    downloaded,
                    release.size_bytes,
                    last_speed,
                    None,
                );
                return Ok(());
            }
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                return Err(InstallFailure::Error(AppError::internal(format!(
                    "等待下载进程失败：{error}"
                ))));
            }
        }

        let downloaded = file_size(archive);
        if last_sample.elapsed() >= Duration::from_millis(500) {
            let delta = downloaded.saturating_sub(last_bytes);
            let speed = (delta as f64 / last_sample.elapsed().as_secs_f64()) as u64;
            last_speed = Some(speed);
            last_bytes = downloaded;
            last_sample = Instant::now();
        }

        let percent = release
            .size_bytes
            .filter(|total| *total > 0)
            .map(|total| (downloaded as f64 / total as f64 * 100.0).min(99.9));

        reporter.progress(
            InstallPhase::Downloading,
            percent,
            downloaded,
            release.size_bytes,
            last_speed,
            Some(format!(
                "已下载 {} / {}，用时 {:.0}s",
                format_bytes(downloaded),
                release
                    .size_bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "未知大小".to_string()),
                started.elapsed().as_secs_f64()
            )),
        );

        std::thread::sleep(Duration::from_millis(250));
    }
}

fn verify_archive(archive: &Path, asset_name: &str) -> Result<(), InstallFailure> {
    let meta = fs::metadata(archive).map_err(|e| {
        InstallFailure::Error(AppError::internal(format!("无法读取下载文件：{e}")))
    })?;
    if meta.len() < 1024 * 1024 {
        return Err(InstallFailure::Error(
            AppError::new(ErrorCode::ModelCorrupt, "下载的安装包过小，可能不是有效的 ZIP。")
                .with_detail(format!("{} 字节", meta.len()))
                .retryable(),
        ));
    }

    let tar = tar_exe().ok_or_else(|| {
        InstallFailure::Error(AppError::new(
            ErrorCode::AppInternal,
            "系统缺少 tar.exe（Windows 10 1803+ 自带），无法解压安装包。",
        ))
    })?;
    let output = hidden_command(tar)
        .args(["-tf"])
        .arg(archive)
        .output()
        .map_err(|e| InstallFailure::Error(AppError::internal(format!("无法校验 ZIP：{e}"))))?;
    if !output.status.success() {
        return Err(InstallFailure::Error(
            AppError::new(ErrorCode::ModelCorrupt, format!("{asset_name} 不是有效的 ZIP 文件。"))
                .retryable(),
        ));
    }
    let listing = String::from_utf8_lossy(&output.stdout);
    if !listing
        .lines()
        .any(|line| line.trim().replace('\\', "/").ends_with("tela.exe"))
    {
        return Err(InstallFailure::Error(AppError::new(
            ErrorCode::ModelCorrupt,
            "安装包中没有 tela.exe，官方包结构可能已变化。",
        )));
    }
    Ok(())
}

fn extract_archive(archive: &Path, install_dir: &Path) -> Result<(), InstallFailure> {
    let tar = tar_exe().ok_or_else(|| {
        InstallFailure::Error(AppError::new(ErrorCode::AppInternal, "系统缺少 tar.exe。"))
    })?;
    let output = hidden_command(tar)
        .args(["-xf"])
        .arg(archive)
        .arg("-C")
        .arg(install_dir)
        .output()
        .map_err(|e| InstallFailure::Error(AppError::internal(format!("解压失败：{e}"))))?;
    if !output.status.success() {
        return Err(InstallFailure::Error(
            AppError::new(ErrorCode::AppInternal, "安装包解压失败。")
                .with_detail(String::from_utf8_lossy(&output.stderr).trim().to_string())
                .retryable(),
        ));
    }
    Ok(())
}

/// 官方包把可执行文件放在 `bin/tela.exe`；也兼容直接放在根目录的变体。
pub fn locate_installed_binary(install_dir: &Path) -> Option<PathBuf> {
    for candidate in [
        install_dir.join("bin").join("tela.exe"),
        install_dir.join("tela.exe"),
    ] {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

struct Captured {
    code: Option<i32>,
    timed_out: bool,
    stdout: String,
    stderr: String,
}

impl Captured {
    fn success(&self) -> bool {
        !self.timed_out && self.code == Some(0)
    }
}

/// 带超时的只读执行：输出重定向到临时文件，避免管道写满导致子进程卡死。
fn run_capture_timeout(exe: &Path, args: &[&str], timeout: Duration) -> Option<Captured> {
    let dir = std::env::temp_dir().join(format!("framedeck-probe-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).ok()?;
    let stdout_path = dir.join("stdout.log");
    let stderr_path = dir.join("stderr.log");
    let stdout = fs::File::create(&stdout_path).ok()?;
    let stderr = fs::File::create(&stderr_path).ok()?;

    let mut command = hidden_command(exe);
    command.args(args).stdout(stdout).stderr(stderr).stdin(Stdio::null());
    let mut child = command.spawn().ok()?;

    let started = Instant::now();
    let mut timed_out = false;
    let mut status = None;
    loop {
        match child.try_wait() {
            Ok(Some(finished)) => {
                status = Some(finished);
                break;
            }
            Ok(None) if started.elapsed() > timeout => {
                timed_out = true;
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(120)),
            Err(_) => break,
        }
    }

    let code = status.and_then(|status| status.code());
    let mut out = String::new();
    let mut err = String::new();
    let _ = fs::File::open(&stdout_path).and_then(|mut f| f.read_to_string(&mut out));
    let _ = fs::File::open(&stderr_path).and_then(|mut f| f.read_to_string(&mut err));
    let _ = fs::remove_dir_all(&dir);

    Some(Captured {
        code,
        timed_out,
        stdout: out,
        stderr: err,
    })
}

fn parse_version_from_json(text: &str) -> Option<String> {
    let value: Value = serde_json::from_str(text.trim()).ok()?;
    for key in ["version", "tela_version", "app_version"] {
        if let Some(version) = value.get(key).and_then(|v| v.as_str()) {
            if !version.trim().is_empty() {
                return Some(version.trim().to_string());
            }
        }
    }
    if let Some(version) = value
        .get("tela")
        .and_then(|t| t.get("version"))
        .and_then(|v| v.as_str())
    {
        return Some(version.trim().to_string());
    }
    None
}

fn parse_version_from_text(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("tela ") {
            let version: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if !version.is_empty() {
                return Some(version);
            }
        }
        if let Some(index) = line.find("version:") {
            let rest = line[index + "version:".len()..].trim();
            if !rest.is_empty() {
                return Some(rest.split_whitespace().next().unwrap_or(rest).to_string());
            }
        }
    }
    None
}

pub fn cancel_install() -> bool {
    if INSTALL_RUNNING.load(Ordering::SeqCst) {
        INSTALL_CANCEL.store(true, Ordering::SeqCst);
        true
    } else {
        false
    }
}

pub fn install_running() -> bool {
    INSTALL_RUNNING.load(Ordering::SeqCst)
}

/// 手动安装包入口：用户从官方 Releases 自行下载 ZIP 后选择本地文件。
/// 走的是与自动安装完全相同的校验、解压、`--help` 检查与登记流程。
pub fn install_from_archive(
    db: &Database,
    archive: &Path,
    install_dir: &str,
    allow_system_drive: bool,
) -> Result<TelaProbe, AppError> {
    if !archive.is_file() {
        return Err(invalid("所选安装包不存在。"));
    }
    let target = inspect_directory(install_dir)?;
    if target.is_system_drive && !allow_system_drive {
        return Err(invalid("默认不允许把 Tela 部署到系统盘。"));
    }

    let asset_name = archive
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "tela.zip".to_string());
    verify_archive(archive, &asset_name).map_err(failure_to_error)?;

    let install_path = PathBuf::from(install_dir.trim());
    fs::create_dir_all(&install_path).map_err(|e| {
        AppError::new(
            ErrorCode::AppPermissionDenied,
            "无法创建 Tela 安装目录。",
        )
        .with_detail(e.to_string())
    })?;
    extract_archive(archive, &install_path).map_err(failure_to_error)?;

    let exe = locate_installed_binary(&install_path).ok_or_else(|| {
        AppError::new(
            ErrorCode::EngineNotFound,
            "解压完成但未找到 tela.exe，安装包结构可能不正确。",
        )
    })?;
    let probe = probe_tela(&exe, "archive")?;
    register_tela(db, &probe, "archive")?;
    tracing::info!(exe = %exe.display(), "已从本地安装包部署 Tela");
    Ok(probe)
}

/// 自动扫描常见安装位置（不执行任何二进制，只做存在性判断）。
pub fn discover_installed() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut push = |path: PathBuf| {
        if path.is_file() && !out.iter().any(|item: &PathBuf| item == &path) {
            out.push(path);
        }
    };

    if let Some(found) = find_in_path("tela.exe") {
        push(found);
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        push(Path::new(&local).join("tela").join("bin").join("tela.exe"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        push(Path::new(&home).join(".tela").join("bin").join("tela.exe"));
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        push(Path::new(&program_files).join("Tela").join("tela.exe"));
    }
    out
}

fn failure_to_error(failure: InstallFailure) -> AppError {
    match failure {
        InstallFailure::Cancelled => invalid("操作已取消。"),
        InstallFailure::Error(error) => error,
    }
}

fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// 已安装 Tela 的定位与健康检查
// ---------------------------------------------------------------------------

/// 校验并探测一个 `tela.exe`：真实执行 `--help`、`doctor --json`、按需 `--version`。
/// 只有 `--help` 成功才算可用；doctor 失败会如实记录但不阻止登记。
pub fn probe_tela(exe: &Path, source: &str) -> Result<TelaProbe, AppError> {
    if !exe.is_file() {
        return Err(invalid(format!("文件不存在：{}", exe.display())));
    }
    let name = exe
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or_default();
    if !name.eq_ignore_ascii_case("tela.exe") {
        return Err(invalid("请选择 tela.exe 文件。"));
    }

    let help = run_capture_timeout(exe, &["--help"], Duration::from_secs(30));
    let help_ok = help.as_ref().map(|out| out.success()).unwrap_or(false);
    if !help_ok {
        let detail = help
            .map(|out| {
                format!(
                    "退出码 {:?}，超时={}，stderr：{}",
                    out.code,
                    out.timed_out,
                    out.stderr.chars().take(300).collect::<String>()
                )
            })
            .unwrap_or_else(|| "无法启动进程".to_string());
        return Err(AppError::new(
            ErrorCode::EngineStartFailed,
            "该 tela.exe 无法正常运行 --help，可能版本不匹配或文件损坏。",
        )
        .with_detail(detail));
    }

    let doctor = run_capture_timeout(exe, &["doctor", "--json"], Duration::from_secs(120));
    let (doctor_ok, doctor_json, doctor_summary, mut version) = match doctor {
        Some(out) => {
            let parsed = serde_json::from_str::<Value>(out.stdout.trim()).ok();
            let version = parsed
                .as_ref()
                .and_then(|value| parse_version_from_json(&value.to_string()))
                .or_else(|| parse_version_from_text(&out.stdout));
            let summary = if out.success() {
                "doctor 执行成功".to_string()
            } else {
                format!(
                    "doctor 退出码 {:?}：{}",
                    out.code,
                    out.stderr
                        .lines()
                        .chain(out.stdout.lines())
                        .find(|line| !line.trim().is_empty())
                        .unwrap_or("无输出")
                        .chars()
                        .take(300)
                        .collect::<String>()
                )
            };
            (out.success(), parsed, Some(summary), version)
        }
        None => (false, None, Some("无法启动 doctor".to_string()), None),
    };

    if version.is_none() {
        if let Some(out) = run_capture_timeout(exe, &["--version"], Duration::from_secs(15)) {
            version = parse_version_from_text(&out.stdout).or_else(|| parse_version_from_text(&out.stderr));
        }
    }

    let install_dir = if exe
        .parent()
        .and_then(|p| p.file_name())
        .map(|name| name.eq_ignore_ascii_case("bin"))
        .unwrap_or(false)
    {
        exe.parent()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| exe.parent().unwrap_or(Path::new("")).to_path_buf())
    } else {
        exe.parent().unwrap_or(Path::new("")).to_path_buf()
    };

    Ok(TelaProbe {
        exe_path: exe.display().to_string(),
        install_dir: install_dir.display().to_string(),
        version,
        help_ok,
        doctor_ok,
        doctor_summary,
        doctor_json,
        source: source.to_string(),
    })
}

/// 登记用户已安装的 Tela：探测通过后写入设置，并记录来源。
pub fn register_tela(db: &Database, probe: &TelaProbe, source: &str) -> Result<(), AppError> {
    settings::save_engine_path(db, "", Some(probe.exe_path.clone()))?;
    write_string(db, settings_repo::keys::SETUP_TELA_SOURCE, Some(source))?;
    write_string(db, settings_repo::keys::SETUP_TELA_DIR, Some(&probe.install_dir))?;
    if let Some(version) = &probe.version {
        write_string(db, settings_repo::keys::SETUP_TELA_VERSION, Some(version))?;
    }
    write_string(db, settings_repo::keys::SETUP_UPDATED_AT, Some(&now()))?;
    Ok(())
}

/// 读取当前登记的可执行文件；没有登记时回退到候选发现（PATH / 常见位置）。
pub fn current_tela_exe(db: &Database) -> Option<PathBuf> {
    if let Ok(Some(path)) = read_engine_path(db) {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    find_in_path("tela.exe")
}

pub fn health(db: &Database, port: Option<u16>) -> TelaHealth {
    let port = port.unwrap_or(DEFAULT_PORT);
    let base_url = format!("http://127.0.0.1:{port}");
    let exe = current_tela_exe(db);
    let model_dir = load_config(db)
        .ok()
        .and_then(|config| {
            if config.directories.model_dir.is_empty() {
                None
            } else {
                Some(PathBuf::from(config.directories.model_dir))
            }
        })
        .unwrap_or_else(|| PathBuf::from(""));

    let scanned = if model_dir.as_os_str().is_empty() {
        Vec::new()
    } else {
        scan_models(&model_dir)
    };
    let checkpoints = scanned
        .iter()
        .filter(|path| {
            path.parent()
                .and_then(|p| p.file_name())
                .map(|name| name.eq_ignore_ascii_case("diffusion_models"))
                .unwrap_or(false)
        })
        .count() as u32;

    let mut health = TelaHealth {
        installed: exe.is_some(),
        running: false,
        version: None,
        base_url: base_url.clone(),
        port,
        gpu: None,
        vram: None,
        service_status: None,
        models: scanned
            .iter()
            .filter_map(|path| path.file_name().map(|name| name.to_string_lossy().to_string()))
            .collect(),
        models_dir: model_dir.display().to_string(),
        models_dir_exists: model_dir.is_dir(),
        checkpoints_found: checkpoints,
        missing: Vec::new(),
        error: None,
        checked_at: now(),
    };

    match http_json(&format!("{base_url}/health"), Duration::from_secs(4)) {
        Ok((status, value)) => {
            health.running = status >= 200 && status < 300;
            health.service_status = value
                .get("status")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| Some(format!("HTTP {status}")));
            health.version = value
                .get("version")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            health.gpu = extract_string(&value, &["gpu", "gpu_name", "device"])
                .or_else(|| extract_nested(&value, "gpu", "name"));
            health.vram = extract_string(&value, &["vram", "vram_total", "vram_mib", "memory"])
                .or_else(|| {
                    value
                        .get("gpu")
                        .and_then(|gpu| gpu.get("vram_mib").or_else(|| gpu.get("vram")))
                        .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| format!("{n} MiB"))))
                });
        }
        Err(error) => {
            health.error = Some(error);
        }
    }

    if health.running {
        if let Ok((status, value)) = http_json(&format!("{base_url}/v1/models"), Duration::from_secs(5)) {
            if (200..300).contains(&status) {
                let ids = extract_model_ids(&value);
                if !ids.is_empty() {
                    // /v1/models 只列出 diffusion_models，作为服务端真实可生成清单
                    health.models = ids;
                }
            }
        }
    }

    if exe.is_none() {
        health.missing.push("尚未安装或登记 Tela Runtime".to_string());
    }
    if !health.running {
        health
            .missing
            .push("Tela 本地服务未运行，无法提交生成任务".to_string());
    }
    if checkpoints == 0 {
        health
            .missing
            .push("缺少 diffusion_models 检查点，当前不能生成视频".to_string());
    }

    health
}

fn extract_string(value: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(item) = value.get(*key) {
            if let Some(text) = item.as_str() {
                return Some(text.to_string());
            }
            if let Some(number) = item.as_u64() {
                return Some(number.to_string());
            }
        }
    }
    None
}

fn extract_nested(value: &Value, outer: &str, inner: &str) -> Option<String> {
    value
        .get(outer)
        .and_then(|v| v.get(inner))
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

fn extract_model_ids(value: &Value) -> Vec<String> {
    let items = value
        .get("data")
        .and_then(|v| v.as_array())
        .or_else(|| value.get("models").and_then(|v| v.as_array()))
        .or_else(|| value.as_array());

    items
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.get("id")
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                        .or_else(|| item.as_str().map(str::to_string))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn is_loopback_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("://127.0.0.1") || lower.contains("://localhost") || lower.contains("://[::1]")
}

fn http_json(url: &str, timeout: Duration) -> Result<(u16, Value), String> {
    let curl = curl_exe().ok_or_else(|| "系统缺少 curl.exe".to_string())?;
    let mut command = hidden_command(curl);
    command.args([
        "-sS",
        "--connect-timeout",
        "2",
        "--max-time",
        &timeout.as_secs().max(1).to_string(),
        "-w",
        "\n%{http_code}",
        url,
    ]);
    // 本机 Runtime 的健康检查绝不能走系统代理：代理进程退出后，显式 --proxy
    // 会让 127.0.0.1 请求也失败，导致服务明明在跑却显示离线。
    if !is_loopback_url(url) {
        apply_proxy(&mut command);
    }

    let output = command.output().map_err(|e| format!("无法执行 curl：{e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (body, code) = text
        .rsplit_once('\n')
        .map(|(body, code)| (body, code.trim()))
        .unwrap_or((text.as_ref(), "0"));
    let status = code.parse::<u16>().unwrap_or(0);
    if status == 0 {
        return Err(format!(
            "无法连接 {url}：{}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let value = serde_json::from_str::<Value>(body.trim()).unwrap_or(Value::Null);
    Ok((status, value))
}

/// 启动 `tela serve` 并等待 `/health` 真正可用。启动失败不会伪造 running=true。
pub fn ensure_runtime(app: &AppHandle, db: &Database, port: Option<u16>) -> Result<TelaHealth, AppError> {
    let port = port.unwrap_or(DEFAULT_PORT);
    let before = health(db, Some(port));
    if before.running {
        return Ok(before);
    }
    let exe = current_tela_exe(db).ok_or_else(|| {
        AppError::new(ErrorCode::EngineNotFound, "尚未安装或登记 Tela，无法启动本地服务。")
            .with_action(ErrorAction::OpenEngineSettings)
    })?;

    let model_dir = load_config(db)
        .ok()
        .map(|config| config.directories.model_dir)
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| default_model_dir(app));
    let _ = fs::create_dir_all(&model_dir);

    let log_path = app
        .path()
        .app_log_dir()
        .map(|dir| {
            let _ = fs::create_dir_all(&dir);
            dir.join("tela-runtime.log")
        })
        .ok();
    let stdout = log_path
        .as_ref()
        .and_then(|path| fs::OpenOptions::new().create(true).append(true).open(path).ok());

    let mut command = hidden_command(&exe);
    command
        .args([
            "serve",
            "--models",
            &model_dir.display().to_string(),
            "--listen",
            &format!("127.0.0.1:{port}"),
        ])
        .env("TELA_MODELS", &model_dir)
        .stdin(Stdio::null());

    match stdout {
        Some(file) => {
            let clone = file.try_clone().ok();
            command.stdout(file);
            if let Some(clone) = clone {
                command.stderr(clone);
            }
        }
        None => {
            command.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }

    let child = command.spawn().map_err(|e| {
        AppError::new(
            ErrorCode::EngineStartFailed,
            format!("无法启动 Tela 服务：{}", exe.display()),
        )
        .with_detail(e.to_string())
    })?;

    {
        let mut slot = runtime_slot()
            .lock()
            .map_err(|_| AppError::internal("运行时状态锁已中毒"))?;
        if let Some(mut old) = slot.take() {
            let _ = old.kill();
            let _ = old.wait();
        }
        *slot = Some(child);
    }

    let started = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(700));
        let current = health(db, Some(port));
        if current.running {
            tracing::info!(port, "Tela 本地服务已就绪");
            return Ok(current);
        }

        // 子进程提前退出：立刻停止等待，报真实退出码
        let exited = {
            let mut slot = runtime_slot()
                .lock()
                .map_err(|_| AppError::internal("运行时状态锁已中毒"))?;
            match slot.as_mut() {
                Some(child) => child.try_wait().ok().flatten(),
                None => None,
            }
        };
        if let Some(status) = exited {
            let log_tail = read_log_tail(log_path.as_deref(), 40);
            return Err(AppError::new(
                ErrorCode::EngineStartFailed,
                format!(
                    "Tela 服务启动后立即退出（退出码 {:?}）。常见原因：缺少模型权重或 CUDA 运行库不匹配。",
                    status.code()
                ),
            )
            .with_detail(log_tail));
        }

        if started.elapsed() > Duration::from_secs(45) {
            stop_runtime();
            return Err(AppError::new(
                ErrorCode::EngineStartFailed,
                "Tela 服务在 45 秒内没有通过 /health 检查，已停止进程。",
            )
            .with_detail(read_log_tail(log_path.as_deref(), 40)));
        }
    }
}

pub fn stop_runtime() -> bool {
    let Ok(mut slot) = runtime_slot().lock() else {
        return false;
    };
    if let Some(mut child) = slot.take() {
        let _ = child.kill();
        let _ = child.wait();
        tracing::info!("Tela 本地服务已停止");
        true
    } else {
        false
    }
}

fn read_log_tail(path: Option<&Path>, lines: usize) -> String {
    let Some(path) = path else {
        return "未配置日志目录".to_string();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return format!("无法读取日志：{}", path.display());
    };
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

// ---------------------------------------------------------------------------
// 第四步：能力摘要
// ---------------------------------------------------------------------------

pub fn summarize(
    _db: &Database,
    preflight: &PreflightReport,
    health: &TelaHealth,
    config: &SetupConfig,
) -> SetupSummary {
    let mut items = Vec::new();

    let gpu_supported = preflight.gpu.as_ref().and_then(|gpu| gpu.supported);
    items.push(match gpu_supported {
        Some(true) => SummaryItem {
            id: "gpu".to_string(),
            label: "GPU 兼容性".to_string(),
            value: format!(
                "{} / 驱动 {}",
                preflight.gpu.as_ref().map(|g| g.name.as_str()).unwrap_or("unknown"),
                preflight
                    .gpu
                    .as_ref()
                    .map(|g| g.driver_version.as_str())
                    .unwrap_or("unknown")
            ),
            level: SummaryLevel::Done,
            status: CheckStatus::Pass,
            detail: preflight.gpu.as_ref().map(|g| g.support_note.clone()),
        },
        Some(false) => SummaryItem {
            id: "gpu".to_string(),
            label: "GPU 兼容性".to_string(),
            value: "当前 GPU 不在 Tela 官方支持范围".to_string(),
            level: SummaryLevel::Blocking,
            status: CheckStatus::Fail,
            detail: preflight.gpu.as_ref().map(|g| g.support_note.clone()),
        },
        None => SummaryItem {
            id: "gpu".to_string(),
            label: "GPU 兼容性".to_string(),
            value: "未完成兼容性判定".to_string(),
            level: SummaryLevel::Blocking,
            status: CheckStatus::Unknown,
            detail: preflight.gpu.as_ref().map(|g| g.support_note.clone()),
        },
    });

    items.push(SummaryItem {
        id: "tela-runtime".to_string(),
        label: "Tela Runtime".to_string(),
        value: config
            .tela_exe
            .clone()
            .unwrap_or_else(|| "未安装".to_string()),
        level: if config.tela_exe.is_some() {
            SummaryLevel::Done
        } else {
            SummaryLevel::Blocking
        },
        status: if config.tela_exe.is_some() {
            CheckStatus::Pass
        } else {
            CheckStatus::Fail
        },
        detail: config.tela_version.clone(),
    });

    items.push(SummaryItem {
        id: "tela-service".to_string(),
        label: "Tela 本地服务".to_string(),
        value: if health.running {
            format!("运行中 / {}", health.base_url)
        } else {
            "未运行".to_string()
        },
        // 服务可以在完成引导后按需启动；缺少权重时 serve 本身也起不来，
        // 因此这里不能把它当成“引导失败”，但必须让用户清楚当前不可生成。
        level: if health.running {
            SummaryLevel::Done
        } else {
            SummaryLevel::Optional
        },
        status: if health.running {
            CheckStatus::Pass
        } else {
            CheckStatus::Warning
        },
        detail: health.error.clone().or_else(|| {
            Some("可在「模型与引擎」页或本页手动启动；未运行时不能提交生成任务。".to_string())
        }),
    });

    items.push(SummaryItem {
        id: "tela-models".to_string(),
        label: "模型权重".to_string(),
        value: if health.checkpoints_found > 0 {
            format!("已发现 {} 个检查点", health.checkpoints_found)
        } else {
            "未安装扩散模型检查点".to_string()
        },
        level: if health.checkpoints_found > 0 {
            SummaryLevel::Done
        } else {
            SummaryLevel::Optional
        },
        status: if health.checkpoints_found > 0 {
            CheckStatus::Pass
        } else {
            CheckStatus::Warning
        },
        detail: Some(
            "Runtime 安装成功不等于模型已安装；没有权重时不能生成视频，可在「模型与引擎」页继续安装。"
                .to_string(),
        ),
    });

    items.push(SummaryItem {
        id: "cuda".to_string(),
        label: "CUDA 适配".to_string(),
        value: preflight
            .gpu
            .as_ref()
            .and_then(|gpu| gpu.cuda_version.clone())
            .map(|version| format!("驱动 CUDA {version}"))
            .unwrap_or_else(|| "未检测到".to_string()),
        level: SummaryLevel::Done,
        status: if preflight.gpu.as_ref().and_then(|g| g.cuda_version.clone()).is_some() {
            CheckStatus::Pass
        } else {
            CheckStatus::Warning
        },
        detail: Some("安装包变体按官方 install.ps1 规则选择：CUDA 13+ → cu134，其余 → cu128".to_string()),
    });

    let dirs = [
        ("project", "项目目录", &config.directories.project_dir),
        ("assets", "资源库", &config.directories.assets_dir),
        ("exports", "视频输出", &config.directories.exports_dir),
        ("cache", "缓存目录", &config.directories.cache_dir),
        ("models-dir", "模型目录", &config.directories.model_dir),
    ];
    for (id, label, path) in dirs {
        let (status, level, detail) = if path.trim().is_empty() {
            (CheckStatus::Fail, SummaryLevel::Blocking, Some("尚未选择".to_string()))
        } else {
            match inspect_directory(path) {
                Ok(inspection) if inspection.is_dir && inspection.writable => (
                    CheckStatus::Pass,
                    SummaryLevel::Done,
                    inspection.free_bytes.map(|free| format!("剩余 {}", format_bytes(free))),
                ),
                Ok(inspection) => (
                    CheckStatus::Warning,
                    SummaryLevel::Optional,
                    inspection.message,
                ),
                Err(error) => (CheckStatus::Unknown, SummaryLevel::Optional, Some(error.detail.unwrap_or(error.message))),
            }
        };
        items.push(SummaryItem {
            id: format!("dir-{id}"),
            label: label.to_string(),
            value: if path.trim().is_empty() { "未设置".to_string() } else { path.clone() },
            level,
            status,
            detail,
        });
    }

    let blocking_count = items
        .iter()
        .filter(|item| item.level == SummaryLevel::Blocking)
        .count() as u32;
    let optional_count = items
        .iter()
        .filter(|item| item.level == SummaryLevel::Optional)
        .count() as u32;

    let can_generate_video = gpu_supported == Some(true)
        && config.tela_exe.is_some()
        && health.running
        && health.checkpoints_found > 0;

    SetupSummary {
        items,
        blocking_count,
        optional_count,
        can_generate_video,
        generated_at: now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuda_variant_matches_official_install_script() {
        assert_eq!(cuda_variant_for("13.0"), "cu134");
        assert_eq!(cuda_variant_for("13.1"), "cu134");
        assert_eq!(cuda_variant_for("12.8"), "cu128");
        assert_eq!(cuda_variant_for("12.2"), "cu128");
        assert_eq!(cuda_variant_for(""), "cu128");
    }

    #[test]
    fn loopback_health_url_skips_proxy() {
        assert!(is_loopback_url("http://127.0.0.1:18765/health"));
        assert!(is_loopback_url("http://localhost:18765/v1/models"));
        assert!(is_loopback_url("http://[::1]:18765/health"));
        assert!(!is_loopback_url("https://api.github.com/repos/sfumato-ai/tela/releases/latest"));
    }

    #[test]
    fn smi_cuda_scan_skips_timestamp_line() {
        let text = "Fri Dec 11 15:21:42 2026\n+-----------------------------------------+\n| NVIDIA-SMI 617.14   KMD Version: 617.14   CUDA Version: 13.0 |";
        assert_eq!(parse_smi_cuda(text).as_deref(), Some("13.0"));

        let umd_na = "Fri Dec 11 15:21:42 2026\n| NVIDIA-SMI 617.14   KMD Version: 617.14   CUDA UMD Version: N/A |";
        assert_eq!(parse_smi_cuda(umd_na), None);
    }

    #[test]
    fn byte_formatting_is_human_readable() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.0 GiB");
    }

    #[test]
    fn official_asset_name_is_stable() {
        assert_eq!(cuda_variant_for("13.0"), "cu134");
        let asset = format!("tela-windows-x86_64-{}.zip", cuda_variant_for("13.0"));
        assert_eq!(asset, "tela-windows-x86_64-cu134.zip");
    }

    #[test]
    fn directory_inspection_rejects_empty_path() {
        assert!(inspect_directory("  ").is_err());
    }

    #[test]
    fn directory_inspection_reports_system_drive() {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
        let inspection = inspect_directory(&format!("{system}\\")).unwrap();
        assert!(inspection.is_system_drive);
        assert!(inspection.is_dir);
    }

    #[test]
    fn config_round_trip_uses_settings_table() {
        let db = Database::open_in_memory().unwrap();
        let dir = std::env::temp_dir().join(format!("fd-setup-{}", uuid::Uuid::new_v4()));
        let dirs = SetupDirectories {
            project_dir: dir.join("projects").display().to_string(),
            assets_dir: dir.join("assets").display().to_string(),
            exports_dir: dir.join("exports").display().to_string(),
            cache_dir: dir.join("cache").display().to_string(),
            tela_dir: dir.join("tela").display().to_string(),
            model_dir: dir.join("models").display().to_string(),
        };

        let saved = save_directories(&db, &dirs, true).unwrap();
        assert!(
            !saved.blocked,
            "临时目录应能保存（本机临时目录位于系统盘，测试按“已确认”处理）：{:?}",
            saved.warnings
        );
        let loaded = load_config(&db).unwrap();
        assert_eq!(loaded.directories.project_dir, dirs.project_dir);
        assert!(dir.join("models").is_dir());
        assert!(!saved.warnings.is_empty(), "使用系统盘必须留下警告");

        let completed = complete_setup(&db).unwrap();
        assert!(completed.completed_at.is_some());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn system_drive_is_blocked_without_acknowledgement() {
        let db = Database::open_in_memory().unwrap();
        // 用 %TEMP% 而不是盘符根目录：普通用户在 C:\ 根创建文件夹本来就会被拒绝，
        // 那属于真实权限问题，不应混进“系统盘策略”用例。
        let root = std::env::temp_dir().join(format!("fd-setup-drive-{}", uuid::Uuid::new_v4()));
        let dirs = SetupDirectories {
            project_dir: format!("{}\\Projects", root.display()),
            assets_dir: format!("{}\\Assets", root.display()),
            exports_dir: format!("{}\\Exports", root.display()),
            cache_dir: format!("{}\\Cache", root.display()),
            tela_dir: format!("{}\\Tela", root.display()),
            model_dir: format!("{}\\Models", root.display()),
        };

        let blocked = save_directories(&db, &dirs, false).unwrap();
        assert!(blocked.blocked, "未确认时不得写入系统盘配置");
        assert!(load_config(&db).unwrap().directories.project_dir.is_empty());

        let allowed = save_directories(&db, &dirs, true).unwrap();
        assert!(!allowed.blocked, "已确认系统盘后应允许：{:?}", allowed.warnings);
        assert!(!allowed.warnings.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn locate_binary_accepts_official_bin_layout() {
        let dir = std::env::temp_dir().join(format!("fd-tela-layout-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::write(dir.join("bin").join("tela.exe"), b"fake").unwrap();
        assert_eq!(
            locate_installed_binary(&dir),
            Some(dir.join("bin").join("tela.exe"))
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// 真实 ZIP 校验/解压链路：用系统 tar 造一个符合官方结构的包。
    /// 不联网、不执行二进制，只验证文件操作是真实可用的。
    #[cfg(windows)]
    #[test]
    fn archive_pipeline_extracts_official_layout() {
        let root = std::env::temp_dir().join(format!("fd-tela-archive-{}", uuid::Uuid::new_v4()));
        let source = root.join("source");
        fs::create_dir_all(source.join("bin")).unwrap();
        fs::write(source.join("bin").join("tela.exe"), b"fake-exe").unwrap();
        // 让压缩包大于 1 MiB，满足最小体积校验；用不可压缩的伪随机字节，
        // 否则全 0 会被 ZIP 压到几 KB，测不到体积门槛。
        let mut payload = vec![0u8; 1024 * 1024 + 1024];
        let mut state: u32 = 0x1234_5678;
        for byte in payload.iter_mut() {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *byte = (state >> 24) as u8;
        }
        fs::write(source.join("payload.bin"), payload).unwrap();

        let archive = root.join("tela-windows-x86_64-cu128.zip");
        let tar = tar_exe().expect("Windows 应自带 tar.exe");
        let status = hidden_command(tar)
            .args(["-a", "-c", "-f"])
            .arg(&archive)
            .arg("-C")
            .arg(&source)
            .arg(".")
            .status()
            .unwrap();
        assert!(status.success(), "tar 应能生成 ZIP");

        verify_archive(&archive, "tela-windows-x86_64-cu128.zip").unwrap();
        let target = root.join("installed");
        fs::create_dir_all(&target).unwrap();
        extract_archive(&archive, &target).unwrap();
        assert!(locate_installed_binary(&target).is_some(), "解压后必须能找到 tela.exe");

        let _ = fs::remove_dir_all(&root);
    }

    /// 联网验收：解析官方最新 Release 并打印真实资产信息。
    /// 默认忽略，手动执行：cargo test live_release -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_release_resolution() {
        let release = resolve_release(None).expect("应能解析官方最新发布");
        println!(
            "tag={} asset={} size={:?} variant={} source={} cuda={:?} notes={:?}",
            release.tag,
            release.asset_name,
            release.size_bytes,
            release.cuda_variant,
            release.cuda_source,
            release.cuda_version,
            release.notes
        );
        assert!(release.asset_name.ends_with(".zip"));
        assert!(release.download_url.contains("github.com/sfumato-ai/tela"));
    }
}




