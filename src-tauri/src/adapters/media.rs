use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::adapters::common::{file_size, find_in_path, probe_first_line};

/// 媒体工具探测结果（FFmpeg / FFprobe）。
///
/// 探测顺序：应用托管目录 → 系统 PATH。
/// 只读取 `-version` 第一行，不执行任何编解码操作。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaTool {
    pub name: String,
    pub path: String,
    pub version: String,
    pub source: String,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaToolsReport {
    pub ffmpeg: Option<MediaTool>,
    pub ffprobe: Option<MediaTool>,
    pub probed_at: String,
}

pub fn probe_tools(app_managed_dir: Option<&Path>) -> MediaToolsReport {
    MediaToolsReport {
        ffmpeg: probe_one("ffmpeg", app_managed_dir),
        ffprobe: probe_one("ffprobe", app_managed_dir),
        probed_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    }
}

fn probe_one(name: &str, app_managed_dir: Option<&Path>) -> Option<MediaTool> {
    let exe = format!("{name}.exe");

    let mut candidates: Vec<(PathBuf, &str)> = Vec::new();
    if let Some(dir) = app_managed_dir {
        candidates.push((dir.join(&exe), "app_managed"));
    }
    if let Some(found) = find_in_path(&exe) {
        candidates.push((found, "system_path"));
    }

    for (path, source) in candidates {
        if !path.is_file() {
            continue;
        }
        let Some(line) = probe_first_line(&path, "-version") else {
            continue;
        };
        // 形如 "ffmpeg version 6.1.1-essentials_build-www.gyan.dev Copyright ..."
        let version = line
            .split_whitespace()
            .nth(2)
            .unwrap_or("unknown")
            .to_string();

        return Some(MediaTool {
            name: name.to_string(),
            path: path.display().to_string(),
            version,
            source: source.to_string(),
            size_bytes: file_size(&path),
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_tools_yield_none_without_panicking() {
        // 传入不存在的托管目录，且假定测试机 PATH 中的结果只影响 Some/None，不 panic
        let dir = std::env::temp_dir().join(format!("fd-media-{}", uuid::Uuid::new_v4()));
        let report = probe_tools(Some(&dir));
        assert!(report.probed_at.ends_with('Z'));
        // 不强制断言为 None：开发机可能已安装 FFmpeg
        if let Some(ffmpeg) = report.ffmpeg {
            assert!(!ffmpeg.version.is_empty());
            assert!(ffmpeg.path.ends_with("ffmpeg.exe") || ffmpeg.path.ends_with("ffmpeg"));
        }
    }
}
