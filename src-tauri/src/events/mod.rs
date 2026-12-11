//! 事件定义：事件名与载荷必须与 FD-IC-001 第 4 章逐字一致。
//! 前端 `src/services/events/bus.ts` 中的类型必须与此保持同步。

/// 事件名常量（domain:action）
pub mod names {
    pub const ENGINE_STATUS: &str = "engine:status";
    pub const ENGINE_DIAGNOSTIC_PROGRESS: &str = "engine:diagnostic_progress";
    pub const TASK_CREATED: &str = "task:created";
    pub const TASK_UPDATED: &str = "task:updated";
    pub const TASK_LOG: &str = "task:log";
    pub const TASK_PREVIEW: &str = "task:preview";
    pub const TASK_COMPLETED: &str = "task:completed";
    pub const TASK_FAILED: &str = "task:failed";
    pub const TASK_CANCELLED: &str = "task:cancelled";
    pub const MODEL_STATUS: &str = "model:status";
    pub const PROJECT_CHANGED: &str = "project:changed";
    pub const MEDIA_PROGRESS: &str = "media:progress";
    pub const DIAGNOSTIC_EXPORTED: &str = "diagnostic:exported";
}

use serde::{Deserialize, Serialize};

/// `task:updated` 载荷。
/// `progress` 为 `None` 时不得序列化，前端据此显示“处理中/未知”。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskUpdatedPayload {
    pub task_id: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f32>,
    pub elapsed_ms: u64,
}

/// `engine:status` 载荷
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatusPayload {
    pub engine_id: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// `model:status` 载荷：模型安装任务的真实进度。
///
/// `downloaded_bytes` 只统计已经写入磁盘的字节，`total_bytes` 仅在清单给出
/// 确切体积时才下发；两者都为真时前端才能算出百分比。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelStatusPayload {
    pub job_id: String,
    pub state: String,
    /// 任务展示名（组合名或条目名）
    pub label: String,
    pub files_done: usize,
    pub files_total: usize,
    pub downloaded_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_updated_omits_missing_progress() {
        let payload = TaskUpdatedPayload {
            task_id: "t-1".into(),
            status: "running".into(),
            stage: Some("sampling".into()),
            progress: None,
            elapsed_ms: 18_240,
        };
        let value = serde_json::to_value(&payload).unwrap();
        assert!(value.get("progress").is_none(), "无可靠进度时不得下发估算值");
        assert_eq!(value["stage"], "sampling");
    }

    #[test]
    fn event_names_use_domain_action_form() {
        assert_eq!(names::TASK_UPDATED, "task:updated");
        assert!(names::ENGINE_STATUS.contains(':'));
    }

    #[test]
    fn model_status_omits_unknown_total() {
        let payload = ModelStatusPayload {
            job_id: "j-1".into(),
            state: "running".into(),
            label: "视频生成 · 官方 INT8 全套".into(),
            files_done: 0,
            files_total: 2,
            downloaded_bytes: 1024,
            total_bytes: None,
            current_file: Some("vae/minimax_h3_video_vae_int8_convrot.safetensors".into()),
            message: None,
        };
        let value = serde_json::to_value(&payload).unwrap();
        assert!(value.get("total_bytes").is_none(), "未知体积时不得下发");
        assert_eq!(value["downloaded_bytes"], 1024);
    }
}
