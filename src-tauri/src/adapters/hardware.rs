use std::path::Path;
use std::process::Command;

use crate::adapters::common::hidden_command;
use crate::domain::setup::{CpuInfo, DiskInfo, GpuDetail};

/// GPU 基本信息。
///
/// 来源优先级（FD-BE-001 第 7 章）：Tela doctor 结果 > nvidia-smi > unknown。
/// Tela 尚未接入时先用 nvidia-smi 提供可靠读数，并把 source 标为 `nvidia-smi`，
/// 前端与诊断包据此区分数据来源。
#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub name: String,
    pub driver_version: String,
    pub memory_mib: u32,
    pub source: String,
}

pub fn detect_gpu() -> Option<GpuInfo> {
    let smi = locate_nvidia_smi()?;

    let output = Command::new(smi)
        .args([
            "--query-gpu=name,driver_version,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let mut parts = line.split(',').map(str::trim);

    let name = parts.next()?.to_string();
    let driver_version = parts.next()?.to_string();
    let memory_mib = parts.next()?.parse::<u32>().ok()?;

    Some(GpuInfo {
        name,
        driver_version,
        memory_mib,
        source: "nvidia-smi".to_string(),
    })
}

/// nvidia-smi 位于 System32，但部分驱动版本只放在 NVIDIA Corporation 目录，
/// 因此先查 System32，再回退到 PATH。
fn locate_nvidia_smi() -> Option<std::path::PathBuf> {
    if let Some(system_root) = std::env::var_os("SystemRoot") {
        let direct = Path::new(&system_root).join("System32").join("nvidia-smi.exe");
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
    crate::adapters::common::find_in_path("nvidia-smi.exe")
}

/// CPU 型号来自注册表 `ProcessorNameString`，核心数取 `NUMBER_OF_PROCESSORS`。
/// 两者都是本机真实值；任一项缺失时仍返回能拿到的部分，不编造。
pub fn detect_cpu() -> Option<CpuInfo> {
    let name = read_registry_value(
        r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_else(|| "unknown".to_string());

    let logical_cores = std::env::var("NUMBER_OF_PROCESSORS")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(0);

    if name == "unknown" && logical_cores == 0 {
        return None;
    }

    Some(CpuInfo {
        name: name.trim().to_string(),
        logical_cores,
        source: "registry:CentralProcessor + NUMBER_OF_PROCESSORS".to_string(),
    })
}

/// Windows 产品名 / 版本号 / 构建号，来自注册表 CurrentVersion。
/// 返回值形如 `Windows 11 Pro 23H2 (22631.4890)`。
pub fn detect_windows_version() -> Option<String> {
    let base = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let product = read_registry_value(base, "ProductName")?;
    let display = read_registry_value(base, "DisplayVersion").unwrap_or_default();
    let build = read_registry_value(base, "CurrentBuild").unwrap_or_default();
    let ubr = read_registry_value(base, "UBR").unwrap_or_default();
    Some(format_windows_version(&product, &display, &build, &ubr))
}

/// 组装 Windows 版本文本。
///
/// 两个真实世界的坑：
/// - `UBR` 是 REG_DWORD，`reg.exe` 输出十六进制（如 `0x26f6`），不能原样拼进版本号；
/// - Windows 11 的 `ProductName` 仍写成 `Windows 10`，需按 build ≥ 22000 修正。
fn format_windows_version(product: &str, display: &str, build: &str, ubr: &str) -> String {
    let build_number = build.trim().parse::<u32>().unwrap_or(0);
    let ubr_number = parse_reg_dword(ubr.trim());
    let mut product = product.trim().to_string();
    if build_number >= 22_000 {
        if let Some(rest) = product.strip_prefix("Windows 10") {
            product = format!("Windows 11{rest}");
        }
    }

    let mut text = product;
    if !display.trim().is_empty() {
        text.push(' ');
        text.push_str(display.trim());
    }
    if build_number > 0 {
        match ubr_number {
            Some(ubr) => text.push_str(&format!(" ({build_number}.{ubr})")),
            None => text.push_str(&format!(" ({build_number})")),
        }
    }
    text
}

fn parse_reg_dword(raw: &str) -> Option<u32> {
    let raw = raw.trim();
    if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        raw.parse::<u32>().ok()
    }
}

fn read_registry_value(key: &str, value: &str) -> Option<String> {
    let system_root = std::env::var_os("SystemRoot")?;
    let reg = Path::new(&system_root).join("System32").join("reg.exe");
    let output = hidden_command(reg)
        .args(["query", key, "/v", value])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(value) {
            if let Some(value) = rest.trim().strip_prefix("REG_SZ") {
                return Some(value.trim().to_string());
            }
            if let Some(value) = rest.trim().strip_prefix("REG_DWORD") {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

/// GPU 详情。`compute_cap` 由驱动直接给出；旧驱动不支持该字段时不猜，
/// 由型号白名单决定支持与否，仍无法判断则 `supported = None`。
pub fn detect_gpu_detail() -> Option<GpuDetail> {
    let smi = locate_nvidia_smi()?;

    let query = hidden_command(&smi)
        .args([
            "--query-gpu=name,driver_version,memory.total,compute_cap",
            "--format=csv,noheader,nounits",
        ])
        .output();

    let (name, driver_version, memory_mib, compute_cap) = match query {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
            let mut parts = line.split(',').map(str::trim);
            let name = parts.next()?.to_string();
            let driver = parts.next()?.to_string();
            let memory = parts.next()?.parse::<u32>().ok()?;
            let cap = parts.next().map(str::to_string).filter(|v| !v.is_empty());
            (name, driver, memory, cap)
        }
        _ => {
            // 旧驱动不认识 compute_cap 时退回基础三列，宁可少一项也不伪造
            let info = detect_gpu()?;
            (info.name, info.driver_version, info.memory_mib, None)
        }
    };

    let header = hidden_command(&smi).output().ok();
    let cuda_version = header
        .as_ref()
        .and_then(|out| String::from_utf8_lossy(&out.stdout).lines().next().map(str::to_string))
        .and_then(|line| parse_cuda_version(&line));

    let (supported, support_note) = judge_support(&name, compute_cap.as_deref(), memory_mib);

    Some(GpuDetail {
        name,
        driver_version,
        memory_mib,
        cuda_version,
        compute_cap,
        supported,
        support_note,
        source: "nvidia-smi".to_string(),
    })
}

/// 从 `nvidia-smi` 头部提取 CUDA 版本。
///
/// 旧驱动输出 `CUDA Version: 13.0`；617+ 驱动改为 `CUDA UMD Version:`，
/// 且可能在未启用统一内存驱动时显示 `N/A`。两处都读，读到 `N/A` 则返回 None，
/// 交给调用方按官方回退策略处理。
pub fn parse_cuda_version(line: &str) -> Option<String> {
    const KEYS: [&str; 2] = ["CUDA Version:", "CUDA UMD Version:"];
    for key in KEYS {
        let Some(index) = line.find(key) else {
            continue;
        };
        let rest = line[index + key.len()..].trim_start();
        let version: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if !version.is_empty() {
            return Some(version);
        }
    }
    None
}

/// Tela 官方支持范围（README「Supported GPUs」）：
/// RTX 30 / 40 / 50 系、RTX PRO 6000、DGX Spark。
/// 只有 NVIDIA 显卡并不等于兼容，Turing / Ampere 数据中心卡均不在支持列表。
pub fn judge_support(
    name: &str,
    compute_cap: Option<&str>,
    memory_mib: u32,
) -> (Option<bool>, String) {
    let upper = name.to_ascii_uppercase();

    let cap_supported = compute_cap.and_then(|cap| {
        let cap = cap.trim();
        let major = cap.split('.').next()?.parse::<u32>().ok()?;
        let minor = cap.split('.').nth(1).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        Some(matches!((major, minor), (8, 6) | (8, 9) | (12, 0) | (12, 1)))
    });

    if let Some(supported) = cap_supported {
        let cap_text = compute_cap.unwrap_or("unknown");
        let note = if supported {
            format!("compute capability {cap_text} 在官方支持列表内")
        } else {
            format!(
                "compute capability {cap_text} 不在官方支持列表（需 sm_86 / sm_89 / sm_120 / sm_121）"
            )
        };
        return (Some(supported), note);
    }

    let name_supported = upper.contains("RTX 30")
        || upper.contains("RTX 40")
        || upper.contains("RTX 50")
        || upper.contains("RTX PRO 6000")
        || upper.contains("DGX SPARK");

    if name_supported {
        if memory_mib > 0 && memory_mib < 4096 {
            return (
                Some(false),
                format!("型号在支持列表内，但显存仅 {memory_mib} MiB，低于可运行下限（官方按 2.69 GiB 峰值验证）"),
            );
        }
        return (Some(true), "型号命中官方支持列表（未取得 compute capability，按型号判定）".to_string());
    }

    (
        None,
        format!(
            "无法从型号「{name}」确认是否属于 Tela 官方支持范围（RTX 30/40/50、RTX PRO 6000、DGX Spark）；请以安装后的 tela doctor 为准"
        ),
    )
}

/// 固定磁盘列表。Windows 没有稳定的无依赖磁盘 API，这里调用系统 PowerShell
/// 读取 `Win32_LogicalDisk`，只保留 DriveType=3（本地固定盘）。
pub fn list_disks() -> Vec<DiskInfo> {
    let powershell = std::env::var_os("SystemRoot")
        .map(|root| Path::new(&root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe"))
        .filter(|path| path.is_file());

    let Some(powershell) = powershell else {
        return Vec::new();
    };

    let script = "$d = Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3' | Select-Object DeviceID,VolumeName,Size,FreeSpace; ConvertTo-Json -InputObject @($d) -Compress";
    let output = hidden_command(powershell)
        .args(["-NoProfile", "-NonInteractive", "-NoLogo", "-Command", script])
        .output();

    let Ok(output) = output else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim()) else {
        return Vec::new();
    };

    let system_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let items = match value {
        serde_json::Value::Array(items) => items,
        other => vec![other],
    };

    items
        .into_iter()
        .filter_map(|item| {
            let root = item.get("DeviceID")?.as_str()?.to_string();
            let label = item
                .get("VolumeName")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .filter(|v| !v.trim().is_empty());
            // PowerShell JSON 对大整数可能输出数字或字符串，两种都接受
            let total = json_u64(item.get("Size"))?;
            let free = json_u64(item.get("FreeSpace")).unwrap_or(0);
            Some(DiskInfo {
                is_system: root.eq_ignore_ascii_case(&system_drive),
                root,
                label,
                total_bytes: total,
                free_bytes: free,
            })
        })
        .collect()
}

fn json_u64(value: Option<&serde_json::Value>) -> Option<u64> {
    match value? {
        serde_json::Value::Number(number) => number.as_u64(),
        serde_json::Value::String(text) => text.trim().parse::<u64>().ok(),
        _ => None,
    }
}

/// 目标路径所在盘符的剩余空间（按最长盘符前缀匹配）。
pub fn free_space_for(path: &Path) -> Option<u64> {
    let text = path.to_string_lossy();
    let drives = list_disks();
    drives
        .iter()
        .filter(|disk| text.to_ascii_uppercase().starts_with(&disk.root.to_ascii_uppercase()))
        .max_by_key(|disk| disk.root.len())
        .map(|disk| disk.free_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_never_panics() {
        // 有 GPU 或无 GPU 都必须正常返回，不能 panic
        if let Some(info) = detect_gpu() {
            assert!(!info.name.is_empty());
            assert!(info.memory_mib > 0);
        }
    }

    #[test]
    fn windows_version_formats_dword_and_win11() {
        assert_eq!(
            format_windows_version("Windows 10 Home China", "25H2", "26200", "0x26f6"),
            "Windows 11 Home China 25H2 (26200.9974)"
        );
        assert_eq!(
            format_windows_version("Windows 10 Pro", "22H2", "19045", "0x1a2b"),
            "Windows 10 Pro 22H2 (19045.6699)"
        );
        assert_eq!(
            format_windows_version("Windows 11 Pro", "", "26100", ""),
            "Windows 11 Pro (26100)"
        );
    }

    #[test]
    fn parses_cuda_version_from_smi_header() {
        let line = "| NVIDIA-SMI 617.14                 Driver Version: 617.14       CUDA Version: 13.0     |";
        assert_eq!(parse_cuda_version(line).as_deref(), Some("13.0"));
        // 617+ 驱动改用 CUDA UMD Version 字段
        let umd = "| NVIDIA-SMI 617.14    KMD Version: 617.14    CUDA UMD Version: 13.0 |";
        assert_eq!(parse_cuda_version(umd).as_deref(), Some("13.0"));
        let not_available =
            "| NVIDIA-SMI 617.14    KMD Version: 617.14    CUDA UMD Version: N/A |";
        assert_eq!(parse_cuda_version(not_available), None);
        assert_eq!(parse_cuda_version("no cuda here"), None);
    }

    #[test]
    fn support_requires_listed_architecture() {
        let (supported, _) = judge_support("NVIDIA GeForce RTX 4060 Laptop GPU", Some("8.9"), 8188);
        assert_eq!(supported, Some(true));

        let (old, _) = judge_support("NVIDIA GeForce RTX 2080 Ti", Some("7.5"), 11264);
        assert_eq!(old, Some(false));

        let (unknown, note) = judge_support("NVIDIA A100-SXM4-80GB", Some("8.0"), 81920);
        assert_eq!(unknown, Some(false));
        assert!(note.contains("不在官方支持列表"));

        let (by_name, _) = judge_support("NVIDIA GeForce RTX 4090", None, 24564);
        assert_eq!(by_name, Some(true));
    }

    #[test]
    fn cpu_detection_is_optional_but_real() {
        if let Some(cpu) = detect_cpu() {
            assert!(!cpu.name.is_empty());
        }
    }
}

