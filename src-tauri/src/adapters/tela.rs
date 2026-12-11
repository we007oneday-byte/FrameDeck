use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::{SecondsFormat, Utc};

use crate::adapters::common::{file_size, find_in_path};
use crate::domain::engine::{
    DiscoverySource, EngineAdapter, EngineCandidate, EngineConnectionState, EngineDiscoveryResult,
    GuidanceStep,
};

/// Tela 引擎适配器（S1 骨架 + 发现框架）。
///
/// 当前实现：
///   - 按优先级收集候选路径（用户指定 / 应用托管 / PATH / 常见安装位置）
///   - 只做存在性与体积检查，**不执行**未完成契约测试的二进制
///
/// BE-WP05 接入后需要补：
///   - `version` 探测（对锁定版本跑 `--version`，写入版本适配表）
///   - `doctor` 诊断解析与能力矩阵映射
///   - 任务执行的 tokio::process 调用与 Windows Job Object 清理
pub struct TelaAdapter {
    app_managed_dir: Option<PathBuf>,
    user_configured: Option<PathBuf>,
}

impl TelaAdapter {
    pub fn new(app_managed_dir: Option<PathBuf>, user_configured: Option<PathBuf>) -> Self {
        Self {
            app_managed_dir,
            user_configured,
        }
    }

    fn candidate(
        source: DiscoverySource,
        path: PathBuf,
        note: Option<&str>,
    ) -> EngineCandidate {
        let exists = path.is_file();
        EngineCandidate {
            source,
            path: path.display().to_string(),
            exists,
            size_bytes: if exists { file_size(&path) } else { None },
            version: None,
            note: note.map(str::to_string),
        }
    }

    fn collect(&self) -> Vec<EngineCandidate> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut out: Vec<EngineCandidate> = Vec::new();

        let mut push = |candidate: EngineCandidate| {
            let key = candidate.path.to_lowercase();
            if seen.insert(key) {
                out.push(candidate);
            }
        };

        if let Some(path) = &self.user_configured {
            push(Self::candidate(DiscoverySource::UserConfigured, path.clone(), None));
        }

        if let Some(dir) = &self.app_managed_dir {
            push(Self::candidate(
                DiscoverySource::AppManaged,
                dir.join("tela.exe"),
                Some("应用托管目录"),
            ));
            push(Self::candidate(
                DiscoverySource::AppManaged,
                dir.join("bin").join("tela.exe"),
                Some("应用托管子目录"),
            ));
        }

        if let Some(found) = find_in_path("tela.exe") {
            push(Self::candidate(DiscoverySource::SystemPath, found, Some("系统 PATH")));
        }

        for path in common_locations() {
            push(Self::candidate(DiscoverySource::CommonLocation, path, None));
        }

        out
    }
}

impl EngineAdapter for TelaAdapter {
    fn discover(&self) -> EngineDiscoveryResult {
        let candidates = self.collect();
        let selected = candidates.iter().find(|c| c.exists).cloned();
        let state = if selected.is_some() {
            EngineConnectionState::Ready
        } else {
            EngineConnectionState::NotFound
        };

        let guidance = if selected.is_none() {
            install_guidance()
        } else {
            Vec::new()
        };

        EngineDiscoveryResult {
            state,
            selected,
            candidates,
            guidance,
            doc_url: "https://github.com/sfumato-ai/tela".to_string(),
            probed_at: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
            version_probe_enabled: false,
        }
    }
}

/// 常见安装位置（不含注册表；注册表发现随 BE-WP05 一起做）
fn common_locations() -> Vec<PathBuf> {
    let mut out = Vec::new();

    for var in ["ProgramFiles", "LOCALAPPDATA", "USERPROFILE"] {
        if let Some(base) = std::env::var_os(var) {
            let base = PathBuf::from(base);
            out.push(base.join("Tela").join("tela.exe"));
            out.push(base.join("Programs").join("Tela").join("tela.exe"));
        }
    }

    if let Some(home) = std::env::var_os("USERPROFILE") {
        out.push(
            Path::new(&home)
                .join(".tela")
                .join("bin")
                .join("tela.exe"),
        );
    }

    out
}

/// 未检测到引擎时的安装引导。文案遵循 FD-FE-001 8.3：
/// 说清“缺什么、怎么办”，不出现「引擎错误」这类无法行动的提示。
fn install_guidance() -> Vec<GuidanceStep> {
    vec![
        GuidanceStep {
            order: 1,
            title: "获取安装包".to_string(),
            detail: "从 Tela 官方发布页面下载 Windows x64 版本。具体发布渠道与安装方式以官方说明为准，发布前需由负责人复核版本与许可（BUSL-1.1）。".to_string(),
        },
        GuidanceStep {
            order: 2,
            title: "安装到固定目录".to_string(),
            detail: "建议安装到不含中文与空格的路径（例如 D:\\Tela），方便后续版本管理与诊断日志定位。".to_string(),
        },
        GuidanceStep {
            order: 3,
            title: "登记路径".to_string(),
            detail: "安装完成后点击本页「选择 tela.exe」直接登记完整路径，FrameDeck 会校验文件名并把路径保存到本地设置库。也可以把 tela.exe 放到系统 PATH 或应用托管目录。".to_string(),
        },
        GuidanceStep {
            order: 4,
            title: "重新检测".to_string(),
            detail: "回到本页点击「重新检测」。检测通过后引擎状态会变为就绪，版本与 doctor 诊断随 BE-WP05 补齐。".to_string(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fd-tela-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reports_not_found_with_guidance_when_nothing_installed() {
        let adapter = TelaAdapter::new(None, None);
        let result = adapter.discover();

        // 若开发机恰好装了 Tela，这条断言会被跳过（不代表实现错误）
        if result.state == EngineConnectionState::NotFound {
            assert!(result.selected.is_none());
            assert_eq!(result.guidance.len(), 4);
            assert!(!result.version_probe_enabled);
        }
    }

    #[test]
    fn detects_binary_in_app_managed_dir() {
        let dir = temp_dir();
        let exe = dir.join("tela.exe");
        std::fs::write(&exe, b"fake").unwrap();

        let adapter = TelaAdapter::new(Some(dir.clone()), None);
        let result = adapter.discover();

        let selected = result.selected.expect("应发现托管目录中的 tela.exe");
        assert_eq!(selected.source, DiscoverySource::AppManaged);
        assert!(selected.version.is_none(), "未完成契约测试前不得伪造版本号");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn user_configured_path_takes_priority() {
        let dir = temp_dir();
        let exe = dir.join("tela.exe");
        std::fs::write(&exe, b"fake").unwrap();

        let adapter = TelaAdapter::new(Some(dir.clone()), Some(exe.clone()));
        let result = adapter.discover();

        assert_eq!(
            result.selected.unwrap().source,
            DiscoverySource::UserConfigured
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
