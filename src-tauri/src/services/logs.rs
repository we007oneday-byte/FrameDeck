//! 日志文件读取（诊断页数据源）。
//!
//! 只读 `app_log_dir` 下由本应用滚动生成的 `framedeck.log*` 文件，
//! 不接收任意路径，避免变成通用文件读取接口（FD-BE-001 第 12 章）。

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::errors::{AppError, ErrorAction, ErrorCode};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogFileInfo {
    pub name: String,
    pub size_bytes: u64,
    /// 最近修改时间，RFC3339（本地时区 ISO 展示由前端完成）
    pub modified_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogTail {
    /// 日志目录（诊断展示 + 手动定位）
    pub log_dir: String,
    /// 当前读取的文件；没有任何日志文件时为 None
    pub file: Option<LogFileInfo>,
    /// 尾部原始文本行（含 tracing 的级别与目标字段）
    pub lines: Vec<String>,
    /// 是否因为超过上限而丢弃了更早的行
    pub truncated: bool,
}

/// 读取最新日志文件的尾部若干行
pub fn read_tail(log_dir: &Path, max_lines: usize) -> Result<LogTail, AppError> {
    let dir_text = log_dir.display().to_string();
    let max_lines = max_lines.clamp(1, 2000);

    let Some((path, info)) = latest_log_file(log_dir)? else {
        return Ok(LogTail {
            log_dir: dir_text,
            file: None,
            lines: Vec::new(),
            truncated: false,
        });
    };

    let file = std::fs::File::open(&path).map_err(|e| log_error("无法打开日志文件", e))?;
    let reader = BufReader::new(file);

    let mut buffer: VecDeque<String> = VecDeque::with_capacity(max_lines);
    let mut truncated = false;

    for line in reader.lines() {
        let line = line.map_err(|e| log_error("读取日志时出错", e))?;
        if buffer.len() == max_lines {
            buffer.pop_front();
            truncated = true;
        }
        buffer.push_back(line);
    }

    Ok(LogTail {
        log_dir: dir_text,
        file: Some(info),
        lines: buffer.into_iter().collect(),
        truncated,
    })
}

/// 列出目录下所有滚动日志文件的元信息（新的在前）
pub fn list_files(log_dir: &Path) -> Result<Vec<LogFileInfo>, AppError> {
    let mut files = collect(log_dir)?;
    files.sort_by(|a, b| b.2.cmp(&a.2));
    Ok(files.into_iter().map(|(info, _, _)| info).collect())
}

fn latest_log_file(log_dir: &Path) -> Result<Option<(PathBuf, LogFileInfo)>, AppError> {
    let mut files = collect(log_dir)?;
    if files.is_empty() {
        return Ok(None);
    }
    files.sort_by(|a, b| b.2.cmp(&a.2));
    Ok(files
        .into_iter()
        .next()
        .map(|(info, path, _)| (path, info)))
}

/// 返回 (元信息, 完整路径, 修改时间)
fn collect(
    log_dir: &Path,
) -> Result<Vec<(LogFileInfo, PathBuf, std::time::SystemTime)>, AppError> {
    if !log_dir.exists() {
        return Ok(Vec::new());
    }

    let entries = std::fs::read_dir(log_dir).map_err(|e| log_error("无法读取日志目录", e))?;
    let mut result = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = match path.file_name().and_then(|n| n.to_str()) {
            Some(name) if name.starts_with("framedeck.log") => name.to_string(),
            _ => continue,
        };

        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);

        result.push((
            LogFileInfo {
                name,
                size_bytes: meta.len(),
                modified_at: humantime_rfc3339(modified),
            },
            path,
            modified,
        ));
    }

    Ok(result)
}

fn humantime_rfc3339(time: std::time::SystemTime) -> String {
    let datetime: chrono::DateTime<chrono::Local> = time.into();
    datetime.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn log_error(message: &str, detail: std::io::Error) -> AppError {
    // 错误码集合是契约（FD-IC-001 6），不为此新增码位，统一按内部错误上报并带上 IO 细节
    AppError::new(ErrorCode::AppInternal, message)
        .with_detail(detail.to_string())
        .with_action(ErrorAction::ViewLogs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fd-logs-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_dir_yields_empty_tail() {
        let dir = temp_dir().join("nope");
        let tail = read_tail(&dir, 10).unwrap();
        assert!(tail.file.is_none());
        assert!(tail.lines.is_empty());
    }

    #[test]
    fn reads_last_lines_and_marks_truncated() {
        let dir = temp_dir();
        let mut file = std::fs::File::create(dir.join("framedeck.log.2026-12-10")).unwrap();
        for index in 0..50 {
            writeln!(file, "line-{index}").unwrap();
        }
        drop(file);

        let tail = read_tail(&dir, 10).unwrap();
        assert_eq!(tail.lines.len(), 10);
        assert_eq!(tail.lines.first().unwrap(), "line-40");
        assert_eq!(tail.lines.last().unwrap(), "line-49");
        assert!(tail.truncated);
        assert!(tail.file.is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ignores_unrelated_files() {
        let dir = temp_dir();
        std::fs::write(dir.join("other.txt"), b"x").unwrap();
        let tail = read_tail(&dir, 5).unwrap();
        assert!(tail.file.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
