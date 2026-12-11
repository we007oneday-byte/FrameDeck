//! 模型安装任务：按清单把官方权重下载到 `TELA_MODELS` 目录结构。
//!
//! 只做清单驱动下载，不接受任意 URL：
//! - 目标路径来自 `catalog` 里已校验的相对路径；
//! - 下载用系统 `curl.exe`（本机 cargo 无法出网，且 curl 自带重定向与 TLS）；
//! - 先写 `.part`，完成后按清单体积校验再改名，避免半截文件被当成可用模型；
//! - 进度取自 `.part` 的真实字节数，每 250ms 上报一次，不做插值。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{SecondsFormat, Utc};
use tauri::{AppHandle, Emitter};

use crate::domain::model::{DownloadState, ModelDownloadJob};
use crate::errors::{AppError, ErrorCode};
use crate::events::{self, ModelStatusPayload};

use super::catalog::PlannedFile;
use super::hf;
use super::http::CurlClient;

pub struct InstallRequest {
    pub item_ids: Vec<String>,
    pub label: String,
    pub files: Vec<PlannedFile>,
    pub root: PathBuf,
    pub hf_endpoint: String,
    pub token: Option<String>,
}

struct Slot {
    cancel: AtomicBool,
    job: Mutex<ModelDownloadJob>,
}

/// 进程内安装任务表。已结束的任务保留快照，界面可显示历史。
pub struct DownloadManager {
    slots: Mutex<HashMap<String, Arc<Slot>>>,
}

impl Default for DownloadManager {
    fn default() -> Self {
        Self::new()
    }
}

impl DownloadManager {
    pub fn new() -> Self {
        Self {
            slots: Mutex::new(HashMap::new()),
        }
    }

    pub fn start(
        &self,
        app: AppHandle,
        curl: CurlClient,
        request: InstallRequest,
    ) -> Result<ModelDownloadJob, AppError> {
        if request.files.is_empty() {
            return Err(AppError::new(
                ErrorCode::AppInvalidArgument,
                "没有需要下载的文件。",
            ));
        }

        std::fs::create_dir_all(&request.root).map_err(|error| {
            AppError::new(
                ErrorCode::StorageDiskFull,
                format!(
                    "无法创建模型目录：{}。请检查磁盘空间与写入权限。",
                    request.root.display()
                ),
            )
            .with_detail(error.to_string())
        })?;

        let total_bytes = {
            let sizes: Vec<Option<u64>> = request.files.iter().map(|f| f.size_bytes).collect();
            if sizes.iter().all(Option::is_some) {
                Some(sizes.into_iter().flatten().sum())
            } else {
                None
            }
        };

        let job = ModelDownloadJob {
            job_id: uuid::Uuid::new_v4().to_string(),
            label: request.label.clone(),
            item_ids: request.item_ids.clone(),
            state: DownloadState::Queued,
            files_total: request.files.len(),
            files_done: 0,
            downloaded_bytes: 0,
            total_bytes,
            current_file: request.files.first().map(|f| f.remote.clone()),
            target_dir: request.root.display().to_string(),
            started_at: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
            finished_at: None,
            error_message: None,
        };

        let slot = Arc::new(Slot {
            cancel: AtomicBool::new(false),
            job: Mutex::new(job.clone()),
        });

        {
            let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
            slots.insert(job.job_id.clone(), Arc::clone(&slot));
            prune(&mut slots);
        }

        let worker = Arc::clone(&slot);
        tauri::async_runtime::spawn_blocking(move || {
            run(&app, &worker, &curl, &request);
        });

        Ok(job)
    }

