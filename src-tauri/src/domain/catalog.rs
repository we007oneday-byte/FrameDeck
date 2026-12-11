//! Tela / MiniMax-H3 模型清单契约。
//!
//! 事实源：`resources/tela-catalog.json`，内容来自 Tela 官方 README、Tela CLI 文档与
//! MiniMax-H3 模型卡，并由 `docs/reference/` 下的原文副本佐证。
//!
//! 设计要点：Tela 只针对 MiniMax-H3 构建，所以这里不做「任意 HF 模型都能装」的假设。
//! 每个条目都有明确的**角色**（生成模型 / 解码器 / 编码器 / LoRA …），
//! 生成模型通过 `requires` 声明它必须配哪些角色——这就是「有生成模型、没解码器」的拦截点。

use serde::{Deserialize, Serialize};

/// 权重在推理流程中的角色。解码器（视频/图像/音频）与生成模型分属不同角色，
/// 不能互相替代，这是 Adapter 侧拼装时的硬约束。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelRole {
    /// 视频 DiT（Ref2VA / FL2VA 等生成模型）
    VideoDit,
    /// 图像 DiT（16.82 MP 静帧）
    ImageDit,
    /// Qwen3-VL 文本/视觉编码器
    TextEncoder,
    /// 视频 VAE 解码器
    VideoVae,
    /// 2D 图像 VAE 解码器
    ImageVae,
    /// BigVGAN 音频 VAE 解码器
    AudioVae,
    /// pi-H3 DWD 适配器：自带解码头，可替代视频 VAE
    DwdAdapter,
    /// LoRA / 蒸馏器
    Lora,
}

impl ModelRole {
    pub fn key(self) -> &'static str {
        match self {
            ModelRole::VideoDit => "video_dit",
            ModelRole::ImageDit => "image_dit",
            ModelRole::TextEncoder => "text_encoder",
            ModelRole::VideoVae => "video_vae",
            ModelRole::ImageVae => "image_vae",
            ModelRole::AudioVae => "audio_vae",
            ModelRole::DwdAdapter => "dwd_adapter",
            ModelRole::Lora => "lora",
        }
    }

    /// 是否为「解码器」角色（UI 用来单独分组并强调缺件）
    pub fn is_decoder(self) -> bool {
        matches!(
            self,
            ModelRole::VideoVae | ModelRole::ImageVae | ModelRole::AudioVae
        )
    }

    /// 是否为生成模型（必须检查依赖）
    pub fn is_generator(self) -> bool {
        matches!(self, ModelRole::VideoDit | ModelRole::ImageDit)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogFile {
    /// 站点仓库内路径，用于拼下载直链
    pub remote: String,
    /// 落地到 `TELA_MODELS` 下的相对路径（官方目录结构）
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItem {
    pub id: String,
    pub role: ModelRole,
    pub label: String,
    /// HuggingFace 仓库，形如 `Comfy-Org/MiniMax-H3`
    pub repo: String,
    /// 量化精度标签，仅用于展示与筛选
    pub precision: String,
    /// 架构要求：`all` 或 `sm_120` 这类 CUDA 架构
    pub arch: String,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    pub files: Vec<CatalogFile>,
    /// 必需的角色依赖（由 Tela 官方文档推导）
    #[serde(default)]
    pub requires: Vec<ModelRole>,
    /// 是否支持音频输出（支持时还需要音频 VAE）
    #[serde(default)]
    pub supports_audio: bool,
    /// 文件清单是否已与站点实测核对
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub docs_url: Option<String>,
}

impl CatalogItem {
    pub fn total_size(&self) -> Option<u64> {
        self.size_bytes
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogStack {
    pub id: String,
    pub label: String,
    pub description: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogSource {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub schema: u32,
    pub captured_at: String,
    pub engine: String,
    pub engine_repo: String,
    pub notice: String,
    pub sources: Vec<CatalogSource>,
    pub stacks: Vec<CatalogStack>,
    pub items: Vec<CatalogItem>,
}

/// 单个条目的本机状态。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItemStatus {
    pub item: CatalogItem,
    /// 本条目自己的文件是否齐全且体积一致
    pub installed: bool,
    pub installed_bytes: u64,
    /// 缺失的文件（仓库内路径），用于界面直接列出
    ///
    /// 契约：即使为空也始终序列化为 `[]`。前端按固定结构消费，
    /// 字段被省略会直接触发渲染期 `undefined.length`，整块界面白屏。
    #[serde(default)]
    pub missing_files: Vec<String>,
    /// 存在但体积不符的文件：视为未完成下载或损坏（始终序列化，理由同上）
    #[serde(default)]
    pub incomplete_files: Vec<String>,
    /// 缺少的依赖角色（生成模型专用，始终序列化，理由同上）
    #[serde(default)]
    pub missing_roles: Vec<ModelRole>,
    /// pi-H3 DWD 适配器已安装，视频 VAE 可以缺
    #[serde(default)]
    pub video_vae_bypassed: bool,
    /// 生成模型支持音频，但本机没有音频解码器（可出无声视频，需明确提示）
    #[serde(default)]
    pub audio_decoder_missing: bool,
    /// 是否可被 Tela 直接使用：自身齐全 + 依赖齐全
    pub usable: bool,
}

/// 模型库整体状态。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogStatus {
    pub catalog: Catalog,
    pub items: Vec<CatalogItemStatus>,
    pub stacks: Vec<StackStatus>,
    /// 模型根目录（TELA_MODELS）
    pub root: String,
    /// 已安装条目合计占用
    pub installed_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StackStatus {
    pub stack: CatalogStack,
    /// 组合内已完成条目 / 总条目
    pub installed_items: usize,
    pub total_items: usize,
    /// 组合内所有生成模型的依赖是否齐全
    pub usable: bool,
    /// 组合内缺失的条目（始终序列化为 `[]`，理由同 CatalogItemStatus）
    #[serde(default)]
    pub missing_items: Vec<String>,
}
