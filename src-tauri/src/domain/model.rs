use serde::{Deserialize, Serialize};

/// 模型来源站点。
///
/// HuggingFace 在国内直连不可用，默认走 `hf-mirror.com` 镜像（端点可在设置里覆盖）；
/// 魔搭（ModelScope）为国内站点，直连可用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelSource {
    HuggingFace,
    ModelScope,
}

impl ModelSource {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "huggingface" | "hf" => Some(ModelSource::HuggingFace),
            "modelscope" | "ms" | "moda" => Some(ModelSource::ModelScope),
            _ => None,
        }
    }

    /// 本地目录中的子目录名（同时作为前端展示键）
    pub fn key(self) -> &'static str {
        match self {
            ModelSource::HuggingFace => "huggingface",
            ModelSource::ModelScope => "modelscope",
        }
    }
}

/// 搜索结果条目。字段全部来自站点真实响应，缺什么就省略，不做补零。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSummary {
    pub source: ModelSource,
    /// `命名空间/模型名`，例如 `Wan-AI/Wan2.2-T2V-A14B`
    pub repo_id: String,
    pub display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloads: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub likes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// 始终序列化为 `[]`：前端按固定数组消费，省略字段会导致渲染期报错
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// 站点标注需要同意条款（HF gated / 魔搭 gated）
    #[serde(default)]
    pub gated: bool,
    #[serde(default)]
    pub private: bool,
}

/// 模型仓库中的单个文件。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelFile {
    /// 仓库内相对路径，例如 `high_noise_model/diffusion_pytorch_model.safetensors`
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    /// 站点标记为 LFS（真实权重）文件
    #[serde(default)]
    pub is_lfs: bool,
}

/// 模型详情：搜索列表点进来后的完整信息 + 文件清单。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDetail {
    pub source: ModelSource,
    pub repo_id: String,
    pub display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// 始终序列化为 `[]`（理由同 ModelSummary::tags）
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloads: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub likes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// 文件体积合计；站点未返回全部体积时为 None（不估算）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_size_bytes: Option<u64>,
    pub files: Vec<ModelFile>,
    /// 站点上的模型主页，便于用户在浏览器核对
    pub web_url: String,
    /// 已下载到本机时的目录与占用
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_size_bytes: Option<u64>,
}

/// 本机已下载的模型（扫描模型目录得到，不是站点数据）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalModel {
    pub source: ModelSource,
    pub repo_id: String,
    pub dir: String,
    pub size_bytes: u64,
    pub file_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl DownloadState {
    pub fn as_str(self) -> &'static str {
        match self {
            DownloadState::Queued => "queued",
            DownloadState::Running => "running",
            DownloadState::Succeeded => "succeeded",
            DownloadState::Failed => "failed",
            DownloadState::Cancelled => "cancelled",
        }
    }

    pub fn is_finished(self) -> bool {
        matches!(
            self,
            DownloadState::Succeeded | DownloadState::Failed | DownloadState::Cancelled
        )
    }
}

/// 一个安装任务（一次可以包含多个文件，按顺序下载）。
///
/// 安装只由 `tela-catalog` 清单驱动：任务记录它安装了哪些清单条目，
/// 界面据此把进度、结果与「模型库」里的条目对应起来。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDownloadJob {
    pub job_id: String,
    /// 展示名，例如「视频生成 · 官方 INT8 全套」或首件条目名
    pub label: String,
    /// 本次涉及的清单条目 id
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub item_ids: Vec<String>,
    pub state: DownloadState,
    pub files_total: usize,
    pub files_done: usize,
    /// 已写入磁盘的字节数（真实统计，不含估算）
    pub downloaded_bytes: u64,
    /// 清单给出的总体积；未知时省略
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_file: Option<String>,
    pub target_dir: String,
    pub started_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSearchResult {
    pub source: ModelSource,
    pub query: String,
    pub items: Vec<ModelSummary>,
    /// 站点能力差异说明（例如魔搭公开接口不支持关键词检索），前端原样展示
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// 模型来源相关的可配置项。Token 只回传「是否已配置」，不回传明文。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSettings {
    pub model_dir: String,
    pub model_dir_is_default: bool,
    pub hf_endpoint: String,
    pub hf_endpoint_is_default: bool,
    pub hf_token_set: bool,
    pub modelscope_token_set: bool,
    /// 代理策略：`auto`（跟随系统代理）/ `off`（直连）/ `manual`（使用 proxy_url）
    pub proxy_mode: String,
    /// `manual` 模式下的代理地址
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
    /// 当前实际生效的代理；`None` 表示直连。用于界面如实展示「到底走没走代理」
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_effective: Option<String>,
}
