use std::process::Command;

/// 读取 WebView2 Evergreen 运行时版本。
///
/// 通过 `reg query` 读取 Microsoft Edge Update 客户端键；这是 Windows 官方
/// 记录运行时版本的位置。读取失败时返回 None，由调用方标记为 unknown，
/// 而不是猜测一个版本号。
pub fn detect_version() -> Option<String> {
    const KEYS: [&str; 3] = [
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        r"HKCU\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    ];

    for key in KEYS {
        let output = Command::new("reg")
            .args(["query", key, "/v", "pv"])
            .output()
            .ok()?;

        if !output.status.success() {
            continue;
        }

        let text = String::from_utf8_lossy(&output.stdout);
        if let Some(version) = parse_pv(&text) {
            return Some(version);
        }
    }

    None
}

/// 从 `reg query` 输出中解析 `pv  REG_SZ  158.0.4370.61`
fn parse_pv(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        if parts.next()? != "pv" {
            return None;
        }
        // 跳过类型列（REG_SZ）
        let _ = parts.next()?;
        let value = parts.next()?;
        if value.chars().next()?.is_ascii_digit() {
            Some(value.to_string())
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_reg_output() {
        let sample = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\...\r\n    pv    REG_SZ    158.0.4370.61\r\n\r\n";
        assert_eq!(parse_pv(sample), Some("158.0.4370.61".to_string()));
    }

    #[test]
    fn rejects_missing_pv_line() {
        let sample = "    name    REG_SZ    WebView2\r\n";
        assert_eq!(parse_pv(sample), None);
    }
}
