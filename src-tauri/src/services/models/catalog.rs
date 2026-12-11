//! Tela 模型清单的加载、校验与本机状态计算。
//!
//! 这里不联网：清单内置在二进制里（`resources/tela-catalog.json`），
//! 本机状态完全靠文件系统探测，因此离线也能准确回答「缺哪个解码器」。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::domain::catalog::{
    Catalog, CatalogItem, CatalogItemStatus, CatalogStack, CatalogStatus, ModelRole, StackStatus,
};
use crate::errors::{AppError, ErrorCode};

/// 内置清单原文。修改清单只需改 JSON，不需要改 Rust。
const RAW_CATALOG: &str = include_str!("../../../resources/tela-catalog.json");

/// 模型根目录名（`<应用本地数据目录>/models`），内部结构与 Tela 官方一致。
pub const MODELS_DIR_NAME: &str = "models";

/// 允许落盘的顶层目录（与 Tela 官方目录结构一致）。
const ALLOWED_ROOTS: [&str; 6] = [
    "diffusion_models",
    "text_encoders",
    "vae",
    "loras",
    "plato_keys",
    "refmods",
];

/// 解析并校验内置清单。校验失败说明清单本身写错了，属于打包事故。
pub fn load() -> Result<Catalog, AppError> {
    let catalog: Catalog = serde_json::from_str(RAW_CATALOG)
        .map_err(|e| AppError::internal(format!("内置模型清单损坏：{e}")))?;
    validate(&catalog)?;
    Ok(catalog)
}

fn validate(catalog: &Catalog) -> Result<(), AppError> {
    if catalog.schema != 1 {
        return Err(AppError::internal(format!(
            "模型清单 schema 版本不受支持：{}",
            catalog.schema
        )));
    }

    let mut ids = HashSet::new();
    for item in &catalog.items {
        if !ids.insert(item.id.as_str()) {
            return Err(AppError::internal(format!("模型清单存在重复 id：{}", item.id)));
        }
        if item.files.is_empty() {
            return Err(AppError::internal(format!(
                "模型条目 {} 没有文件",
                item.id
            )));
        }
        for file in &item.files {
            let first = file.target.split('/').next().unwrap_or_default();
            if !ALLOWED_ROOTS.contains(&first) {
                return Err(AppError::internal(format!(
                    "模型条目 {} 的落地路径不在 Tela 目录结构内：{}",
                    item.id, file.target
                )));
            }
            if file.target.contains("..") || file.remote.contains("..") {
                return Err(AppError::internal(format!(
                    "模型条目 {} 的路径包含上级目录：{}",
                    item.id, file.target
                )));
            }
        }
    }

    for stack in &catalog.stacks {
        for id in &stack.items {
            if !ids.contains(id.as_str()) {
                return Err(AppError::internal(format!(
                    "组合 {} 引用了不存在的条目：{id}",
                    stack.id
                )));
            }
        }
    }

    Ok(())
}

/// 计算某个模型目录下所有条目的状态。
pub fn status(root: &Path) -> Result<CatalogStatus, AppError> {
    let catalog = load()?;
    Ok(compute(&catalog, root))
}

