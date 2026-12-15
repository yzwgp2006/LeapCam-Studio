use crate::{
    credentials, join_url, library, normalize_base_url, safe_file_name, DiscoveredDevice,
    ReceiverState, TransferVideo,
};
use futures_util::StreamExt;
use reqwest::{header, Method, StatusCode};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::{fs, io::AsyncWriteExt, sync::Mutex};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendQueue {
    queue_id: String,
    device_id: String,
    receiver_id: String,
    created_at: String,
    state: String,
    attempt_id: Option<String>,
    claim_request_id: Option<String>,
    items: Vec<QueueItem>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QueueItem {
    video: TransferVideo,
    state: String,
    transferred: u64,
    sequence: u64,
    message: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveJob {
    id: String,
    device: DiscoveredDevice,
    collection: library::CollectionReference,
    #[serde(default)]
    folder_rel_path: String,
    queue_id: Option<String>,
    request_id: String,
    attempt_id: Option<String>,
    state: String,
    message: Option<String>,
    items: Vec<ReceiveItem>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReceiveItem {
    video: TransferVideo,
    state: String,
    transferred: u64,
    sequence: u64,
    path: Option<String>,
    #[serde(default)]
    reused: bool,
    message: Option<String>,
}

pub struct ReceiveState {
    path: PathBuf,
    lock: Mutex<()>,
    // 一个接收批次最多两个并发文件；任务归属保存在磁盘，运行标志只表示本进程存活。
    running: Mutex<Option<(String, Arc<AtomicBool>)>>,
}

impl ReceiveState {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
            running: Mutex::new(None),
        }
    }

    pub(crate) async fn is_collection_receiving(&self, collection_id: &str) -> bool {
        let active_id = self.running.lock().await.as_ref().map(|(id, _)| id.clone());
        let Some(active_id) = active_id else {
            return false;
        };
        self.read()
            .ok()
            .and_then(|jobs| jobs.into_iter().find(|j| j.id == active_id))
            .is_some_and(|j| j.collection.id == collection_id)
    }

    fn read(&self) -> Result<Vec<ReceiveJob>, String> {
        match std::fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|error| format!("接收任务记录损坏，原文件已保留：{error}")),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(format!("无法读取接收任务：{error}")),
        }
    }

    async fn save(&self, job: &ReceiveJob) -> Result<(), String> {
        let _guard = self.lock.lock().await;
        let mut jobs = self.read()?;
        if let Some(old) = jobs.iter_mut().find(|old| old.id == job.id) {
            *old = job.clone();
        } else {
            jobs.insert(0, job.clone());
        }
        library::write_json(&self.path, &jobs)
    }

    async fn item(&self, app: &AppHandle, id: &str, item: &ReceiveItem) -> Result<(), String> {
        let _guard = self.lock.lock().await;
        let mut jobs = self.read()?;
        let job = jobs
            .iter_mut()
            .find(|job| job.id == id)
            .ok_or("接收任务不存在")?;
        let old = job
            .items
            .iter_mut()
            .find(|old| old.video.id == item.video.id)
            .ok_or("任务文件不存在")?;
        *old = item.clone();
        library::write_json(&self.path, &jobs)?;
        let _ = app.emit("receive-jobs-changed", id);
        Ok(())
    }
}

/// 所有队列请求沿用后端保存的令牌，并限制请求超时，界面不接触凭据。
async fn queue_request<T: serde::de::DeserializeOwned>(
    receiver: &ReceiverState,
    device: &DiscoveredDevice,
    method: Method,
    path: &str,
    body: Option<serde_json::Value>,
) -> Result<T, String> {
    let (id, token) = credentials(receiver, &device.device_id).await?;
    let mut request = receiver
        .client
        .request(method, join_url(&normalize_base_url(&device.base_url)?, path)?)
        .header("X-SportCamera-Device-ID", id)
        .bearer_auth(token)
        .timeout(Duration::from_secs(8));
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request
        .send()
        .await
        .map_err(|error| format!("手机连接中断：{error}"))?;
    let status = response.status();
    if !status.is_success() {
        let message = response.text().await.unwrap_or_default();
        return Err(format!("手机返回 {status}：{message}"));
    }
    response
        .json()
        .await
        .map_err(|error| format!("手机协议数据无效，请同步升级双端：{error}"))
}

async fn load_send_queue_internal(
    receiver: &ReceiverState,
    device: &DiscoveredDevice,
) -> Result<Option<SendQueue>, String> {
    let queue: Option<SendQueue> =
        queue_request(receiver, device, Method::GET, "/api/v2/queue", None).await?;
    if let Some(queue) = &queue {
        let (id, _) = credentials(receiver, &device.device_id).await?;
        if queue.device_id != device.device_id || queue.receiver_id != id {
            return Err("手机清单身份不一致".into());
        }
    }
    Ok(queue)
}

#[tauri::command]
pub async fn load_send_queue(
    receiver: State<'_, ReceiverState>,
    device: DiscoveredDevice,
) -> Result<Option<SendQueue>, String> {
    load_send_queue_internal(&receiver, &device).await
}

