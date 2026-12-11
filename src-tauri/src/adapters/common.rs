//! 可执行文件发现与只读探测的公共工具。
//!
//! 规则：只用结构化参数调用（`Command::new(path).arg(...)`），
//! 禁止 `cmd /c`、PowerShell 字符串拼接或 shell=true（FD-BE-001 4.2）。

use std::path::{Path, PathBuf};
use std::process::Command;

/// 构造一个不会闪出控制台窗口的 `Command`。
///
/// 桌面应用里每次 `nvidia-smi` / `curl` / `powershell` 调用若走默认 `Command`，
/// Windows 会短暂弹出黑色控制台窗口。这里统一加 `CREATE_NO_WINDOW`。
pub fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// 在 PATH 中按顺序查找可执行文件名，返回第一个存在的绝对路径。
pub fn find_in_path(exe_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// 读取可执行文件大小（字节）。不存在时返回 None。
pub fn file_size(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().map(|m| m.len())
}

/// 执行 `--version` / `-version` 一类的只读探测，取第一行非空输出。
///
/// 仅用于已确认安全的工具（如 FFmpeg）；对尚未完成契约测试的引擎不调用。
pub fn probe_first_line(path: &Path, arg: &str) -> Option<String> {
    let output = Command::new(path).arg(arg).output().ok()?;
    let text = if output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stderr).to_string()
    } else {
        String::from_utf8_lossy(&output.stdout).to_string()
    };
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_in_path_locates_known_windows_binary() {
        // cmd.exe 在所有 Windows 环境中都位于 PATH
        let found = find_in_path("cmd.exe");
        assert!(found.is_some(), "应能在 PATH 中找到 cmd.exe");
    }

    #[test]
    fn find_in_path_returns_none_for_unknown_name() {
        assert!(find_in_path("definitely-not-a-real-binary-xyz.exe").is_none());
    }

    #[test]
    fn probe_first_line_returns_none_for_missing_file() {
        let missing = Path::new("Z:\\nowhere\\nothing.exe");
        assert!(probe_first_line(missing, "--version").is_none());
    }
}