/// 用给定清单计算状态（测试可传入小体积清单，避免真的写出 20GB 文件）。
fn compute(catalog: &Catalog, root: &Path) -> CatalogStatus {
    // 先算出每个条目自身是否齐全，再据此判断依赖是否满足
    let mut own_ok: Vec<bool> = Vec::with_capacity(catalog.items.len());
    for item in &catalog.items {
        own_ok.push(item_complete(root, item));
    }

    let installed_roles: HashSet<ModelRole> = catalog
        .items
        .iter()
        .zip(own_ok.iter())
        .filter(|(_, ok)| **ok)
        .map(|(item, _)| item.role)
        .collect();

    let dwd_installed = installed_roles.contains(&ModelRole::DwdAdapter);

    let mut statuses = Vec::with_capacity(catalog.items.len());
    let mut installed_bytes = 0_u64;

    for (item, complete) in catalog.items.iter().zip(own_ok.iter()) {
        let (missing_files, incomplete_files, bytes) = inspect_files(root, item);
        if *complete {
            installed_bytes += bytes;
        }

        let mut missing_roles = Vec::new();
        for role in &item.requires {
            if installed_roles.contains(role) {
                continue;
            }
            // pi-H3 DWD 自带解码头，是文档明确允许「没有视频 VAE」的唯一路径
            if *role == ModelRole::VideoVae && dwd_installed {
                continue;
            }
            missing_roles.push(*role);
        }

        let video_vae_bypassed = item.requires.contains(&ModelRole::VideoVae)
            && !installed_roles.contains(&ModelRole::VideoVae)
            && dwd_installed;

        let audio_decoder_missing = item.supports_audio
            && installed_roles.contains(&ModelRole::AudioVae) == false;

        let usable = *complete && missing_roles.is_empty();

        statuses.push(CatalogItemStatus {
            item: item.clone(),
            installed: *complete,
            installed_bytes: bytes,
            missing_files,
            incomplete_files,
            missing_roles,
            video_vae_bypassed,
            audio_decoder_missing,
            usable,
        });
    }

    let stacks = catalog
        .stacks
        .iter()
        .map(|stack| stack_status(stack, &statuses))
        .collect();

    CatalogStatus {
        catalog: catalog.clone(),
        items: statuses,
        stacks,
        root: root.display().to_string(),
        installed_bytes,
    }
}

fn stack_status(stack: &CatalogStack, statuses: &[CatalogItemStatus]) -> StackStatus {
    let mut installed_items = 0;
    let mut usable = true;
    let mut missing = Vec::new();

    for id in &stack.items {
        let Some(status) = statuses.iter().find(|s| &s.item.id == id) else {
            continue;
        };
        if status.installed {
            installed_items += 1;
        } else {
            missing.push(status.item.label.clone());
        }
        if !status.usable || status.audio_decoder_missing {
            usable = false;
        }
    }

    StackStatus {
        stack: stack.clone(),
        installed_items,
        total_items: stack.items.len(),
        usable,
        missing_items: missing,
    }
}

/// 条目自身是否齐全：文件都在，且已知体积时长度一致（保持精简：单文件条目按 size_bytes 比对）。
fn item_complete(root: &Path, item: &CatalogItem) -> bool {
    let (missing, incomplete, _) = inspect_files(root, item);
    missing.is_empty() && incomplete.is_empty()
}

fn inspect_files(root: &Path, item: &CatalogItem) -> (Vec<String>, Vec<String>, u64) {
    let mut missing = Vec::new();
    let mut incomplete = Vec::new();
    let mut bytes = 0_u64;

    for file in &item.files {
        let path: PathBuf = root.join(&file.target);
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => {
                bytes += meta.len();
                // 只有单文件条目才能用条目级 size_bytes 做完整性判断
                if item.files.len() == 1 {
                    if let Some(expected) = item.size_bytes {
                        if meta.len() != expected {
                            incomplete.push(file.remote.clone());
                        }
                    }
                }
            }
            _ => missing.push(file.remote.clone()),
        }
    }

    (missing, incomplete, bytes)
}

