//! 模型服务。
//!
//! 两条互不干扰的路径，避免把「社区模型」误当成「Tela 可运行模型」：
//!
//! 1. **官方清单（唯一可安装来源）**：`catalog` 内置 Tela 官方点名的权重，
//!    每条目带角色（生成模型 / 视频 VAE / 图像 VAE / 音频 VAE / 文本编码器 / LoRA），
//!    生成模型声明它必须配哪些角色，缺任一件都判定为不可用。
//!    Tela 只针对 MiniMax-H3 构建，因此不做「任意 HF 模型都能跑」的假设。
//! 2. **社区浏览（只读）**：HuggingFace 镜像与魔搭的检索/详情，仅供查资料，
//!    不提供安装入口——未经验证的仓库不写进 `TELA_MODELS`。
//!
//! 网络访问统一走系统 `curl.exe`（见 `http`）：本机 cargo 无法出网，
//! 且 curl 自带重定向与 TLS，更适合下大文件。

pub mod catalog;
pub mod download;
pub mod hf;
pub mod http;
pub mod modelscope;
pub mod paths;

use crate::domain::model::{ModelDetail, ModelSearchResult, ModelSource};
use crate::errors::{AppError, ErrorAction, ErrorCode};

use self::http::CurlClient;

pub use catalog::MODELS_DIR_NAME;

/// 解析前端传来的来源标识。
pub fn parse_source(raw: &str) -> Result<ModelSource, AppError> {
    ModelSource::parse(raw).ok_or_else(|| {
        AppError::new(
            ErrorCode::AppInvalidArgument,
            format!("未知的模型来源：{raw}。仅支持 huggingface 与 modelscope。"),
        )
        .with_action(ErrorAction::OpenSettings)
    })
}

/// 社区检索（只读）。魔搭公开接口不支持关键词过滤，返回值里会带 `note` 说明。
pub fn search(
    curl: &CurlClient,
    hf_endpoint: &str,
    hf_token: Option<&str>,
    modelscope_token: Option<&str>,
    source: ModelSource,
    query: &str,
    limit: usize,
) -> Result<ModelSearchResult, AppError> {
    let limit = limit.clamp(1, 50);
    let query = query.trim();

    match source {
        ModelSource::HuggingFace => {
            let items = hf::search(curl, hf_endpoint, hf_token, query, limit)?;
            Ok(ModelSearchResult {
                source,
                query: query.to_string(),
                items,
                note: Some(
                    "社区来源仅用于查资料。Tela 只运行 MiniMax-H3 系列，未在官方清单中的仓库不提供安装。"
                        .to_string(),
                ),
            })
        }
        ModelSource::ModelScope => {
            let mut items = modelscope::featured(curl, modelscope_token, limit)?;
            if !query.is_empty() {
                items.sort_by_key(|item| {
                    !item.repo_id.to_lowercase().contains(&query.to_lowercase())
                });
            }
            Ok(ModelSearchResult {
                source,
                query: query.to_string(),
                items,
                note: Some(format!(
                    "{} 社区来源不提供安装入口。",
                    modelscope::LIST_NOTE
                )),
            })
        }
    }
}

/// 社区详情（只读，不写本地目录）。
pub fn detail(
    curl: &CurlClient,
    hf_endpoint: &str,
    hf_token: Option<&str>,
    modelscope_token: Option<&str>,
    source: ModelSource,
    repo_id: &str,
) -> Result<ModelDetail, AppError> {
    let repo_id = repo_id.trim().trim_matches('/').to_string();
    paths::split_repo(&repo_id)?;

    match source {
        ModelSource::HuggingFace => hf::detail(curl, hf_endpoint, hf_token, &repo_id),
        ModelSource::ModelScope => {
            let mut detail = modelscope::detail(curl, modelscope_token, &repo_id)?;
            let files = modelscope::files(curl, modelscope_token, &repo_id).unwrap_or_default();
            if !files.is_empty() {
                if let Some(total) = modelscope::total_size(&files) {
                    detail.total_size_bytes = Some(total);
                }
                detail.files = files;
            }
            Ok(detail)
        }
    }
}

/// 模型库状态（官方清单 + 本机文件探测）。
pub fn library_status(root: &std::path::Path) -> Result<crate::domain::catalog::CatalogStatus, AppError> {
    catalog::status(root)
}
