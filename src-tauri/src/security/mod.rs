//! 安全基线：路径范围校验。
//!
//! 规则（FD-BE-001 第 12 章）：所有来自前端的路径必须 canonicalize 后
//! 与允许根目录比对，阻断 `..` 穿越、符号链接逃逸与跨盘访问。

use std::path::{Path, PathBuf};

use crate::errors::{AppError, ErrorAction, ErrorCode};

/// 校验 `candidate` 位于 `scope_root` 之内，返回规范化后的绝对路径。
///
/// - `scope_root` 必须已存在（应用自管目录）
/// - `candidate` 必须已存在（用于 realpath 解析符号链接）
pub fn ensure_within_scope(scope_root: &Path, candidate: &Path) -> Result<PathBuf, AppError> {
    let root = scope_root.canonicalize().map_err(|e| {
        AppError::new(
            ErrorCode::AppPermissionDenied,
            format!(
                "FrameDeck 无法访问允许范围目录：{}。",
                scope_root.display()
            ),
        )
        .with_detail(e.to_string())
        .retryable()
        .with_action(ErrorAction::OpenSettings)
    })?;

    let target = candidate.canonicalize().map_err(|e| {
        AppError::new(
            ErrorCode::AppInvalidArgument,
            format!("目标路径不存在或不可访问：{}。", candidate.display()),
        )
        .with_detail(e.to_string())
        .with_action(ErrorAction::RelocatePath)
    })?;

    if target != root && !target.starts_with(&root) {
        return Err(AppError::new(
            ErrorCode::AppPathOutsideScope,
            format!(
                "该路径不在 FrameDeck 允许的目录范围内：{}。",
                target.display()
            ),
        )
        .with_detail(format!("允许范围：{}", root.display()))
        .with_action(ErrorAction::RelocatePath));
    }

    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_root() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fd-scope-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn accepts_path_inside_scope() {
        let root = temp_root();
        let inner = root.join("assets");
        fs::create_dir_all(&inner).unwrap();

        let resolved = ensure_within_scope(&root, &inner).expect("范围内路径应通过");
        assert_eq!(resolved, inner.canonicalize().unwrap());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_path_traversal() {
        let root = temp_root();
        let outside = root
            .parent()
            .unwrap()
            .join(format!("fd-outside-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&outside).unwrap();

        let err = ensure_within_scope(&root, &outside).unwrap_err();
        assert_eq!(err.code, ErrorCode::AppPathOutsideScope);

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn rejects_missing_candidate() {
        let root = temp_root();
        let missing = root.join("not-there");
        let err = ensure_within_scope(&root, &missing).unwrap_err();
        assert_eq!(err.code, ErrorCode::AppInvalidArgument);

        let _ = fs::remove_dir_all(&root);
    }
}