/// 待下载文件（命令层据此生成下载任务）。
pub fn download_plan(
    catalog: &Catalog,
    item_ids: &[String],
    root: &Path,
) -> Result<Vec<PlannedFile>, AppError> {
    let mut plan = Vec::new();
    let mut seen = HashSet::new();

    for id in item_ids {
        let item = catalog
            .items
            .iter()
            .find(|item| &item.id == id)
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::AppInvalidArgument,
                    format!("模型清单里没有这个条目：{id}。"),
                )
            })?;

        for file in &item.files {
            if !seen.insert(file.target.clone()) {
                continue;
            }
            let target = root.join(&file.target);
            if target.is_file() {
                // 已经完整的不重复下载
                if let Some(expected) = item.size_bytes {
                    if item.files.len() == 1
                        && std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0) == expected
                    {
                        continue;
                    }
                } else {
                    continue;
                }
            }
            plan.push(PlannedFile {
                item_id: item.id.clone(),
                repo: item.repo.clone(),
                remote: file.remote.clone(),
                target: file.target.clone(),
                size_bytes: if item.files.len() == 1 {
                    item.size_bytes
                } else {
                    None
                },
            });
        }
    }

    if plan.is_empty() {
        return Err(AppError::new(
            ErrorCode::AppInvalidArgument,
            "所选模型都已在本机，且体积与清单一致，无需下载。",
        ));
    }

    Ok(plan)
}

#[derive(Debug, Clone)]
pub struct PlannedFile {
    pub item_id: String,
    pub repo: String,
    pub remote: String,
    pub target: String,
    pub size_bytes: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_parses_and_validates() {
        let catalog = load().expect("内置清单必须可解析");
        assert!(catalog.items.len() >= 15, "清单条目过少，可能被截断");
        assert!(!catalog.stacks.is_empty());

        // 三件套角色必须齐全，否则「有生成模型没解码器」的检查无从谈起
        for role in [
            ModelRole::VideoDit,
            ModelRole::ImageDit,
            ModelRole::TextEncoder,
            ModelRole::VideoVae,
            ModelRole::ImageVae,
            ModelRole::AudioVae,
        ] {
            assert!(
                catalog.items.iter().any(|item| item.role == role),
                "清单缺少角色：{}",
                role.key()
            );
        }
    }

    #[test]
    fn video_generators_require_both_text_and_video_decoder() {
        let catalog = load().unwrap();
        for item in catalog.items.iter().filter(|i| i.role == ModelRole::VideoDit) {
            assert!(
                item.requires.contains(&ModelRole::TextEncoder),
                "{} 没声明文本编码器依赖",
                item.id
            );
            assert!(
                item.requires.contains(&ModelRole::VideoVae),
                "{} 没声明视频解码器依赖",
                item.id
            );
        }
    }

    #[test]
    fn image_generators_require_image_vae_not_video_vae() {
        let catalog = load().unwrap();
        for item in catalog.items.iter().filter(|i| i.role == ModelRole::ImageDit) {
            assert!(item.requires.contains(&ModelRole::ImageVae));
            assert!(
                !item.requires.contains(&ModelRole::VideoVae),
                "图像模型不该依赖视频 VAE"
            );
        }
    }

    /// 把真实清单的条目体积压到 8 字节：测试只关心依赖关系与文件是否存在，
    /// 没必要真的落 20GB 文件（Windows 非稀疏文件会直接占满磁盘）。
    fn tiny_catalog() -> Catalog {
        let mut catalog = load().unwrap();
        for item in &mut catalog.items {
            item.size_bytes = Some(8);
        }
        catalog
    }

    fn tmp_root() -> TempRoot {
        TempRoot::new()
    }

