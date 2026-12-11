//! 模型站点的 HTTP 公共处理。
//!
//! 为什么不引入 reqwest：本机的 `index.crates.io` 被解析到 198.18.0.11（不可达），
//! cargo 无法拉取新依赖，而系统自带 `curl.exe`（Windows 10 1803+ 内置）可以正常出网。
//! 因此这里统一用 curl 子进程完成请求与下载：
//! - JSON：`-w "\n%{http_code}"` 附带真实状态码，用于区分 401/403/404/429；
//! - 下载：`-o` 直接写 `.part`，进度由落盘字节数统计（真实值，不插值）。
//!
//! 所有函数都是阻塞的，调用方必须在 `spawn_blocking` 里执行，避免卡住 IPC 线程。

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde_json::Value;

use crate::errors::{AppError, ErrorAction, ErrorCode};

/// 代理策略。默认「自动」：复用 Windows 系统代理，这是国内网络下能真正出网的前提。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyMode {
    /// 读取系统代理（注册表 ProxyEnable/ProxyServer，其次进程环境变量）
    Auto,
    /// 强制直连
    Off,
    /// 使用指定代理地址
    Manual(String),
}

impl ProxyMode {
    pub fn from_setting(mode: Option<&str>, url: Option<&str>) -> Self {
        match mode.map(str::trim) {
            Some("off") => ProxyMode::Off,
            Some("manual") => match url.map(str::trim) {
                Some(url) if !url.is_empty() => ProxyMode::Manual(url.to_string()),
                _ => ProxyMode::Auto,
            },
            _ => ProxyMode::Auto,
        }
    }

    pub fn key(&self) -> &'static str {
        match self {
            ProxyMode::Auto => "auto",
            ProxyMode::Off => "off",
            ProxyMode::Manual(_) => "manual",
        }
    }

    pub fn manual_url(&self) -> Option<&str> {
        match self {
            ProxyMode::Manual(url) => Some(url),
            _ => None,
        }
    }
}

/// 进程内共享的代理策略：设置页保存后立即生效，无需重启。
static PROXY_MODE: OnceLock<Mutex<ProxyMode>> = OnceLock::new();
/// 系统代理探测结果缓存：注册表/环境变量在运行期基本不变，只探一次。
static SYSTEM_PROXY: OnceLock<Option<String>> = OnceLock::new();

fn proxy_mode_slot() -> &'static Mutex<ProxyMode> {
    PROXY_MODE.get_or_init(|| Mutex::new(ProxyMode::Auto))
}

/// 设置生效的代理策略（设置页保存时调用）。
pub fn set_proxy_mode(mode: ProxyMode) {
    tracing::info!(mode = mode.key(), url = ?mode.manual_url(), "模型下载代理策略已更新");
    *proxy_mode_slot()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = mode;
}

/// 当前真正会交给 curl 的代理地址；`None` 表示直连。
pub fn effective_proxy() -> Option<String> {
    let mode = proxy_mode_slot()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    match mode {
        ProxyMode::Off => None,
        ProxyMode::Manual(url) => Some(normalize_proxy(&url)),
        ProxyMode::Auto => SYSTEM_PROXY.get_or_init(detect_system_proxy).clone(),
    }
}

/// 探测系统代理：先看进程环境变量，再读 WinINET 注册表配置。
fn detect_system_proxy() -> Option<String> {
    for key in [
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "ALL_PROXY",
        "all_proxy",
    ] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(normalize_proxy(value));
            }
        }
    }

    let enabled = reg_query("ProxyEnable")
        .map(|value| value.trim().to_ascii_lowercase().ends_with('1'))
        .unwrap_or(false);
    if !enabled {
        return None;
    }

    let server = reg_query("ProxyServer")?;
    let server = server.trim();
    if server.is_empty() {
        return None;
    }
    let picked = pick_proxy_entry(server)?;
    tracing::info!(proxy = %picked, "已识别系统代理，模型下载将走该代理");
    Some(picked)
}

/// 读取 `HKCU\...\Internet Settings` 下的单个值。用 reg.exe，避免引入新依赖。
fn reg_query(name: &str) -> Option<String> {
    let output = Command::new("reg.exe")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            name,
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().find(|line| line.contains(name))?;
    // 形如：`    ProxyServer    REG_SZ    127.0.0.1:7890`
    let mut parts = line.split_whitespace();
    parts.next();
    parts.next()?;
    let value = parts.collect::<Vec<_>>().join(" ");
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

/// 解析 WinINET 的 `ProxyServer` 形式：
/// - `127.0.0.1:7890`
/// - `http=host:port;https=host:port;socks=host:port`
fn pick_proxy_entry(server: &str) -> Option<String> {
    if !server.contains('=') {
        return Some(normalize_proxy(server));
    }

    let mut https = None;
    let mut http = None;
    let mut socks = None;
    for entry in server.split(';') {
        let Some((scheme, value)) = entry.split_once('=') else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match scheme.trim().to_ascii_lowercase().as_str() {
            "https" => https = Some(format!("http://{value}")),
            "http" => http = Some(format!("http://{value}")),
            "socks" | "socks5" => socks = Some(format!("socks5://{value}")),
            _ => {}
        }
    }
    https.or(http).or(socks)
}

/// 补全 scheme：curl 的 `--proxy` 需要协议前缀。
fn normalize_proxy(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    }
}

