//! 首次引导（09 Setup）领域契约。
//!
//! 原则与 `domain::environment` 一致：所有字段都必须能追溯到一次真实探测；
//! 拿不到的值用 `None` / `Unknown` 表达，禁止用默认值伪装成“已通过”。
//!
//! 引导只负责“把用户机器准备好”：检测环境、部署 Tela Runtime、选择目录、
//! 汇总能力。视频生成能力不在本模块承诺，必须由模型权重与运行时状态共同决定。

use serde::{Deserialize, Serialize};

use crate::domain::environment::CheckStatus;

/// CPU 信息（Windows 注册表 `ProcessorNameString` + 环境变量逻辑核心数）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuInfo {
    pub name: String,
    pub logical_cores: u32,
    pub source: String,
}

/// 一个本地磁盘卷（只列固定磁盘）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskInfo {
    /// 例如 `C:`
    pub root: String,
    pub label: Option<String>,
    pub total_bytes: u64,
    pub free_bytes: u64,
    /// 是否为 Windows 系统盘（`%SystemDrive%`）
    pub is_system: bool,
}

/// GPU 细节：来源优先 `nvidia-smi`，能力判定结合官方支持范围。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuDetail {
    pub name: String,
    pub driver_version: String,
    pub memory_mib: u32,
    /// 驱动报告的 CUDA 版本（`nvidia-smi` 头部 `CUDA Version: x.y`）
    pub cuda_version: Option<String>,
    /// `nvidia-smi --query-gpu=compute_cap` 的真实值（驱动过旧时为空）
    pub compute_cap: Option<String>,
    /// 是否落在 Tela 官方支持范围（RTX 30/40/50、RTX PRO 6000、DGX Spark）
    pub supported: Option<bool>,
    pub support_note: String,
    pub source: String,
}

/// 预检汇总。`checks` 与 `EnvironmentReport` 同构，便于前端复用状态徽标。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightReport {
    pub os_name: String,
    pub os_version: String,
    pub arch: String,
    pub app_version: String,
    pub cpu: Option<CpuInfo>,
    pub gpu: Option<GpuDetail>,
    pub disks: Vec<DiskInfo>,
    pub checks: Vec<crate::domain::environment::EnvironmentCheck>,
    /// 系统盘根（例如 `C:`），用于前端默认拒绝 C 盘部署
    pub system_drive: String,
    pub detected_at: String,
}

/// 目录校验结果。`writable` 由真实写入探针得出。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectoryInspection {
    pub path: String,
    pub exists: bool,
    pub is_dir: bool,
    pub writable: bool,
    pub is_system_drive: bool,
    pub free_bytes: Option<u64>,
    pub has_existing_content: bool,
    /// 目标目录若不存在，最近一个存在的父目录是否可写（用于预判能否创建）
    pub parent_writable: Option<bool>,
    pub message: Option<String>,
}

/// 引导里可配置的六个目录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupDirectories {
    pub project_dir: String,
    pub assets_dir: String,
    pub exports_dir: String,
    pub cache_dir: String,
    pub tela_dir: String,
    pub model_dir: String,
}

/// 已保存的引导状态。`completed_at` 为空表示仍在引导中。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupConfig {
    pub directories: SetupDirectories,
    pub tela_exe: Option<String>,
    pub tela_version: Option<String>,
    pub tela_source: Option<String>,
    pub completed_at: Option<String>,
    pub updated_at: Option<String>,
}

/// Tela 官方发布包解析结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelaRelease {
    pub tag: String,
    pub asset_name: String,
    pub download_url: String,
    pub size_bytes: Option<u64>,
    pub published_at: Option<String>,
    pub cuda_variant: String,
    /// 变体来源：`driver-cuda` / `explicit` / `official-fallback`
    pub cuda_source: String,
    pub cuda_version: Option<String>,
    pub notes: Vec<String>,
}

/// 部署阶段。前端只按这些阶段展示进度，不允许推断。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallPhase {
    Resolving,
    Downloading,
    Verifying,
    Extracting,
    CheckingBinary,
    Registering,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallProgress {
    pub job_id: String,
    pub phase: InstallPhase,
    pub percent: Option<f64>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    /// 真实测速：最近一个采样窗口内的字节增量 / 时间
    pub bytes_per_second: Option<u64>,
    pub message: Option<String>,
    pub error: Option<String>,
    pub install_dir: Option<String>,
    pub tela_exe: Option<String>,
    pub version: Option<String>,
    /// `tela doctor` 的真实结果；None 表示尚未执行或无法判定
    pub doctor_ok: Option<bool>,
}

/// 已安装/已定位的 Tela 探测结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelaProbe {
    pub exe_path: String,
    pub install_dir: String,
    pub version: Option<String>,
    pub help_ok: bool,
    pub doctor_ok: bool,
    pub doctor_summary: Option<String>,
    pub doctor_json: Option<serde_json::Value>,
    pub source: String,
}

/// 运行时健康状态。必须把「已安装」「服务在跑」「有模型」拆开展示。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelaHealth {
    pub installed: bool,
    pub running: bool,
    pub version: Option<String>,
    pub base_url: String,
    pub port: u16,
    pub gpu: Option<String>,
    pub vram: Option<String>,
    pub service_status: Option<String>,
    pub models: Vec<String>,
    pub models_dir: String,
    pub models_dir_exists: bool,
    pub checkpoints_found: u32,
    /// 阻断生成能力的原因（例如没有 diffusion_models 权重）
    pub missing: Vec<String>,
    pub error: Option<String>,
    pub checked_at: String,
}

/// 创建目录的结果：只新建缺失层级，不删除、不覆盖任何已有文件。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectoryCreation {
    pub path: String,
    pub created: bool,
    pub existed: bool,
    pub writable: bool,
    pub error: Option<String>,
}

/// 第三步“确认并保存”的入参结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupSaveResult {
    pub config: SetupConfig,
    pub directories: Vec<DirectoryCreation>,
    pub blocked: bool,
    pub warnings: Vec<String>,
}

/// 引导过程中唯一的“完成”判据：只有点「完成并进入」才写入。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupCompletion {
    pub completed: bool,
    pub completed_at: Option<String>,
}

/// 一处阻塞项 / 可选缺项的语义标签，供第四步摘要分组。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SummaryLevel {
    Done,
    Optional,
    Blocking,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryItem {
    pub id: String,
    pub label: String,
    pub value: String,
    pub level: SummaryLevel,
    pub status: CheckStatus,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupSummary {
    pub items: Vec<SummaryItem>,
    pub blocking_count: u32,
    pub optional_count: u32,
    pub can_generate_video: bool,
    pub generated_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_phase_serializes_snake_case() {
        let value = serde_json::to_string(&InstallPhase::CheckingBinary).unwrap();
        assert_eq!(value, "\"checking_binary\"");
    }

    #[test]
    fn summary_levels_are_stable_for_frontend() {
        assert_eq!(
            serde_json::to_string(&SummaryLevel::Blocking).unwrap(),
            "\"blocking\""
        );
    }
}