    /// 测试临时目录：即使断言 panic，Drop 也会清理，避免残留大文件。
    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("fd-catalog-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl std::ops::Deref for TempRoot {
        type Target = Path;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// 测试只关心“文件存在且体积匹配”，统一写 8 字节。
    /// 绝不使用清单里的真实体积：Windows 的 `set_len` 会实际分配磁盘，
    /// 之前就因此留下过 19.5 GB 的零填充临时文件。
    fn fake_install(root: &Path, item: &CatalogItem) {
        for file in &item.files {
            let path = root.join(&file.target);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let handle = std::fs::File::create(&path).unwrap();
            handle.set_len(8).unwrap();
        }
    }

    #[test]
    fn missing_everything_reports_all_decoders() {
        let root = tmp_root();
        let report = compute(&tiny_catalog(), &root);
        let ref2va = report
            .items
            .iter()
            .find(|s| s.item.id == "h3-ref2va-int8")
            .unwrap();

        assert!(!ref2va.installed);
        assert!(!ref2va.usable);
        assert!(ref2va.missing_roles.contains(&ModelRole::VideoVae));
        assert!(ref2va.missing_roles.contains(&ModelRole::TextEncoder));
        assert!(ref2va.audio_decoder_missing);

    }

    #[test]
    fn generator_usable_only_after_decoders_installed() {
        let root = tmp_root();
        let catalog = tiny_catalog();
        let by_id = |id: &str| catalog.items.iter().find(|i| i.id == id).unwrap();

        fake_install(&root, by_id("h3-ref2va-int8"));
        let report = compute(&tiny_catalog(), &root);
        let ref2va = report
            .items
            .iter()
            .find(|s| s.item.id == "h3-ref2va-int8")
            .unwrap();
        assert!(ref2va.installed, "自身的文件已补齐");
        assert!(!ref2va.usable, "缺文本编码器/视频 VAE 时不得标记可用");
        assert!(ref2va.missing_roles.contains(&ModelRole::VideoVae));

        fake_install(&root, by_id("qwen3vl-32b-int8"));
        fake_install(&root, by_id("h3-video-vae-int8"));
        fake_install(&root, by_id("h3-audio-vae"));

        let report = compute(&tiny_catalog(), &root);
        let ref2va = report
            .items
            .iter()
            .find(|s| s.item.id == "h3-ref2va-int8")
            .unwrap();
        assert!(ref2va.usable);
        assert!(ref2va.missing_roles.is_empty());
        assert!(!ref2va.audio_decoder_missing);

    }

    #[test]
    fn dwd_adapter_allows_missing_video_vae() {
        let root = tmp_root();
        let catalog = tiny_catalog();
        let by_id = |id: &str| catalog.items.iter().find(|i| i.id == id).unwrap();

        for id in ["h3-fl2va-int8", "qwen3vl-32b-int8", "pi-h3-4step-dwd"] {
            fake_install(&root, by_id(id));
        }

        let report = compute(&tiny_catalog(), &root);
        let fl2va = report
            .items
            .iter()
            .find(|s| s.item.id == "h3-fl2va-int8")
            .unwrap();
        assert!(fl2va.usable, "DWD 适配器可替代视频 VAE");
        assert!(fl2va.video_vae_bypassed);

    }

    #[test]
    fn truncated_file_is_not_treated_as_installed() {
        let root = tmp_root();
        let catalog = tiny_catalog();
        let item = catalog
            .items
            .iter()
            .find(|i| i.id == "h3-audio-vae")
            .unwrap();

        let path = root.join(&item.files[0].target);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, vec![0_u8; 16]).unwrap();

        let report = compute(&tiny_catalog(), &root);
        let audio = report
            .items
            .iter()
            .find(|s| s.item.id == "h3-audio-vae")
            .unwrap();
        assert!(!audio.installed, "体积不符不能算已安装");
        assert_eq!(audio.incomplete_files.len(), 1);

    }

    #[test]
    fn download_plan_skips_complete_files() {
        let root = tmp_root();
        let catalog = tiny_catalog();
        let item = catalog
            .items
            .iter()
            .find(|i| i.id == "h3-audio-vae")
            .unwrap();
        fake_install(&root, item);

        let err = download_plan(&catalog, &["h3-audio-vae".to_string()], &root).unwrap_err();
        assert_eq!(err.code, ErrorCode::AppInvalidArgument);

        let plan = download_plan(
            &catalog,
            &["h3-audio-vae".to_string(), "h3-video-vae-int8".to_string()],
            &root,
        )
        .unwrap();
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].item_id, "h3-video-vae-int8");

    }

    #[test]
    fn unknown_item_is_rejected() {
        let root = tmp_root();
        let catalog = tiny_catalog();
        let err = download_plan(&catalog, &["nope".to_string()], &root).unwrap_err();
        assert_eq!(err.code, ErrorCode::AppInvalidArgument);
    }
}
