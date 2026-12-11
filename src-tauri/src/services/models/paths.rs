//! 仓库标识校验。
//!
//! 目录结构不再由这里拼装：安装目标路径来自 `tela-catalog` 清单（与 Tela 官方
//! `diffusion_models/ text_encoders/ vae/ loras/` 结构一致），清单在加载时已校验。
//! 这里只负责把用户/站点给的 `命名空间/模型名` 拆成安全的两段。

use crate::errors::{AppError, ErrorAction, ErrorCode};

/// 校验并拆解 `命名空间/模型名`。
pub fn split_repo(repo: &str) -> Result<(String, String), AppError> {
    let trimmed = repo.trim().trim_matches('/');
    let mut parts = trimmed.split('/');
    let (Some(namespace), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(invalid(
            "模型标识必须形如「命名空间/模型名」，例如 Comfy-Org/MiniMax-H3。",
        ));
    };

    for segment in [namespace, name] {
        if !is_safe_segment(segment) {
            return Err(invalid(&format!(
                "模型标识包含不允许的字符：{segment}。"
            )));
        }
    }

    Ok((namespace.to_string(), name.to_string()))
}

/// 单段路径是否安全：非空、非 `.`/`..`、无分隔符与盘符、无控制字符、长度受限。
fn is_safe_segment(segment: &str) -> bool {
    if segment.is_empty() || segment.len() > 128 {
        return false;
    }
    if segment == "." || segment == ".." {
        return false;
    }
    if segment.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        return false;
    }
    if segment.chars().any(|c| c.is_control()) {
        return false;
    }
    if segment.ends_with('.') || segment.ends_with(' ') {
        return false;
    }
    true
}

fn invalid(message: &str) -> AppError {
    AppError::new(ErrorCode::AppInvalidArgument, message).with_action(ErrorAction::OpenSettings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_normal_repo() {
        let (ns, name) = split_repo("Comfy-Org/MiniMax-H3").unwrap();
        assert_eq!(ns, "Comfy-Org");
        assert_eq!(name, "MiniMax-H3");
    }

    #[test]
    fn rejects_deep_and_absolute_paths() {
        for bad in [
            "a/b/c",
            "../etc",
            "ns/..",
            "C:/Windows",
            "ns\\name",
            "",
            " only-name ",
        ] {
            assert!(split_repo(bad).is_err(), "应拒绝非法仓库标识：{bad:?}");
        }
    }
}