#[tauri::command]
pub async fn list_receive_jobs(state: State<'_, ReceiveState>) -> Result<Vec<ReceiveJob>, String> {
    let active = state.running.lock().await.as_ref().map(|(id, _)| id.clone());
    let _guard = state.lock.lock().await;
    let mut jobs = state.read()?;
    for job in &mut jobs {
        if job.state == "receiving" && active.as_deref() != Some(&job.id) {
            job.state = "interrupted".into();
            job.message = Some("上次接收已中断，重新连接原手机后继续".into());
            for item in &mut job.items {
                if item.state == "downloading" {
                    item.state = "failed".into();
                    item.message = job.message.clone();
                }
            }
        }
    }
    Ok(jobs)
}

/// 内部通用启动入口，供前端命令和扫码握手共同复用。
#[allow(clippy::too_many_arguments)]
pub(crate) async fn start_receive_internal(
    app: AppHandle,
    state: &ReceiveState,
    receiver: &ReceiverState,
    library_state: &library::LibraryState,
    device: DiscoveredDevice,
    collection_id: String,
    folder_rel_path: Option<String>,
    queue_id: Option<String>,
    video_ids: Vec<String>,
    job_id: Option<String>,
) -> Result<ReceiveJob, String> {
    let mut running = state.running.lock().await;
    if running.is_some() {
        return Err("已有接收任务进行中，请先停止或等待完成".into());
    }
    let existing = {
        let _guard = state.lock.lock().await;
        state.read()?.into_iter().find(|job| {
            job_id.as_ref().is_some_and(|id| &job.id == id)
                || (queue_id.is_some()
                    && job.queue_id == queue_id
                    && job.device.device_id == device.device_id)
        })
    };
    if job_id.is_some() && existing.is_none() {
        return Err("需要继续的接收任务不存在".into());
    }
    let mut job = if let Some(mut job) = existing {
        if job.device.device_id != device.device_id {
            return Err("必须连接任务原手机才能继续".into());
        }
        let (target, _, _) = library::receive_target(
            library_state,
            &job.collection.id,
            Some(&job.folder_rel_path),
        )
        .await?;
        if target.path != job.collection.path {
            return Err("原合辑路径已变化".into());
        }
        job.device = device;
        job
    } else {
        let (collection, resolved_rel, _) =
            library::receive_target(library_state, &collection_id, folder_rel_path.as_deref())
                .await?;
        let videos = if let Some(id) = &queue_id {
            let queue = load_send_queue_internal(receiver, &device)
                .await?
                .ok_or("手机尚未创建发送清单")?;
            if &queue.queue_id != id || queue.state == "cancelled" {
                return Err("手机清单已变化或取消，请刷新".into());
            }
            queue
                .items
                .into_iter()
                .map(|item| item.video)
                .collect::<Vec<_>>()
        } else {
            let payload = crate::load_library_internal(receiver, &device).await?;
            let videos: Vec<_> = payload
                .videos
                .into_iter()
                .filter(|video| video_ids.contains(&video.id))
                .collect();
            if videos.len() != video_ids.len() {
                return Err("所选媒体已变化，请刷新手机媒体库".into());
            }
            videos
        };
        if videos.is_empty() {
            return Err("没有需要接收的视频".into());
        }
        let mut names = std::collections::HashSet::new();
        for video in &videos {
            validate_video(video)?;
            if !names.insert(video.file_name.to_lowercase()) {
                return Err("本次包含同名视频，请分别处理命名冲突".into());
            }
        }
        ReceiveJob {
            id: Uuid::new_v4().to_string(),
            device,
            collection,
            folder_rel_path: resolved_rel,
            queue_id,
            request_id: Uuid::new_v4().to_string(),
            attempt_id: None,
            state: "interrupted".into(),
            message: None,
            items: videos
                .into_iter()
                .map(|video| ReceiveItem {
                    video,
                    state: "pending".into(),
                    transferred: 0,
                    sequence: 0,
                    path: None,
                    reused: false,
                    message: None,
                })
                .collect(),
        }
    };

    // 任务在认领前落盘，认领响应丢失时仍能重放相同 requestId。
    state.save(&job).await?;
    if let Some(id) = &job.queue_id {
        let remote = load_send_queue_internal(receiver, &job.device)
            .await?
            .ok_or("手机清单不存在")?;
        if &remote.queue_id != id || remote.state == "cancelled" {
            return Err("原清单已取消或替换，已接收文件保留".into());
        }
        if remote.state == "interrupted" {
            job.request_id = Uuid::new_v4().to_string();
        }
        state.save(&job).await?;
        let claimed: SendQueue = if remote.state == "completed" {
            remote
        } else {
            queue_request(
                receiver,
                &job.device,
                Method::POST,
                &format!("/api/v2/queue/{id}/claim"),
                Some(serde_json::json!({"requestId": job.request_id})),
            )
            .await?
        };
        if claimed.state != "receiving" && claimed.state != "completed" {
            return Err("手机清单已中断，请重新继续".into());
        }
        let same_attempt = job.attempt_id == claimed.attempt_id;
        job.attempt_id = claimed.attempt_id;
        for item in &mut job.items {
            let remote_item = claimed
                .items
                .iter()
                .find(|remote| remote.video.id == item.video.id)
                .ok_or("清单文件身份变化")?;
            if remote_item.video.etag != item.video.etag
                || remote_item.video.file_size != item.video.file_size
            {
                return Err("清单版本已变化".into());
            }
            item.sequence = if same_attempt {
                item.sequence.max(remote_item.sequence)
            } else {
                remote_item.sequence
            };
            if item.state == "saved" && !same_attempt {
                item.sequence += 1;
            }
            if remote_item.state == "completed" {
                item.path = library::received_source(
                    library_state,
                    &job.collection,
                    &job.device.device_id,
                    &item.video,
                )
                .await?;
                if item.path.is_none() {
                    return Err("手机显示完成，但原合辑未找到对应素材，请检查任务记录".into());
                }
                item.state = "completed".into();
                item.transferred = item.video.file_size;
            }
        }
    }
    job.state = "receiving".into();
    job.message = None;
    state.save(&job).await?;
    let cancelled = Arc::new(AtomicBool::new(false));
    *running = Some((job.id.clone(), cancelled.clone()));
    drop(running);
    let started = job.clone();
    let _ = app.emit("receive-jobs-changed", &job.id);
    tauri::async_runtime::spawn(async move {
        let state = app.state::<ReceiveState>();
        let result = run_job(&app, &job, cancelled).await;
        let finish = async {
            let _guard = state.lock.lock().await;
            let mut jobs = state.read()?;
            let current = jobs
                .iter_mut()
                .find(|item| item.id == job.id)
                .ok_or("任务不存在")?;
            current.state = if result.is_ok() {
                "completed"
            } else {
                "interrupted"
            }
            .into();
            current.message = result.err();
            library::write_json(&state.path, &jobs)
        }
        .await;
        *state.running.lock().await = None;
        let _ = app.emit("receive-jobs-changed", &job.id);
        if let Err(message) = finish {
            let _ = app.emit("receive-storage-error", message);
        }
    });
    Ok(started)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_receive(
    app: AppHandle,
    state: State<'_, ReceiveState>,
    receiver: State<'_, ReceiverState>,
    library_state: State<'_, library::LibraryState>,
    device: DiscoveredDevice,
    collection_id: String,
    folder_rel_path: Option<String>,
    queue_id: Option<String>,
    video_ids: Vec<String>,
    job_id: Option<String>,
) -> Result<ReceiveJob, String> {
    start_receive_internal(
        app,
        &state,
        &receiver,
        &library_state,
        device,
        collection_id,
        folder_rel_path,
        queue_id,
        video_ids,
        job_id,
    )
    .await
}

#[tauri::command]
pub async fn stop_receive(state: State<'_, ReceiveState>, job_id: String) -> Result<(), String> {
    let running = state.running.lock().await;
    if let Some((id, flag)) = &*running {
        if id == &job_id {
            flag.store(true, Ordering::Relaxed);
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn clear_completed_receive_jobs(
    app: AppHandle,
    state: State<'_, ReceiveState>,
) -> Result<Vec<ReceiveJob>, String> {
    let _guard = state.lock.lock().await;
    let mut jobs = state.read()?;
    jobs.retain(|j| j.state != "completed");
    library::write_json(&state.path, &jobs)?;
    let _ = app.emit("receive-jobs-changed", "cleared");
    Ok(jobs)
}

async fn run_job(
    app: &AppHandle,
    job: &ReceiveJob,
    cancelled: Arc<AtomicBool>,
) -> Result<(), String> {
    for batch in job.items.chunks(2) {
        let results = futures_util::future::join_all(
            batch
                .iter()
                .map(|item| receive_one(app, job, item.clone(), cancelled.clone())),
        )
        .await;
        for result in results {
            result?;
        }
    }
    Ok(())
}

/// 心跳只回传真实字节数；本地入库成功后先持久化完成结果，再发送完成回执。
async fn receive_one(
    app: &AppHandle,
    job: &ReceiveJob,
    mut item: ReceiveItem,
    cancelled: Arc<AtomicBool>,
) -> Result<(), String> {
    let state = app.state::<ReceiveState>();
    if item.state == "completed" {
        library::received_source(
            &app.state::<library::LibraryState>(),
            &job.collection,
            &job.device.device_id,
            &item.video,
        )
        .await?
        .ok_or("已完成素材记录丢失")?;
        return Ok(());
    }
    if item.state == "saved" {
        library::received_source(
            &app.state::<library::LibraryState>(),
            &job.collection,
            &job.device.device_id,
            &item.video,
        )
        .await?
        .ok_or("待回执文件的素材记录丢失")?;
        state.item(app, &job.id, &item).await?;
        if let Err(error) = report(app, job, &item).await {
            cancelled.store(true, Ordering::Relaxed);
            return Err(error);
        }
        item.state = "completed".into();
        if !item.reused {
            item.message = None;
        }
        return state.item(app, &job.id, &item).await;
    }
    let transferred = Arc::new(AtomicU64::new(item.transferred));
    let operation = receive_file(app, job, &item.video, transferred.clone());
    tokio::pin!(operation);
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    let result = loop {
        tokio::select! {
            result = &mut operation => break result,
            _ = tick.tick() => {
                if cancelled.load(Ordering::Relaxed) { break Err("接收已停止，已完成文件和续传文件保留".into()); }
                item.transferred = transferred.load(Ordering::Relaxed);
                item.state = "downloading".into();
                item.message = None;
                item.sequence += 1;
                if let Err(error) = state.item(app, &job.id, &item).await { break Err(error); }
                if let Err(error) = report(app, job, &item).await { break Err(error); }
            }
        }
    };
    match result {
        Ok((path, reused)) => {
            item.path = Some(path);
            item.reused = reused;
            item.transferred = item.video.file_size;
            item.sequence += 1;
            item.state = "saved".into();
            item.message = if reused {
                Some("电脑已有 · 已复用".into())
            } else {
                None
            };
            state.item(app, &job.id, &item).await?;
            if let Err(error) = report(app, job, &item).await {
                cancelled.store(true, Ordering::Relaxed);
                item.message = Some(format!("文件已入库，手机回执待重发：{error}"));
                state.item(app, &job.id, &item).await?;
                return Err(item.message.unwrap());
            }
            item.state = "completed".into();
            state.item(app, &job.id, &item).await
        }
        Err(error) => {
            cancelled.store(true, Ordering::Relaxed);
            item.state = "failed".into();
            item.transferred = transferred.load(Ordering::Relaxed);
            item.sequence += 1;
            item.message = Some(error.clone());
            state.item(app, &job.id, &item).await?;
            let _ = report(app, job, &item).await;
            Err(error)
        }
    }
}

async fn report(app: &AppHandle, job: &ReceiveJob, item: &ReceiveItem) -> Result<(), String> {
    if let Some(queue_id) = &job.queue_id {
        let attempt = job.attempt_id.as_ref().ok_or("缺少接收轮次")?;
        let queue: SendQueue = queue_request(
            &app.state::<ReceiverState>(),
            &job.device,
            Method::POST,
            &format!("/api/v2/queue/{queue_id}/items/{}/progress", item.video.id),
            Some(serde_json::json!({
                "attemptId": attempt,
                "sequence": item.sequence,
                "state": if item.state == "saved" { "completed" } else { &item.state },
                "transferred": item.transferred,
                "message": item.message,
            })),
        )
        .await?;
        if queue.state == "cancelled" || (queue.state == "interrupted" && item.state != "failed") {
            return Err("手机清单已取消或中断".into());
        }
        return Ok(());
    }
    // 电脑主动拉片完成时，异步回传已收通知给手机，使手机媒体库同步显示「✓ 已传」。
    if item.state == "saved" || item.state == "completed" {
        let _: Result<serde_json::Value, String> = queue_request(
            &app.state::<ReceiverState>(),
            &job.device,
            Method::POST,
            &format!("/api/v2/videos/{}/received", item.video.id),
            Some(serde_json::json!({
                "etag": item.video.etag,
                "reused": item.reused,
            })),
        )
        .await;
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct PartialIdentity {
    device_id: String,
    video_id: String,
    etag: String,
    total: u64,
    collection_id: String,
    collection_path: String,
    #[serde(default)]
    folder_rel_path: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PartialReceipt {
    identity: PartialIdentity,
    ready_modified_at: Option<u64>,
}

fn validate_video(video: &TransferVideo) -> Result<(), String> {
    safe_file_name(&video.file_name)?;
    if Uuid::parse_str(&video.id).is_err()
        || video.etag.is_empty()
        || video.file_size == 0
        || !video.duration.is_finite()
        || video.duration <= 0.0
        || video.download_path != format!("/api/v2/videos/{}/file", video.id)
        || video
            .markers
            .iter()
            .any(|marker| !marker.offset.is_finite() || marker.offset < 0.0 || marker.offset > video.duration)
    {
        return Err("手机媒体身份、标记或下载路径无效".into());
    }
    Ok(())
}

fn check_range(value: Option<&str>, offset: u64, total: u64) -> bool {
    value == Some(format!("bytes {offset}-{}/{total}", total - 1).as_str())
}

/// 读取续传凭据时不接管其他来源留下的同名文件。
fn prepare_receipt(
    receipt_path: &Path,
    partial_path: &Path,
    final_path: &Path,
    identity: PartialIdentity,
) -> Result<PartialReceipt, String> {
    match std::fs::read(receipt_path) {
        Ok(data) => {
            let receipt: PartialReceipt = serde_json::from_slice(&data)
                .map_err(|_| "续传记录损坏，文件已保留，请检查冲突")?;
            if receipt.identity != identity {
                return Err("同名续传文件属于其他来源或版本，已保留，请处理冲突".into());
            }
            Ok(receipt)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if partial_path.exists() || final_path.exists() {
                return Err("目标目录已存在未登记的同名文件，停止接收，不会覆盖".into());
            }
            let receipt = PartialReceipt {
                identity,
                ready_modified_at: None,
            };
            library::write_json(receipt_path, &receipt)?;
            Ok(receipt)
        }
        Err(error) => Err(error.to_string()),
    }
}

async fn receive_file(
    app: &AppHandle,
    job: &ReceiveJob,
    video: &TransferVideo,
    transferred: Arc<AtomicU64>,
) -> Result<(String, bool), String> {
    let library_state = app.state::<library::LibraryState>();
    let receiver = app.state::<ReceiverState>();
    receive_file_with_states(&library_state, &receiver, job, video, transferred).await
}

async fn receive_file_with_states(
    library_state: &library::LibraryState,
    receiver: &ReceiverState,
    job: &ReceiveJob,
    video: &TransferVideo,
    transferred: Arc<AtomicU64>,
) -> Result<(String, bool), String> {
    validate_video(video)?;
    if let Some(path) =
        library::received_source(library_state, &job.collection, &job.device.device_id, video)
            .await?
    {
        transferred.store(video.file_size, Ordering::Relaxed);
        return Ok((path, true));
    }
    let (receiver_id, token) = credentials(receiver, &job.device.device_id).await?;
    let directory = library::resolve_safe_subdir(Path::new(&job.collection.path), &job.folder_rel_path)?;
    if !directory.is_dir() {
        return Err("原合辑目标接收目录不可用".into());
    }
    let final_path = directory.join(&video.file_name);
    let partial_path = directory.join(format!("{}.part", video.file_name));
    let receipt_path = directory.join(format!("{}.part.json", video.file_name));
    let identity = PartialIdentity {
        device_id: job.device.device_id.clone(),
        video_id: video.id.clone(),
        etag: video.etag.clone(),
        total: video.file_size,
        collection_id: job.collection.id.clone(),
        collection_path: job.collection.path.clone(),
        folder_rel_path: job.folder_rel_path.clone(),
    };
    let mut receipt = prepare_receipt(&receipt_path, &partial_path, &final_path, identity)?;
    for path in [&partial_path, &final_path] {
        if std::fs::symlink_metadata(path).is_ok_and(|meta| !meta.is_file()) {
            return Err("目标路径不是普通文件，不能接管".into());
        }
    }
    if final_path.exists() {
        let actual = library::file_identity(&final_path)?;
        if actual.0 != video.file_size || Some(actual.1) != receipt.ready_modified_at {
            return Err("最终文件存在但身份无法确认，停止接收，不会覆盖".into());
        }
    } else {
        let url = join_url(&normalize_base_url(&job.device.base_url)?, &video.download_path)?;
        let head = receiver
            .client
            .head(url.clone())
            .header("X-SportCamera-Device-ID", &receiver_id)
            .bearer_auth(&token)
            .header(header::IF_MATCH, &video.etag)
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|error| error.to_string())?
            .error_for_status()
            .map_err(|error| error.to_string())?;
        let length = head
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        let etag = head.headers().get(header::ETAG).and_then(|v| v.to_str().ok());
        if length != Some(video.file_size) || etag != Some(video.etag.as_str()) {
            return Err("手机文件版本或长度已变化，请重新选择".into());
        }
        let mut offset = match fs::metadata(&partial_path).await {
            Ok(meta) => meta.len(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
            Err(error) => return Err(error.to_string()),
        };
        if offset > video.file_size {
            return Err("续传文件超过原片长度，已保留，请检查".into());
        }
        transferred.store(offset, Ordering::Relaxed);
        if offset < video.file_size {
            let mut request = receiver
                .client
                .get(url)
                .header("X-SportCamera-Device-ID", &receiver_id)
                .bearer_auth(&token)
                .header(header::IF_MATCH, &video.etag);
            if offset > 0 {
                request = request.header(
                    header::RANGE,
                    format!("bytes={offset}-{}", video.file_size - 1),
                );
            }
            let response = request
                .send()
                .await
                .map_err(|error| error.to_string())?
                .error_for_status()
                .map_err(|error| error.to_string())?;
            if response
                .headers()
                .get(header::ETAG)
                .and_then(|v| v.to_str().ok())
                != Some(video.etag.as_str())
            {
                return Err("下载响应文件版本变化".into());
            }
            if offset > 0
                && (response.status() != StatusCode::PARTIAL_CONTENT
                    || !check_range(
                        response
                            .headers()
                            .get(header::CONTENT_RANGE)
                            .and_then(|v| v.to_str().ok()),
                        offset,
                        video.file_size,
                    ))
            {
                return Err("手机未返回匹配的续传范围，临时文件已保留".into());
            }
            if offset == 0 && response.status() != StatusCode::OK {
                return Err("完整下载响应状态无效".into());
            }
            let mut options = fs::OpenOptions::new();
            options.write(true).append(true);
            if !partial_path.exists() {
                options.create_new(true);
            }
            let mut output = options
                .open(&partial_path)
                .await
                .map_err(|error| error.to_string())?;
            let mut stream = response.bytes_stream();
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|error| error.to_string())?;
                if offset + chunk.len() as u64 > video.file_size {
                    return Err("下载超过约定长度，停止写入".into());
                }
                output
                    .write_all(&chunk)
                    .await
                    .map_err(|error| error.to_string())?;
                offset += chunk.len() as u64;
                transferred.store(offset, Ordering::Relaxed);
            }
            output.flush().await.map_err(|error| error.to_string())?;
            output.sync_all().await.map_err(|error| error.to_string())?;
        }
        fs::OpenOptions::new()
            .write(true)
            .open(&partial_path)
            .await
            .map_err(|error| error.to_string())?
            .sync_all()
            .await
            .map_err(|error| error.to_string())?;
        let actual = library::file_identity(&partial_path)?;
        if actual.0 != video.file_size {
            return Err(format!("文件不完整：{}/{}", actual.0, video.file_size));
        }
        receipt.ready_modified_at = Some(actual.1);
        library::write_json(&receipt_path, &receipt)?;
        fs::hard_link(&partial_path, &final_path)
            .await
            .map_err(|error| format!("无法独占保存最终文件（原文件保留）：{error}"))?;
    }
    let preview = if let Some(path) = &video.thumbnail_path {
        if path != &format!("/api/v2/videos/{}/thumbnail", video.id) {
            return Err("手机预览路径无效".into());
        }
        let response = receiver
            .client
            .get(join_url(&normalize_base_url(&job.device.base_url)?, path)?)
            .header("X-SportCamera-Device-ID", receiver_id)
            .bearer_auth(token)
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|error| error.to_string())?
            .error_for_status()
            .map_err(|error| error.to_string())?;
        Some(
            response
                .bytes()
                .await
                .map_err(|error| error.to_string())?
                .to_vec(),
        )
    } else {
        None
    };
    library::register_received(
        library_state,
        &job.collection,
        &job.device.device_id,
        &job.device.service_name,
        video,
        &final_path,
        preview,
    )
    .await?;
    let _ = fs::remove_file(&partial_path).await;
    let _ = fs::remove_file(&receipt_path).await;
    Ok((final_path.to_string_lossy().into_owned(), false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p3_partial_identity_binds_phone_video_version_and_folder() {
        let original = PartialIdentity {
            device_id: "phone".into(),
            video_id: "video".into(),
            etag: "etag".into(),
            total: 3,
            collection_id: "collection".into(),
            collection_path: "/a".into(),
            folder_rel_path: "素材/机位1".into(),
        };
        let mut diff_folder = original.clone();
        diff_folder.folder_rel_path = "素材/机位2".into();
        assert_ne!(original, diff_folder);
    }

    #[test]
    fn p3_range_requires_exact_start_end_and_total() {
        assert!(check_range(Some("bytes 10-99/100"), 10, 100));
        for invalid in [
            None,
            Some("bytes 0-99/100"),
            Some("bytes 10-98/100"),
            Some("bytes 10-99/101"),
        ] {
            assert!(!check_range(invalid, 10, 100));
        }
    }

    #[test]
    fn p3_conflicts_preserve_final_and_partial_bytes() {
        let root = std::env::temp_dir()
            .join("leapcam-receiving-tests")
            .join(Uuid::new_v4().to_string());
        std::fs::create_dir_all(&root).unwrap();
        let final_path = root.join("same.mp4");
        let partial_path = root.join("same.mp4.part");
        let receipt_path = root.join("same.mp4.part.json");
        let identity = PartialIdentity {
            device_id: "phone".into(),
            video_id: "video".into(),
            etag: "etag".into(),
            total: 3,
            collection_id: "collection".into(),
            collection_path: root.to_string_lossy().into_owned(),
            folder_rel_path: "素材".into(),
        };
        std::fs::write(&final_path, b"original").unwrap();
        assert!(prepare_receipt(&receipt_path, &partial_path, &final_path, identity.clone()).is_err());
        assert_eq!(std::fs::read(&final_path).unwrap(), b"original");
        assert!(!receipt_path.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn e2e_http_download_reuse_resume_and_direct_pull_receipt() {
        use axum::{
            body::Body,
            extract::{Path as AxumPath, State as AxumState},
            http::{HeaderMap, Response, StatusCode},
            routing::{get, post},
            Json, Router,
        };
        use std::collections::HashMap;
        use std::sync::atomic::AtomicUsize;

        #[derive(Clone)]
        struct MockPhone {
            token: String,
            receiver_id: String,
            videos: HashMap<String, (Vec<u8>, String, Vec<u8>)>,
            get_hits: Arc<AtomicUsize>,
            range_hits: Arc<AtomicUsize>,
            received_receipts: Arc<tokio::sync::Mutex<Vec<(String, String, bool)>>>,
        }

        let vid_full = Uuid::new_v4().to_string();
        let vid_resume = Uuid::new_v4().to_string();
        let data_full: Vec<u8> = (0..12_288u32).map(|i| (i % 251) as u8).collect();
        let data_resume: Vec<u8> = (0..16_384u32).map(|i| ((i * 7) % 251) as u8).collect();
        let etag_full = "\"etag-full-v1\"".to_string();
        let etag_resume = "\"etag-resume-v1\"".to_string();
        let thumb_bytes = b"fake-jpeg-thumb".to_vec();

        let mut videos = HashMap::new();
        videos.insert(vid_full.clone(), (data_full.clone(), etag_full.clone(), thumb_bytes.clone()));
        videos.insert(vid_resume.clone(), (data_resume.clone(), etag_resume.clone(), thumb_bytes.clone()));

        let mock = MockPhone {
            token: "test-secret-token-1234567890".into(),
            receiver_id: "mac-test-1".into(),
            videos,
            get_hits: Arc::new(AtomicUsize::new(0)),
            range_hits: Arc::new(AtomicUsize::new(0)),
            received_receipts: Arc::new(tokio::sync::Mutex::new(Vec::new())),
        };

        let check_auth = |headers: &HeaderMap, s: &MockPhone| -> bool {
            let id_ok = headers
                .get("X-SportCamera-Device-ID")
                .and_then(|v| v.to_str().ok())
                == Some(s.receiver_id.as_str());
            let tok_ok = headers
                .get(header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                == Some(format!("Bearer {}", s.token).as_str());
            id_ok && tok_ok
        };

        let router = Router::new()
            .route(
                "/api/v2/videos/{id}/file",
                get(move |AxumState(s): AxumState<MockPhone>, AxumPath(id): AxumPath<String>, headers: HeaderMap| async move {
                    if !check_auth(&headers, &s) {
                        return Response::builder().status(StatusCode::UNAUTHORIZED).body(Body::empty()).unwrap();
                    }
                    let Some((bytes, etag, _)) = s.videos.get(&id) else {
                        return Response::builder().status(StatusCode::NOT_FOUND).body(Body::empty()).unwrap();
                    };
                    if let Some(range) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
                        s.range_hits.fetch_add(1, Ordering::Relaxed);
                        let trimmed = range.trim_start_matches("bytes=");
                        let mut parts = trimmed.split('-');
                        let start: usize = parts.next().unwrap().parse().unwrap();
                        let end: usize = parts.next().unwrap().parse().unwrap();
                        let slice = bytes[start..=end].to_vec();
                        return Response::builder()
                            .status(StatusCode::PARTIAL_CONTENT)
                            .header(header::ETAG, etag.as_str())
                            .header(header::CONTENT_LENGTH, slice.len())
                            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{}", bytes.len()))
                            .body(Body::from(slice))
                            .unwrap();
                    }
                    s.get_hits.fetch_add(1, Ordering::Relaxed);
                    Response::builder()
                        .status(StatusCode::OK)
                        .header(header::ETAG, etag.as_str())
                        .header(header::CONTENT_LENGTH, bytes.len())
                        .body(Body::from(bytes.clone()))
                        .unwrap()
                })
                .head(move |AxumState(s): AxumState<MockPhone>, AxumPath(id): AxumPath<String>, headers: HeaderMap| async move {
                    if !check_auth(&headers, &s) {
                        return Response::builder().status(StatusCode::UNAUTHORIZED).body(Body::empty()).unwrap();
                    }
                    let Some((bytes, etag, _)) = s.videos.get(&id) else {
                        return Response::builder().status(StatusCode::NOT_FOUND).body(Body::empty()).unwrap();
                    };
                    Response::builder()
                        .status(StatusCode::OK)
                        .header(header::ETAG, etag.as_str())
                        .header(header::CONTENT_LENGTH, bytes.len())
                        .body(Body::empty())
                        .unwrap()
                }),
            )
            .route(
                "/api/v2/videos/{id}/thumbnail",
                get(move |AxumState(s): AxumState<MockPhone>, AxumPath(id): AxumPath<String>, headers: HeaderMap| async move {
                    if !check_auth(&headers, &s) {
                        return Response::builder().status(StatusCode::UNAUTHORIZED).body(Body::empty()).unwrap();
                    }
                    let Some((_, _, thumb)) = s.videos.get(&id) else {
                        return Response::builder().status(StatusCode::NOT_FOUND).body(Body::empty()).unwrap();
                    };
                    Response::builder()
                        .status(StatusCode::OK)
                        .body(Body::from(thumb.clone()))
                        .unwrap()
                }),
            )
            .route(
                "/api/v2/videos/{id}/received",
                post(move |AxumState(s): AxumState<MockPhone>, AxumPath(id): AxumPath<String>, headers: HeaderMap, Json(body): Json<serde_json::Value>| async move {
                    if !check_auth(&headers, &s) {
                        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({"ok": false})));
                    }
                    let etag = body["etag"].as_str().unwrap_or_default().to_string();
                    let reused = body["reused"].as_bool().unwrap_or(false);
                    s.received_receipts.lock().await.push((id, etag, reused));
                    (StatusCode::OK, Json(serde_json::json!({"ok": true})))
                }),
            )
            .with_state(mock.clone());

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        let root = std::env::temp_dir()
            .join("leapcam-e2e-transfer-tests")
            .join(Uuid::new_v4().to_string());
        let col_dir = root.join("合辑测试");
        let sub_dir = col_dir.join("素材").join("机位1");
        std::fs::create_dir_all(&sub_dir).unwrap();

        let library_state = library::LibraryState::new(root.join("studio-library.json"));
        let mut tokens = HashMap::new();
        tokens.insert("phone-1".into(), mock.token.clone());
        let receiver_state = ReceiverState {
            client: reqwest::Client::new(),
            config_path: root.join("receiver.json"),
            config: Mutex::new(crate::ReceiverConfig {
                receiver_id: mock.receiver_id.clone(),
                tokens,
            }),
        };

        let col_ref = library::CollectionReference {
            id: "col-1".into(),
            name: "合辑测试".into(),
            path: col_dir.to_string_lossy().into_owned(),
            receive_folder_rel_path: "素材/机位1".into(),
        };
        library::write_json(
            &root.join("studio-library.json"),
            &serde_json::json!({
                "schemaVersion": 1,
                "workspacePath": root.to_string_lossy(),
                "activeCollectionId": "col-1",
                "collections": [&col_ref],
            }),
        )
        .unwrap();
        let device = DiscoveredDevice {
            service_name: "Crimey".into(),
            device_id: "phone-1".into(),
            platform: "ios".into(),
            base_url: format!("http://127.0.0.1:{}", addr.port()),
        };
        let make_video = |id: &str, name: &str, size: u64, etag: &str| TransferVideo {
            id: id.into(),
            file_name: name.into(),
            created_at: "2026-12-15T10:00:00Z".into(),
            duration: 30.0,
            file_size: size,
            resolution: "1080p".into(),
            fps: 60,
            pre_record_duration: 15.0,
            markers: vec![crate::TransferMarker {
                id: Uuid::new_v4().to_string(),
                offset: 12.5,
                created_at: "2026-12-15T10:00:12Z".into(),
            }],
            etag: etag.into(),
            thumbnail_path: Some(format!("/api/v2/videos/{id}/thumbnail")),
            download_path: format!("/api/v2/videos/{id}/file"),
        };

        let v_full = make_video(&vid_full, "clip_full.mov", data_full.len() as u64, &etag_full);
        let v_resume = make_video(&vid_resume, "clip_resume.mov", data_resume.len() as u64, &etag_resume);
        let job = ReceiveJob {
            id: "job-1".into(),
            device: device.clone(),
            collection: col_ref.clone(),
            folder_rel_path: "素材/机位1".into(),
            queue_id: None,
            request_id: Uuid::new_v4().to_string(),
            attempt_id: None,
            state: "receiving".into(),
            message: None,
            items: Vec::new(),
        };

        // 1. 首次完整流式下载落盘到子目录 + 保留精彩标记与缩略图
        let transferred_1 = Arc::new(AtomicU64::new(0));
        let (saved_path, reused_1) = receive_file_with_states(
            &library_state,
            &receiver_state,
            &job,
            &v_full,
            transferred_1.clone(),
        )
        .await
        .unwrap();
        assert!(!reused_1);
        assert_eq!(transferred_1.load(Ordering::Relaxed), data_full.len() as u64);
        assert_eq!(std::fs::read(&saved_path).unwrap(), data_full);
        assert!(!sub_dir.join("clip_full.mov.part").exists());
        assert_eq!(mock.get_hits.load(Ordering::Relaxed), 1);

        // 2. 再次接收同一视频 -> 触发同版本 ETag 复用（0 次新增 GET，秒完成）
        let transferred_2 = Arc::new(AtomicU64::new(0));
        let (reused_path, reused_2) = receive_file_with_states(
            &library_state,
            &receiver_state,
            &job,
            &v_full,
            transferred_2.clone(),
        )
        .await
        .unwrap();
        assert!(reused_2);
        assert_eq!(reused_path, saved_path);
        assert_eq!(mock.get_hits.load(Ordering::Relaxed), 1);

        // 3. 断点续传：预先写入前 40% 字节 .part 与合法凭据 -> 验证走 HTTP 206 Range 拼接完整
        let partial_len = 6_000usize;
        let partial_path = sub_dir.join("clip_resume.mov.part");
        let receipt_path = sub_dir.join("clip_resume.mov.part.json");
        std::fs::write(&partial_path, &data_resume[..partial_len]).unwrap();
        library::write_json(
            &receipt_path,
            &PartialReceipt {
                identity: PartialIdentity {
                    device_id: device.device_id.clone(),
                    video_id: v_resume.id.clone(),
                    etag: v_resume.etag.clone(),
                    total: v_resume.file_size,
                    collection_id: col_ref.id.clone(),
                    collection_path: col_ref.path.clone(),
                    folder_rel_path: "素材/机位1".into(),
                },
                ready_modified_at: None,
            },
        )
        .unwrap();

        let transferred_3 = Arc::new(AtomicU64::new(0));
        let (resumed_path, reused_3) = receive_file_with_states(
            &library_state,
            &receiver_state,
            &job,
            &v_resume,
            transferred_3.clone(),
        )
        .await
        .unwrap();
        assert!(!reused_3);
        assert_eq!(mock.range_hits.load(Ordering::Relaxed), 1);
        assert_eq!(std::fs::read(&resumed_path).unwrap(), data_resume);
        assert!(!partial_path.exists());

        // 4. 电脑直接拉片完成后向手机发送 /api/v2/videos/{id}/received 回执
        let ack: serde_json::Value = queue_request(
            &receiver_state,
            &device,
            Method::POST,
            &format!("/api/v2/videos/{}/received", v_full.id),
            Some(serde_json::json!({ "etag": v_full.etag, "reused": false })),
        )
        .await
        .unwrap();
        assert_eq!(ack["ok"], true);
        let receipts = mock.received_receipts.lock().await;
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0], (v_full.id.clone(), v_full.etag.clone(), false));

        server_handle.abort();
        let _ = std::fs::remove_dir_all(&root);
    }
}