    pub fn cancel(&self, job_id: &str) -> bool {
        let slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        match slots.get(job_id) {
            Some(slot) => {
                slot.cancel.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    pub fn snapshots(&self) -> Vec<ModelDownloadJob> {
        let slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let mut jobs: Vec<ModelDownloadJob> = slots
            .values()
            .filter_map(|slot| slot.job.lock().ok().map(|job| job.clone()))
            .collect();
        jobs.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        jobs
    }
}

fn prune(slots: &mut HashMap<String, Arc<Slot>>) {
    if slots.len() <= 50 {
        return;
    }
    let mut finished: Vec<(String, String)> = slots
        .iter()
        .filter_map(|(id, slot)| {
            let job = slot.job.lock().ok()?;
            job.state
                .is_finished()
                .then(|| (id.clone(), job.started_at.clone()))
        })
        .collect();
    finished.sort_by(|a, b| a.1.cmp(&b.1));
    for (id, _) in finished.into_iter().take(slots.len().saturating_sub(50)) {
        slots.remove(&id);
    }
}

fn run(app: &AppHandle, slot: &Arc<Slot>, curl: &CurlClient, request: &InstallRequest) {
    set_state(app, slot, DownloadState::Running, None);

    for file in &request.files {
        if slot.cancel.load(Ordering::Relaxed) {
            cancelled(app, slot);
            return;
        }

        {
            let mut job = lock_job(slot);
            job.current_file = Some(file.remote.clone());
        }
        emit(app, slot);

        if let Err(error) = download_one(app, slot, curl, request, file) {
            if slot.cancel.load(Ordering::Relaxed) {
                cancelled(app, slot);
                return;
            }
            fail(app, slot, &error);
            return;
        }

        {
            let mut job = lock_job(slot);
            job.files_done += 1;
        }
        emit(app, slot);
    }

    let mut job = lock_job(slot);
    job.state = DownloadState::Succeeded;
    job.current_file = None;
    job.finished_at = Some(Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true));
    drop(job);
    emit(app, slot);
}

fn download_one(
    app: &AppHandle,
    slot: &Arc<Slot>,
    curl: &CurlClient,
    request: &InstallRequest,
    file: &PlannedFile,
) -> Result<(), AppError> {
    let url = hf::resolve_url(&request.hf_endpoint, &file.repo, &file.remote);
    let target = request.root.join(&file.target);

    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            AppError::new(
                ErrorCode::StorageDiskFull,
                format!("无法创建目录 {}：{error}", parent.display()),
            )
        })?;
    }

    let part = with_part_suffix(&target);
    let _ = std::fs::remove_file(&part);

    let mut child = curl.spawn_download(&url, request.token.as_deref(), &part, "下载模型文件")?;

    let mut last_emit = Instant::now();
    let mut last_size = 0_u64;

    loop {
        if slot.cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&part);
            return Ok(());
        }

        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    let mut stderr = String::new();
                    if let Some(mut pipe) = child.stderr.take() {
                        use std::io::Read;
                        let _ = pipe.read_to_string(&mut stderr);
                    }
                    let _ = std::fs::remove_file(&part);
                    return Err(crate::services::models::http::network(
                        "下载模型文件",
                        status.code(),
                        &stderr,
                    ));
                }
                break;
            }
            Ok(None) => {
                if last_emit.elapsed() >= Duration::from_millis(250) {
                    if let Ok(meta) = std::fs::symlink_metadata(&part) {
                        let size = meta.len();
                        let mut job = lock_job(slot);
                        job.downloaded_bytes = job
                            .downloaded_bytes
                            .saturating_sub(last_size)
                            .saturating_add(size);
                        drop(job);
                        last_size = size;
                        emit(app, slot);
                    }
                    last_emit = Instant::now();
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = std::fs::remove_file(&part);
                return Err(AppError::internal(format!("等待下载进程失败：{error}")));
            }
        }
    }

    // 体积校验：清单里有确切体积时，长度不一致视为损坏，不进入可用状态
    let actual = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if let Some(expected) = file.size_bytes {
        if actual != expected {
            let _ = std::fs::remove_file(&part);
            return Err(AppError::new(
                ErrorCode::ModelCorrupt,
                format!(
                    "{} 下载体积不符（期望 {expected} 字节，实际 {actual} 字节），已丢弃。",
                    file.remote
                ),
            ));
        }
    }

    {
        let mut job = lock_job(slot);
        job.downloaded_bytes = job
            .downloaded_bytes
            .saturating_sub(last_size)
            .saturating_add(actual);
    }

    std::fs::rename(&part, &target).map_err(|error| {
        AppError::internal(format!("重命名下载文件失败：{error}"))
    })?;

    tracing::info!(
        target = %target.display(),
        bytes = actual,
        "模型文件安装完成"
    );
    Ok(())
}

fn with_part_suffix(target: &Path) -> PathBuf {
    let mut text = target.as_os_str().to_os_string();
    text.push(".part");
    PathBuf::from(text)
}

fn lock_job(slot: &Arc<Slot>) -> std::sync::MutexGuard<'_, ModelDownloadJob> {
    slot.job.lock().unwrap_or_else(|e| e.into_inner())
}

fn set_state(app: &AppHandle, slot: &Arc<Slot>, state: DownloadState, message: Option<String>) {
    {
        let mut job = lock_job(slot);
        job.state = state;
        if let Some(message) = message {
            job.error_message = Some(message);
        }
    }
    emit(app, slot);
}

fn fail(app: &AppHandle, slot: &Arc<Slot>, error: &AppError) {
    tracing::warn!(code = %error.code, message = %error.message, "模型安装失败");
    let mut job = lock_job(slot);
    job.state = DownloadState::Failed;
    job.error_message = Some(match &error.detail {
        Some(detail) => format!("{}（{}）", error.message, detail),
        None => error.message.clone(),
    });
    job.finished_at = Some(Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true));
    drop(job);
    emit(app, slot);
}

fn cancelled(app: &AppHandle, slot: &Arc<Slot>) {
    let mut job = lock_job(slot);
    job.state = DownloadState::Cancelled;
    job.current_file = None;
    job.finished_at = Some(Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true));
    drop(job);
    emit(app, slot);
}

fn emit(app: &AppHandle, slot: &Arc<Slot>) {
    let job = lock_job(slot);
    let payload = ModelStatusPayload {
        job_id: job.job_id.clone(),
        state: job.state.as_str().to_string(),
        label: job.label.clone(),
        files_done: job.files_done,
        files_total: job.files_total,
        downloaded_bytes: job.downloaded_bytes,
        total_bytes: job.total_bytes,
        current_file: job.current_file.clone(),
        message: job.error_message.clone(),
    };
    drop(job);

    if let Err(error) = app.emit(events::names::MODEL_STATUS, payload) {
        tracing::debug!(error = %error, "模型安装进度事件发送失败");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manager_starts_empty_and_cancel_unknown_is_false() {
        let manager = DownloadManager::new();
        assert!(manager.snapshots().is_empty());
        assert!(!manager.cancel("nope"));
    }

    #[test]
    fn part_suffix_is_appended() {
        let path = with_part_suffix(Path::new("D:/models/a.bin"));
        assert!(path.ends_with("a.bin.part"));
    }
}