/// 给 curl 命令补上代理参数。
fn apply_proxy(command: &mut Command) {
    if let Some(proxy) = effective_proxy() {
        command.arg("--proxy").arg(proxy);
    }
}

/// curl 可执行文件句柄（路径在启动时解析一次）。
#[derive(Debug, Clone)]
pub struct CurlClient {
    exe: PathBuf,
}

impl CurlClient {
    /// 定位 curl：优先系统自带路径，其次 PATH。两者都没有时返回明确错误。
    pub fn discover() -> Result<Self, AppError> {
        let mut candidates = Vec::new();
        if let Ok(system_root) = std::env::var("SystemRoot") {
            candidates.push(PathBuf::from(system_root).join("System32").join("curl.exe"));
        }
        candidates.push(PathBuf::from("C:\\Windows\\System32\\curl.exe"));

        for candidate in candidates {
            if candidate.is_file() {
                return Ok(Self { exe: candidate });
            }
        }

        // 尝试 PATH 解析
        if let Ok(output) = Command::new("where.exe").arg("curl.exe").output() {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                if let Some(first) = text.lines().next() {
                    let path = PathBuf::from(first.trim());
                    if path.is_file() {
                        return Ok(Self { exe: path });
                    }
                }
            }
        }

        Err(AppError::new(
            ErrorCode::AppInternal,
            "系统缺少 curl.exe，无法访问模型站点。Windows 10 1803 及以上版本自带该组件。",
        )
        .with_action(ErrorAction::ViewLogs))
    }

    pub fn exe(&self) -> &Path {
        &self.exe
    }

    /// GET 一个 JSON 接口。`token` 非空时附加 Bearer 头。
    pub fn get_json(&self, url: &str, token: Option<&str>, what: &str) -> Result<Value, AppError> {
        let mut command = Command::new(&self.exe);
        command
            .arg("-sS")
            .arg("-L")
            .arg("--max-time")
            .arg("60")
            .arg("-H")
            .arg("Accept: application/json")
            .arg("-w")
            .arg("\\n%{http_code}");
        apply_proxy(&mut command);

        if let Some(token) = token {
            command.arg("-H").arg(format!("Authorization: Bearer {token}"));
        }

        command.arg(url);

        let output = command.output().map_err(|error| {
            AppError::internal(format!("{what}失败：无法启动 curl。")).with_detail(error.to_string())
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(network(what, output.status.code(), &stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let (body, status) = split_status(&stdout);
        if status != 200 {
            return Err(status_error(what, status, &body));
        }

        serde_json::from_str::<Value>(&body).map_err(|error| {
            AppError::internal(format!("{what}：站点返回的不是合法 JSON。"))
                .with_detail(format!("{error}；响应片段：{}", snippet(&body)))
        })
    }

    /// 启动一次下载到 `target`（调用方传入 `.part` 路径）。
    ///
    /// 返回子进程句柄，调用方负责轮询进度与取消。
    pub fn spawn_download(
        &self,
        url: &str,
        token: Option<&str>,
        target: &Path,
        what: &str,
    ) -> Result<std::process::Child, AppError> {
        let mut command = Command::new(&self.exe);
        command
            .arg("-sS")
            .arg("-L")
            .arg("--fail")
            .arg("--connect-timeout")
            .arg("20")
            .arg("-o")
            .arg(target)
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        apply_proxy(&mut command);

        if let Some(token) = token {
            command.arg("-H").arg(format!("Authorization: Bearer {token}"));
        }

        command.arg(url);

        command.spawn().map_err(|error| {
            AppError::internal(format!("{what}失败：无法启动 curl。")).with_detail(error.to_string())
        })
    }
}

/// 把 `-w "\n%{http_code}"` 的尾部状态码拆出来。
fn split_status(stdout: &str) -> (String, u16) {
    match stdout.rsplit_once('\n') {
        Some((body, code)) => {
            let status = code.trim().parse::<u16>().unwrap_or(0);
            (body.to_string(), status)
        }
        None => (stdout.to_string(), 0),
    }
}

pub fn network(what: &str, code: Option<i32>, stderr: &str) -> AppError {
    AppError::new(
        ErrorCode::AppInternal,
        format!("{what}失败：无法连接模型站点，请检查网络或代理设置。"),
    )
    .with_detail(format!(
        "curl 退出码 {:?}；{}",
        code,
        snippet(stderr)
    ))
    .with_action(ErrorAction::Retry)
    .retryable()
}

pub fn status_error(what: &str, status: u16, body: &str) -> AppError {
    match status {
        401 | 403 => AppError::new(
            ErrorCode::AppPermissionDenied,
            format!("{what}被站点拒绝：该模型可能需要在设置中配置访问 Token，或先到站点同意使用条款。"),
        )
        .with_detail(format!("HTTP {status}；响应片段：{}", snippet(body)))
        .with_action(ErrorAction::OpenSettings),
        404 => AppError::new(
            ErrorCode::ModelMissing,
            format!("{what}失败：站点上找不到对应的模型或文件（HTTP 404）。"),
        )
        .with_detail(format!("响应片段：{}", snippet(body)))
        .with_action(ErrorAction::Retry),
        429 => AppError::new(
            ErrorCode::AppInternal,
            format!("{what}被站点限流（HTTP 429），请稍后再试。"),
        )
        .with_detail(format!("响应片段：{}", snippet(body)))
        .with_action(ErrorAction::Retry)
        .retryable(),
        0 => AppError::new(
            ErrorCode::AppInternal,
            format!("{what}失败：没有拿到有效的 HTTP 响应。"),
        )
        .with_detail(format!("响应片段：{}", snippet(body)))
        .with_action(ErrorAction::Retry)
        .retryable(),
        _ => AppError::internal(format!("{what}失败（HTTP {status}）。"))
            .with_detail(format!("响应片段：{}", snippet(body))),
    }
}

/// 查询值的最小百分号编码：保留 `/`，其余非安全字符转义。
pub fn encode_query(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn snippet(body: &str) -> String {
    let trimmed = body.trim();
    let limited: String = trimmed.chars().take(240).collect();
    if trimmed.chars().count() > 240 {
        format!("{limited}…")
    } else {
        limited
    }
}

/// 进度轮询间隔：250ms 足够让界面顺滑，也不会把磁盘 IO 打满。
pub const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbidden_maps_to_permission_denied() {
        let err = status_error("拉取文件", 403, "gated repo");
        assert_eq!(err.code, ErrorCode::AppPermissionDenied);
        assert_eq!(err.action, Some(ErrorAction::OpenSettings));
        assert!(err.message.contains("Token"));
    }

    #[test]
    fn not_found_maps_to_model_missing() {
        let err = status_error("拉取详情", 404, "");
        assert_eq!(err.code, ErrorCode::ModelMissing);
    }

    #[test]
    fn rate_limit_is_retryable() {
        let err = status_error("搜索", 429, "");
        assert!(err.retryable);
        assert_eq!(err.action, Some(ErrorAction::Retry));
    }

    #[test]
    fn snippet_is_bounded() {
        let err = status_error("搜索", 500, &"x".repeat(500));
        let detail = err.detail.unwrap_or_default();
        assert!(detail.chars().count() < 300, "错误详情不应超过 300 字符");
    }

    #[test]
    fn status_split_handles_multiline_body() {
        let (body, status) = split_status("{\"a\":1}\n200");
        assert_eq!(body, "{\"a\":1}");
        assert_eq!(status, 200);

        let (body, status) = split_status("line1\nline2\n404");
        assert_eq!(body, "line1\nline2");
        assert_eq!(status, 404);
    }

    #[test]
    fn query_encoding_keeps_slash() {
        assert_eq!(encode_query("sub dir/a+b.bin"), "sub%20dir/a%2Bb.bin");
    }

    #[test]
    fn plain_proxy_server_gets_scheme() {
        assert_eq!(
            pick_proxy_entry("127.0.0.1:7890").as_deref(),
            Some("http://127.0.0.1:7890")
        );
    }

    #[test]
    fn per_scheme_proxy_server_prefers_https() {
        assert_eq!(
            pick_proxy_entry("http=1.1.1.1:8080;https=2.2.2.2:9090").as_deref(),
            Some("http://2.2.2.2:9090")
        );
        assert_eq!(
            pick_proxy_entry("http=1.1.1.1:8080").as_deref(),
            Some("http://1.1.1.1:8080")
        );
    }

    #[test]
    fn socks_only_proxy_server_is_supported() {
        assert_eq!(
            pick_proxy_entry("socks=127.0.0.1:1080").as_deref(),
            Some("socks5://127.0.0.1:1080")
        );
    }

    #[test]
    fn normalize_proxy_keeps_existing_scheme() {
        assert_eq!(normalize_proxy("socks5://127.0.0.1:1080/"), "socks5://127.0.0.1:1080");
        assert_eq!(normalize_proxy(" 10.0.0.2:3128 "), "http://10.0.0.2:3128");
    }

    #[test]
    fn proxy_mode_parsing_covers_three_states() {
        assert_eq!(ProxyMode::from_setting(None, None), ProxyMode::Auto);
        assert_eq!(ProxyMode::from_setting(Some("off"), None), ProxyMode::Off);
        assert_eq!(
            ProxyMode::from_setting(Some("manual"), Some("127.0.0.1:7890")),
            ProxyMode::Manual("127.0.0.1:7890".to_string())
        );
        // manual 缺地址时退回自动，而不是把自己锁成直连
        assert_eq!(ProxyMode::from_setting(Some("manual"), None), ProxyMode::Auto);
    }
}
