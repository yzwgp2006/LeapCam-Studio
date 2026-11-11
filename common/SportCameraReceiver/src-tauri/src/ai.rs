use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, State as AxumState},
    http::{header::CONTENT_TYPE, Response, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use keyring::{Entry, Error as KeyringError};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tauri::{AppHandle, Manager, State as TauriState};
use tokio::{
    fs,
    net::TcpListener,
    process::{Child, Command},
    sync::{oneshot, Mutex, RwLock},
    time::sleep,
};
use url::Url;
use uuid::Uuid;

const KEYCHAIN_SERVICE: &str = "com.example.sportcamera.receiver.ai";
const KEYCHAIN_ACCOUNT: &str = "upstream-api-key";
const PROVIDER_ID: &str = "sportcamera";
const OPENCODE_USERNAME: &str = "sportcamera";
const MAX_PROXY_BODY: usize = 64 * 1024 * 1024;
const MAX_FRAMES: usize = 8;

/// 保存 AI 子系统运行状态，敏感密钥不进入该结构和前端状态。
pub struct AiState {
    client: Client,
    proxy: Mutex<Option<ProxyServer>>,
    opencode: Mutex<Option<OpenCodeProcess>>,
    analyses: RwLock<HashMap<String, StoredAnalysis>>,
    sessions: RwLock<HashMap<String, String>>,
}

impl AiState {
    /// 创建复用连接池和空运行状态。
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            client: Client::builder()
                .connect_timeout(Duration::from_secs(15))
                .timeout(Duration::from_secs(15 * 60))
                .build()
                .map_err(|error| error.to_string())?,
            proxy: Mutex::new(None),
            opencode: Mutex::new(None),
            analyses: RwLock::new(HashMap::new()),
            sessions: RwLock::new(HashMap::new()),
        })
    }
}

struct ProxyServer {
    port: u16,
    _shutdown: oneshot::Sender<()>,
}

struct OpenCodeProcess {
    child: Child,
    port: u16,
    password: String,
    workspace: PathBuf,
}

#[derive(Clone)]
struct ProxyState {
    app: AppHandle,
    client: Client,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AiSettingsFile {
    upstream_url: String,
    model: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAiSettingsRequest {
    upstream_url: String,
    model: String,
    api_key: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettingsStatus {
    upstream_url: String,
    model: String,
    has_api_key: bool,
    proxy_url: String,
    tools: AiToolStatus,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AiToolStatus {
    opencode_ready: bool,
    ffmpeg_ready: bool,
    ffprobe_ready: bool,
    opencode_version: Option<String>,
    ffmpeg_version: Option<String>,
}

#[derive(Debug, Clone)]
struct StoredAnalysis {
    id: String,
    source_path: PathBuf,
    file_name: String,
    duration: f64,
    width: u32,
    height: u32,
    fps: f64,
    frames: Vec<StoredFrame>,
}

#[derive(Debug, Clone)]
struct StoredFrame {
    timestamp: f64,
    path: PathBuf,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoAnalysis {
    id: String,
    source_path: String,
    file_name: String,
    duration: f64,
    width: u32,
    height: u32,
    fps: f64,
    frames: Vec<AnalysisFrame>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AnalysisFrame {
    timestamp: f64,
    preview_url: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiChatRequest {
    session_id: Option<String>,
    analysis_id: String,
    prompt: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiChatResponse {
    session_id: String,
    text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiClip {
    title: String,
    start: f64,
    end: f64,
    reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateTimelineRequest {
    session_id: String,
    analysis_id: String,
    instruction: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiTimeline {
    source_duration: f64,
    clips: Vec<AiClip>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportClipsRequest {
    analysis_id: String,
    output_directory: String,
    clips: Vec<AiClip>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportClipsResult {
    files: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ProbeOutput {
    streams: Vec<ProbeStream>,
    format: ProbeFormat,
}

#[derive(Debug, Deserialize)]
struct ProbeStream {
    codec_type: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    r_frame_rate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ProbeFormat {
    duration: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenCodeSession {
    id: String,
}

#[derive(Debug, Deserialize)]
struct OpenCodePromptResponse {
    info: OpenCodeMessageInfo,
    parts: Vec<OpenCodePart>,
}

#[derive(Debug, Deserialize)]
struct OpenCodeMessageInfo {
    error: Option<Value>,
    structured: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct OpenCodePart {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

struct PromptResult {
    text: String,
    structured: Option<Value>,
}

/// 返回公开 AI 配置、代理地址和内置工具状态，不返回 API Key。
#[tauri::command]
pub async fn get_ai_settings(
    app: AppHandle,
    state: TauriState<'_, AiState>,
) -> Result<AiSettingsStatus, String> {
    let settings = load_ai_settings(&app).await?.unwrap_or_else(empty_settings);
    let has_api_key = tokio::task::spawn_blocking(api_key_exists)
        .await
        .map_err(|error| error.to_string())??;
    let proxy_port = ensure_proxy(&app, &state).await?;
    Ok(AiSettingsStatus {
        upstream_url: settings.upstream_url,
        model: settings.model,
        has_api_key,
        proxy_url: format!("http://127.0.0.1:{proxy_port}/v1"),
        tools: tool_status(&app).await,
    })
}

/// 校验并保存公开配置，API Key 单独写入系统凭据库。
#[tauri::command]
pub async fn save_ai_settings(
    app: AppHandle,
    state: TauriState<'_, AiState>,
    request: SaveAiSettingsRequest,
) -> Result<AiSettingsStatus, String> {
    let settings = validate_settings(request.upstream_url, request.model)?;
    if let Some(api_key) = request.api_key.filter(|value| !value.trim().is_empty()) {
        tokio::task::spawn_blocking(move || store_api_key(api_key.trim()))
            .await
            .map_err(|error| error.to_string())??;
    }
    save_settings_file(&app, &settings).await?;
    stop_opencode(&state).await;
    get_ai_settings(app, state).await
}

/// 使用 FFprobe 读取媒体信息，并用 FFmpeg 均匀抽取关键帧。
#[tauri::command]
pub async fn analyze_video(
    app: AppHandle,
    state: TauriState<'_, AiState>,
    path: String,
) -> Result<VideoAnalysis, String> {
    let source_path = PathBuf::from(path);
    if !source_path.is_file() {
        return Err("视频文件不存在".into());
    }
    let ffprobe = tool_path(&app, "tools/ffmpeg/bin/ffprobe")?;
    let ffmpeg = tool_path(&app, "tools/ffmpeg/bin/ffmpeg")?;
    ensure_executable(&ffprobe, "FFprobe")?;
    ensure_executable(&ffmpeg, "FFmpeg")?;

    let probe = probe_video(&ffprobe, &source_path).await?;
    let video_stream = probe
        .streams
        .iter()
        .find(|stream| stream.codec_type.as_deref() == Some("video"))
        .ok_or("文件中没有视频轨道")?;
    let duration = probe
        .format
        .duration
        .as_deref()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or("无法读取视频时长")?;
    let width = video_stream.width.ok_or("无法读取视频宽度")?;
    let height = video_stream.height.ok_or("无法读取视频高度")?;
    let fps = video_stream
        .r_frame_rate
        .as_deref()
        .and_then(parse_frame_rate)
        .unwrap_or(0.0);

    let id = Uuid::new_v4().to_string();
    let analysis_dir = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join("ai-analysis")
        .join(&id);
    fs::create_dir_all(&analysis_dir)
        .await
        .map_err(|error| error.to_string())?;

    let count = MAX_FRAMES.min(duration.ceil().max(1.0) as usize);
    let mut stored_frames = Vec::with_capacity(count);
    let mut public_frames = Vec::with_capacity(count);
    for index in 0..count {
        let timestamp =
            (((index as f64) + 0.5) * duration / count as f64).min((duration - 0.05).max(0.0));
        let frame_path = analysis_dir.join(format!("frame-{index:02}.jpg"));
        extract_frame(&ffmpeg, &source_path, &frame_path, timestamp).await?;
        let bytes = fs::read(&frame_path)
            .await
            .map_err(|error| error.to_string())?;
        public_frames.push(AnalysisFrame {
            timestamp: round_millis(timestamp),
            preview_url: format!("data:image/jpeg;base64,{}", BASE64.encode(bytes)),
        });
        stored_frames.push(StoredFrame {
            timestamp,
            path: frame_path,
        });
    }

    let file_name = source_path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("video")
        .to_string();
    let analysis = StoredAnalysis {
        id: id.clone(),
        source_path: source_path.clone(),
        file_name: file_name.clone(),
        duration,
        width,
        height,
        fps,
        frames: stored_frames,
    };
    state.analyses.write().await.insert(id.clone(), analysis);

    Ok(VideoAnalysis {
        id,
        source_path: source_path.to_string_lossy().into_owned(),
        file_name,
        duration: round_millis(duration),
        width,
        height,
        fps: round_millis(fps),
        frames: public_frames,
    })
}

/// 向隔离的 OpenCode 会话发送文本，首次消息自动附带抽取帧。
#[tauri::command]
pub async fn ai_chat(
    app: AppHandle,
    state: TauriState<'_, AiState>,
    request: AiChatRequest,
) -> Result<AiChatResponse, String> {
    let prompt = request.prompt.trim();
    if prompt.is_empty() {
        return Err("请输入要询问的内容".into());
    }
    let analysis = get_analysis(&state, &request.analysis_id).await?;
    let settings = require_ai_settings(&app).await?;
    let process = ensure_opencode(&app, &state, &settings).await?;
    let (session_id, attach_frames) = match request.session_id {
        Some(session_id) => {
            verify_session_analysis(&state, &session_id, &analysis.id).await?;
            (session_id, false)
        }
        None => {
            let session_id = create_opencode_session(&state.client, &process, &settings).await?;
            state
                .sessions
                .write()
                .await
                .insert(session_id.clone(), analysis.id.clone());
            (session_id, true)
        }
    };

    let user_text = if attach_frames {
        format!(
            "素材：{}；时长 {:.3} 秒；分辨率 {}x{}；帧率 {:.3} fps。\n\n用户要求：{}",
            analysis.file_name,
            analysis.duration,
            analysis.width,
            analysis.height,
            analysis.fps,
            prompt
        )
    } else {
        prompt.to_string()
    };
    let result = send_opencode_prompt(
        &state.client,
        &process,
        &settings,
        &session_id,
        &user_text,
        attach_frames.then_some(&analysis.frames),
        None,
    )
    .await?;
    if result.text.trim().is_empty() {
        return Err("AI 未返回文本内容".into());
    }
    Ok(AiChatResponse {
        session_id,
        text: result.text,
    })
}

/// 让当前 OpenCode 会话生成结构化剪辑时间线，并在本地严格校验区间。
#[tauri::command]
pub async fn generate_timeline(
    app: AppHandle,
    state: TauriState<'_, AiState>,
    request: GenerateTimelineRequest,
) -> Result<AiTimeline, String> {
    let analysis = get_analysis(&state, &request.analysis_id).await?;
    verify_session_analysis(&state, &request.session_id, &analysis.id).await?;
    let settings = require_ai_settings(&app).await?;
    let process = ensure_opencode(&app, &state, &settings).await?;
    let instruction = if request.instruction.trim().is_empty() {
        "根据此前对话和素材画面，提取值得保留的精彩片段。"
    } else {
        request.instruction.trim()
    };
    let format = json!({
        "type": "json_schema",
        "schema": {
            "type": "object",
            "properties": {
                "clips": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": 30,
                    "items": {
                        "type": "object",
                        "properties": {
                            "title": { "type": "string" },
                            "start": { "type": "number" },
                            "end": { "type": "number" },
                            "reason": { "type": "string" }
                        },
                        "required": ["title", "start", "end", "reason"],
                        "additionalProperties": false
                    }
                }
            },
            "required": ["clips"],
            "additionalProperties": false
        },
        "retryCount": 2
    });
    let prompt = format!(
        "{}\n素材总时长为 {:.3} 秒。只选择能从关键帧和对话中得到依据的片段；每段必须满足 0 <= start < end <= {:.3}，时间单位为秒。",
        instruction, analysis.duration, analysis.duration
    );
    let result = send_opencode_prompt(
        &state.client,
        &process,
        &settings,
        &request.session_id,
        &prompt,
        None,
        Some(format),
    )
    .await?;
    let structured = result.structured.ok_or("AI 未返回结构化时间线")?;
    let raw_clips = structured
        .get("clips")
        .cloned()
        .ok_or("AI 时间线缺少 clips 字段")?;
    let clips: Vec<AiClip> =
        serde_json::from_value(raw_clips).map_err(|_| "AI 返回的时间线格式无效".to_string())?;
    let clips = validate_clips(clips, analysis.duration)?;
    Ok(AiTimeline {
        source_duration: round_millis(analysis.duration),
        clips,
    })
}

/// 按已经校验的时间线逐段重编码为独立 MP4 文件。
#[tauri::command]
pub async fn export_clips(
    app: AppHandle,
    state: TauriState<'_, AiState>,
    request: ExportClipsRequest,
) -> Result<ExportClipsResult, String> {
    let analysis = get_analysis(&state, &request.analysis_id).await?;
    let clips = validate_clips(request.clips, analysis.duration)?;
    let output_directory = PathBuf::from(request.output_directory);
    if !output_directory.is_dir() {
        return Err("导出目录不存在".into());
    }
    let ffmpeg = tool_path(&app, "tools/ffmpeg/bin/ffmpeg")?;
    ensure_executable(&ffmpeg, "FFmpeg")?;
    let id_prefix = analysis.id.chars().take(8).collect::<String>();
    let mut files = Vec::with_capacity(clips.len());
    for (index, clip) in clips.iter().enumerate() {
        let title = safe_clip_title(&clip.title);
        let output = output_directory.join(format!(
            "sportcamera-{}-{:02}-{}.mp4",
            id_prefix,
            index + 1,
            title
        ));
        if output.exists() {
            return Err(format!("导出文件已存在：{}", output.display()));
        }
        export_clip(&ffmpeg, &analysis.source_path, &output, clip).await?;
        files.push(output.to_string_lossy().into_owned());
    }
    Ok(ExportClipsResult { files })
}

/// 本地代理健康检查。
async fn proxy_health() -> Json<Value> {
    Json(json!({ "healthy": true }))
}

/// 返回当前配置模型，满足兼容客户端的模型发现请求。
async fn proxy_models(AxumState(state): AxumState<ProxyState>) -> Response<Body> {
    match load_ai_settings(&state.app).await {
        Ok(Some(settings)) => json_response(
            StatusCode::OK,
            json!({
                "object": "list",
                "data": [{ "id": settings.model, "object": "model", "owned_by": "sportcamera" }]
            }),
        ),
        _ => proxy_error(StatusCode::SERVICE_UNAVAILABLE, "AI 尚未配置"),
    }
}

/// 将 OpenCode 的 Chat Completions 请求转发到用户配置的上游。
async fn proxy_chat(AxumState(state): AxumState<ProxyState>, body: Bytes) -> Response<Body> {
    let Some(settings) = load_ai_settings(&state.app).await.ok().flatten() else {
        return proxy_error(StatusCode::SERVICE_UNAVAILABLE, "AI 尚未配置");
    };
    let endpoint = match upstream_chat_endpoint(&settings.upstream_url) {
        Ok(value) => value,
        Err(message) => return proxy_error(StatusCode::BAD_REQUEST, &message),
    };
    let api_key = match tokio::task::spawn_blocking(read_api_key).await {
        Ok(Ok(value)) => value,
        _ => return proxy_error(StatusCode::SERVICE_UNAVAILABLE, "API Key 不可用"),
    };
    let response = match state
        .client
        .post(endpoint)
        .bearer_auth(api_key)
        .header(CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await
    {
        Ok(value) => value,
        Err(_) => return proxy_error(StatusCode::BAD_GATEWAY, "无法连接上游 AI 服务"),
    };
    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/json")
        .to_string();
    let bytes = match response.bytes().await {
        Ok(value) => value,
        Err(_) => return proxy_error(StatusCode::BAD_GATEWAY, "读取上游 AI 响应失败"),
    };
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, content_type)
        .body(Body::from(bytes))
        .unwrap_or_else(|_| proxy_error(StatusCode::INTERNAL_SERVER_ERROR, "代理响应失败"))
}

/// 启动仅绑定回环地址的本地 OpenAI 兼容代理。
async fn ensure_proxy(app: &AppHandle, state: &AiState) -> Result<u16, String> {
    let mut proxy = state.proxy.lock().await;
    if let Some(server) = proxy.as_ref() {
        return Ok(server.port);
    }
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|error| error.to_string())?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    let routes = Router::new()
        .route("/health", get(proxy_health))
        .route("/v1/models", get(proxy_models))
        .route("/v1/chat/completions", post(proxy_chat))
        .layer(DefaultBodyLimit::max(MAX_PROXY_BODY))
        .with_state(ProxyState {
            app: app.clone(),
            client: state.client.clone(),
        });
    let (shutdown_tx, shutdown_rx) = oneshot::channel();
    tauri::async_runtime::spawn(async move {
        let _ = axum::serve(listener, routes)
            .with_graceful_shutdown(async move {
                let _ = shutdown_rx.await;
            })
            .await;
    });
    *proxy = Some(ProxyServer {
        port,
        _shutdown: shutdown_tx,
    });
    Ok(port)
}

/// 启动使用私有 XDG 目录和随机 Basic Auth 密码的 OpenCode Server。
async fn ensure_opencode(
    app: &AppHandle,
    state: &AiState,
    settings: &AiSettingsFile,
) -> Result<Arc<OpenCodeConnection>, String> {
    let proxy_port = ensure_proxy(app, state).await?;
    let mut process = state.opencode.lock().await;
    if let Some(existing) = process.as_mut() {
        match existing.child.try_wait() {
            Ok(None) => {
                return Ok(Arc::new(OpenCodeConnection::from_process(existing)));
            }
            _ => *process = None,
        }
    }

    let paths = private_paths(app)?;
    create_private_directories(&paths).await?;
    write_opencode_config(&paths, settings, proxy_port).await?;
    let binary = tool_path(app, "tools/opencode/opencode")?;
    ensure_executable(&binary, "OpenCode")?;
    let port = reserve_loopback_port().await?;
    let password = Uuid::new_v4().to_string();
    let mut command = Command::new(binary);
    command
        .arg("serve")
        .arg("--hostname")
        .arg("127.0.0.1")
        .arg("--port")
        .arg(port.to_string())
        .arg("--pure")
        .current_dir(&paths.workspace)
        .env("OPENCODE_SERVER_USERNAME", OPENCODE_USERNAME)
        .env("OPENCODE_SERVER_PASSWORD", &password)
        .env("XDG_CONFIG_HOME", &paths.config_root)
        .env("XDG_DATA_HOME", &paths.data_root)
        .env("XDG_CACHE_HOME", &paths.cache_root)
        .env_remove("OPENCODE_CONFIG")
        .env_remove("OPENCODE_CONFIG_CONTENT")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let child = command.spawn().map_err(|error| error.to_string())?;
    let mut started = OpenCodeProcess {
        child,
        port,
        password,
        workspace: paths.workspace,
    };
    wait_for_opencode(&state.client, &mut started).await?;
    let connection = Arc::new(OpenCodeConnection::from_process(&started));
    *process = Some(started);
    Ok(connection)
}

#[derive(Debug)]
struct OpenCodeConnection {
    port: u16,
    password: String,
    workspace: PathBuf,
}

impl OpenCodeConnection {
    /// 从子进程状态复制调用所需的非句柄数据。
    fn from_process(process: &OpenCodeProcess) -> Self {
        Self {
            port: process.port,
            password: process.password.clone(),
            workspace: process.workspace.clone(),
        }
    }

    /// 返回本地 OpenCode Server 根地址。
    fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

/// 停止旧 OpenCode 进程，使模型或代理配置变更立即生效。
async fn stop_opencode(state: &AiState) {
    let mut process = state.opencode.lock().await;
    if let Some(mut child) = process.take() {
        let _ = child.child.kill().await;
        let _ = child.child.wait().await;
    }
    state.sessions.write().await.clear();
}

/// 等待 OpenCode 健康接口可用，并尽早报告子进程退出。
async fn wait_for_opencode(client: &Client, process: &mut OpenCodeProcess) -> Result<(), String> {
    let url = format!("http://127.0.0.1:{}/global/health", process.port);
    for _ in 0..80 {
        if process
            .child
            .try_wait()
            .map_err(|error| error.to_string())?
            .is_some()
        {
            return Err("OpenCode Server 启动失败".into());
        }
        if let Ok(response) = client
            .get(&url)
            .basic_auth(OPENCODE_USERNAME, Some(&process.password))
            .send()
            .await
        {
            if response.status().is_success() {
                return Ok(());
            }
        }
        sleep(Duration::from_millis(100)).await;
    }
    Err("等待 OpenCode Server 启动超时".into())
}

/// 创建绑定当前模型的 OpenCode 会话。
async fn create_opencode_session(
    client: &Client,
    process: &OpenCodeConnection,
    settings: &AiSettingsFile,
) -> Result<String, String> {
    let response = client
        .post(format!("{}/session", process.base_url()))
        .query(&[("directory", process.workspace.to_string_lossy().as_ref())])
        .basic_auth(OPENCODE_USERNAME, Some(&process.password))
        .json(&json!({
            "title": "SportCamera 视频分析",
            "agent": "sportcamera",
            "model": { "id": settings.model, "providerID": PROVIDER_ID }
        }))
        .send()
        .await
        .map_err(|_| "无法连接 OpenCode Server".to_string())?;
    if !response.status().is_success() {
        return Err(format!("OpenCode 创建会话失败（{}）", response.status()));
    }
    response
        .json::<OpenCodeSession>()
        .await
        .map(|value| value.id)
        .map_err(|_| "OpenCode 会话响应格式无效".to_string())
}

/// 调用 OpenCode 消息接口，并按需要附带图片和结构化输出格式。
async fn send_opencode_prompt(
    client: &Client,
    process: &OpenCodeConnection,
    settings: &AiSettingsFile,
    session_id: &str,
    prompt: &str,
    frames: Option<&Vec<StoredFrame>>,
    format: Option<Value>,
) -> Result<PromptResult, String> {
    let mut parts = vec![json!({ "type": "text", "text": prompt })];
    if let Some(frames) = frames {
        for frame in frames {
            let bytes = fs::read(&frame.path)
                .await
                .map_err(|_| "读取分析帧失败".to_string())?;
            parts.push(json!({
                "type": "file",
                "mime": "image/jpeg",
                "filename": format!("frame-{:.3}s.jpg", frame.timestamp),
                "url": format!("data:image/jpeg;base64,{}", BASE64.encode(bytes))
            }));
        }
    }
    let mut payload = json!({
        "model": { "providerID": PROVIDER_ID, "modelID": settings.model },
        "agent": "sportcamera",
        "parts": parts
    });
    if let Some(format) = format {
        payload["format"] = format;
    }
    let response = client
        .post(format!(
            "{}/session/{}/message",
            process.base_url(),
            session_id
        ))
        .query(&[("directory", process.workspace.to_string_lossy().as_ref())])
        .basic_auth(OPENCODE_USERNAME, Some(&process.password))
        .json(&payload)
        .send()
        .await
        .map_err(|_| "无法连接 OpenCode Server".to_string())?;
    if !response.status().is_success() {
        return Err(format!("OpenCode 消息请求失败（{}）", response.status()));
    }
    let response = response
        .json::<OpenCodePromptResponse>()
        .await
        .map_err(|_| "OpenCode 消息响应格式无效".to_string())?;
    if response.info.error.is_some() {
        return Err("上游 AI 请求失败，请检查地址、API Key、模型和额度".into());
    }
    let text = response
        .parts
        .into_iter()
        .filter(|part| part.kind == "text")
        .filter_map(|part| part.text)
        .collect::<Vec<_>>()
        .join("\n");
    Ok(PromptResult {
        text,
        structured: response.info.structured,
    })
}

/// 校验会话只使用创建时绑定的素材分析。
async fn verify_session_analysis(
    state: &AiState,
    session_id: &str,
    analysis_id: &str,
) -> Result<(), String> {
    match state.sessions.read().await.get(session_id) {
        Some(value) if value == analysis_id => Ok(()),
        Some(_) => Err("该会话属于另一段素材".into()),
        None => Err("AI 会话已失效，请重新开始素材对话".into()),
    }
}

/// 从内存分析索引中读取素材，避免前端伪造帧路径或媒体参数。
async fn get_analysis(state: &AiState, id: &str) -> Result<StoredAnalysis, String> {
    state
        .analyses
        .read()
        .await
        .get(id)
        .cloned()
        .ok_or_else(|| "素材分析已失效，请重新分析".to_string())
}

/// 运行 FFprobe 并解析 JSON 媒体信息。
async fn probe_video(ffprobe: &Path, source: &Path) -> Result<ProbeOutput, String> {
    let output = Command::new(ffprobe)
        .arg("-v")
        .arg("error")
        .arg("-show_entries")
        .arg("format=duration:stream=codec_type,width,height,r_frame_rate")
        .arg("-of")
        .arg("json")
        .arg(source)
        .output()
        .await
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("FFprobe 无法读取该视频".into());
    }
    serde_json::from_slice(&output.stdout).map_err(|_| "FFprobe 返回格式无效".to_string())
}

/// 在指定时间点导出一张压缩 JPEG 关键帧。
async fn extract_frame(
    ffmpeg: &Path,
    source: &Path,
    output: &Path,
    timestamp: f64,
) -> Result<(), String> {
    let result = Command::new(ffmpeg)
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-ss")
        .arg(format!("{timestamp:.3}"))
        .arg("-i")
        .arg(source)
        .arg("-frames:v")
        .arg("1")
        .arg("-vf")
        .arg("scale=min(1280\\,iw):-2")
        .arg("-q:v")
        .arg("3")
        .arg("-y")
        .arg(output)
        .status()
        .await
        .map_err(|error| error.to_string())?;
    if result.success() {
        Ok(())
    } else {
        Err(format!("FFmpeg 抽取 {:.3} 秒画面失败", timestamp))
    }
}

/// 重编码一个时间段，保证非关键帧边界也能准确裁切。
async fn export_clip(
    ffmpeg: &Path,
    source: &Path,
    output: &Path,
    clip: &AiClip,
) -> Result<(), String> {
    let result = Command::new(ffmpeg)
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-ss")
        .arg(format!("{:.3}", clip.start))
        .arg("-i")
        .arg(source)
        .arg("-t")
        .arg(format!("{:.3}", clip.end - clip.start))
        .arg("-map")
        .arg("0:v:0")
        .arg("-map")
        .arg("0:a:0?")
        .arg("-c:v")
        .arg("libx264")
        .arg("-preset")
        .arg("medium")
        .arg("-crf")
        .arg("18")
        .arg("-c:a")
        .arg("aac")
        .arg("-b:a")
        .arg("192k")
        .arg("-movflags")
        .arg("+faststart")
        .arg(output)
        .status()
        .await
        .map_err(|error| error.to_string())?;
    if result.success() {
        Ok(())
    } else {
        Err(format!("导出片段“{}”失败", clip.title))
    }
}

/// 严格检查 AI 时间线边界、数量和数值有效性。
fn validate_clips(mut clips: Vec<AiClip>, duration: f64) -> Result<Vec<AiClip>, String> {
    if clips.is_empty() || clips.len() > 30 {
        return Err("时间线必须包含 1 到 30 个片段".into());
    }
    for clip in &mut clips {
        clip.title = clip.title.trim().to_string();
        clip.reason = clip.reason.trim().to_string();
        if clip.title.is_empty() {
            return Err("片段标题不能为空".into());
        }
        if !clip.start.is_finite()
            || !clip.end.is_finite()
            || clip.start < 0.0
            || clip.end > duration + 0.001
            || clip.end - clip.start < 0.1
        {
            return Err(format!("片段“{}”的时间范围无效", clip.title));
        }
        clip.start = round_millis(clip.start);
        clip.end = round_millis(clip.end.min(duration));
    }
    clips.sort_by(|left, right| left.start.total_cmp(&right.start));
    Ok(clips)
}

/// 把标题转换为长度受限且可作为 macOS/Windows 文件名的形式。
fn safe_clip_title(value: &str) -> String {
    let title = value
        .chars()
        .filter_map(|character| {
            if character.is_alphanumeric() || matches!(character, '-' | '_') {
                Some(character)
            } else if character.is_whitespace() {
                Some('-')
            } else {
                None
            }
        })
        .take(40)
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    if title.is_empty() {
        "clip".into()
    } else {
        title
    }
}

/// 解析 FFprobe 的有理数帧率。
fn parse_frame_rate(value: &str) -> Option<f64> {
    let (numerator, denominator) = value.split_once('/')?;
    let numerator = numerator.parse::<f64>().ok()?;
    let denominator = denominator.parse::<f64>().ok()?;
    (denominator != 0.0).then_some(numerator / denominator)
}

/// 将浮点秒数统一到毫秒精度。
fn round_millis(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// 生成 OpenAI Chat Completions 上游地址。
fn upstream_chat_endpoint(base: &str) -> Result<Url, String> {
    let normalized = validate_upstream_url(base)?;
    let text = normalized.as_str().trim_end_matches('/');
    let endpoint = if text.ends_with("/chat/completions") {
        text.to_string()
    } else if text.ends_with("/v1") {
        format!("{text}/chat/completions")
    } else {
        format!("{text}/v1/chat/completions")
    };
    Url::parse(&endpoint).map_err(|_| "上游 AI 地址格式无效".to_string())
}

/// 只接受带主机名的 HTTP(S) 上游地址。
fn validate_upstream_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value.trim()).map_err(|_| "上游 AI 地址格式无效")?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("上游 AI 地址必须是 HTTP(S) URL".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("上游 AI 地址不能包含查询参数或锚点".into());
    }
    Ok(url)
}

/// 校验并规范化公开 AI 配置。
fn validate_settings(upstream_url: String, model: String) -> Result<AiSettingsFile, String> {
    let url = validate_upstream_url(&upstream_url)?;
    let model = model.trim();
    if model.is_empty() {
        return Err("模型名称不能为空".into());
    }
    Ok(AiSettingsFile {
        upstream_url: url.as_str().trim_end_matches('/').to_string(),
        model: model.to_string(),
    })
}

/// 返回尚未配置时的公开空值。
fn empty_settings() -> AiSettingsFile {
    AiSettingsFile {
        upstream_url: String::new(),
        model: String::new(),
    }
}

/// 要求 AI 地址、模型和 Keychain 密钥都已配置。
async fn require_ai_settings(app: &AppHandle) -> Result<AiSettingsFile, String> {
    let settings = load_ai_settings(app).await?.ok_or("请先配置 AI 服务")?;
    tokio::task::spawn_blocking(read_api_key)
        .await
        .map_err(|error| error.to_string())??;
    Ok(settings)
}

/// 读取不含密钥的 AI JSON 配置。
async fn load_ai_settings(app: &AppHandle) -> Result<Option<AiSettingsFile>, String> {
    let path = settings_path(app)?;
    match fs::read(path).await {
        Ok(data) => serde_json::from_slice(&data)
            .map(Some)
            .map_err(|_| "AI 配置文件格式无效".to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// 原子保存不含密钥的 AI JSON 配置。
async fn save_settings_file(app: &AppHandle, settings: &AiSettingsFile) -> Result<(), String> {
    let path = settings_path(app)?;
    let parent = path.parent().ok_or("AI 配置目录无效")?;
    fs::create_dir_all(parent)
        .await
        .map_err(|error| error.to_string())?;
    let temporary = path.with_extension("json.tmp");
    fs::write(
        &temporary,
        serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())?,
    )
    .await
    .map_err(|error| error.to_string())?;
    fs::rename(temporary, path)
        .await
        .map_err(|error| error.to_string())
}

/// 返回 AI 配置文件路径。
fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|path| path.join("ai-settings.json"))
        .map_err(|error| error.to_string())
}

/// 将 API Key 存入系统凭据库。
fn store_api_key(value: &str) -> Result<(), String> {
    Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
        .and_then(|entry| entry.set_password(value))
        .map_err(|_| "无法将 API Key 写入系统凭据库".to_string())
}

/// 从系统凭据库读取 API Key，只供 Rust 代理内部使用。
fn read_api_key() -> Result<String, String> {
    Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
        .and_then(|entry| entry.get_password())
        .map_err(|error| match error {
            KeyringError::NoEntry => "尚未保存 API Key".to_string(),
            _ => "无法读取系统凭据库中的 API Key".to_string(),
        })
}

/// 检查 API Key 是否存在而不把值返回给 WebView。
fn api_key_exists() -> Result<bool, String> {
    match Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).and_then(|entry| entry.get_password()) {
        Ok(_) => Ok(true),
        Err(KeyringError::NoEntry) => Ok(false),
        Err(_) => Err("无法访问系统凭据库".into()),
    }
}

struct PrivatePaths {
    config_root: PathBuf,
    data_root: PathBuf,
    cache_root: PathBuf,
    workspace: PathBuf,
}

/// 生成与用户全局 OpenCode 配置完全隔离的私有目录。
fn private_paths(app: &AppHandle) -> Result<PrivatePaths, String> {
    let config = app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?
        .join("opencode-runtime");
    let data = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("opencode-runtime");
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join("opencode-runtime");
    Ok(PrivatePaths {
        config_root: config,
        data_root: data.clone(),
        cache_root: cache,
        workspace: data.join("workspace"),
    })
}

/// 创建 OpenCode 私有配置、数据、缓存和工作目录。
async fn create_private_directories(paths: &PrivatePaths) -> Result<(), String> {
    for path in [
        paths.config_root.join("opencode"),
        paths.data_root.clone(),
        paths.cache_root.clone(),
        paths.workspace.clone(),
    ] {
        fs::create_dir_all(path)
            .await
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// 写入仅指向本地代理且禁止工具权限的 OpenCode 配置。
async fn write_opencode_config(
    paths: &PrivatePaths,
    settings: &AiSettingsFile,
    proxy_port: u16,
) -> Result<(), String> {
    let mut models = Map::new();
    models.insert(
        settings.model.clone(),
        json!({
            "name": settings.model,
            "attachment": true,
            "tool_call": true,
            "modalities": {
                "input": ["text", "image"],
                "output": ["text"]
            },
            "limit": {
                "context": 128000,
                "output": 32000
            }
        }),
    );
    let config = json!({
        "$schema": "https://opencode.ai/config.json",
        "autoupdate": false,
        "share": "disabled",
        "default_agent": "sportcamera",
        "provider": {
            PROVIDER_ID: {
                "npm": "@ai-sdk/openai-compatible",
                "name": "SportCamera AI",
                "options": {
                    "baseURL": format!("http://127.0.0.1:{proxy_port}/v1"),
                    "apiKey": "sportcamera-local"
                },
                "models": models
            }
        },
        "agent": {
            "sportcamera": {
                "description": "分析 SportCamera 视频关键帧并生成剪辑时间线",
                "mode": "primary",
                "prompt": "你是专业体育视频剪辑助理。只依据用户提供的素材信息、关键帧和当前对话回答，不调用任何工具，不虚构未见画面。时间线必须使用秒并严格位于素材时长内。",
                "tools": {
                    "bash": false,
                    "edit": false,
                    "write": false,
                    "read": false,
                    "glob": false,
                    "grep": false,
                    "task": false,
                    "webfetch": false
                },
                "permission": {
                    "*": "deny",
                    "StructuredOutput": "allow"
                }
            }
        },
        "permission": {
            "*": "deny",
            "StructuredOutput": "allow"
        }
    });
    let path = paths.config_root.join("opencode").join("opencode.json");
    fs::write(
        path,
        serde_json::to_vec_pretty(&config).map_err(|error| error.to_string())?,
    )
    .await
    .map_err(|error| error.to_string())
}

/// 预占一个回环端口供 OpenCode Server 使用。
async fn reserve_loopback_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|error| error.to_string())?;
    listener
        .local_addr()
        .map(|address| address.port())
        .map_err(|error| error.to_string())
}

/// 解析 Tauri 资源目录中的内置工具路径。
fn tool_path(app: &AppHandle, relative: &str) -> Result<PathBuf, String> {
    app.path()
        .resource_dir()
        .map(|path| path.join(relative))
        .map_err(|error| error.to_string())
}

/// 确认内置工具已随应用打包。
fn ensure_executable(path: &Path, name: &str) -> Result<(), String> {
    if path.is_file() {
        Ok(())
    } else {
        Err(format!("内置 {name} 不存在，请重新安装完整应用"))
    }
}

/// 查询内置工具版本，供设置界面展示可用性。
async fn tool_status(app: &AppHandle) -> AiToolStatus {
    let opencode = tool_path(app, "tools/opencode/opencode").ok();
    let ffmpeg = tool_path(app, "tools/ffmpeg/bin/ffmpeg").ok();
    let ffprobe = tool_path(app, "tools/ffmpeg/bin/ffprobe").ok();
    let opencode_version = match opencode.as_deref().filter(|path| path.is_file()) {
        Some(path) => command_version(path, "--version").await,
        None => None,
    };
    let ffmpeg_version = match ffmpeg.as_deref().filter(|path| path.is_file()) {
        Some(path) => command_version(path, "-version").await,
        None => None,
    };
    AiToolStatus {
        opencode_ready: opencode.as_deref().is_some_and(Path::is_file),
        ffmpeg_ready: ffmpeg.as_deref().is_some_and(Path::is_file),
        ffprobe_ready: ffprobe.as_deref().is_some_and(Path::is_file),
        opencode_version,
        ffmpeg_version,
    }
}

/// 读取命令首行版本信息，失败时仅标记无版本。
async fn command_version(path: &Path, argument: &str) -> Option<String> {
    let output = Command::new(path).arg(argument).output().await.ok()?;
    let text = if output.stdout.is_empty() {
        String::from_utf8(output.stderr).ok()?
    } else {
        String::from_utf8(output.stdout).ok()?
    };
    text.lines().next().map(str::to_string)
}

/// 构造不包含内部细节的代理 JSON 错误。
fn proxy_error(status: StatusCode, message: &str) -> Response<Body> {
    json_response(
        status,
        json!({ "error": { "message": message, "type": "sportcamera_proxy_error" } }),
    )
}

/// 构造标准 JSON HTTP 响应。
fn json_response(status: StatusCode, value: Value) -> Response<Body> {
    (status, Json(value)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 上游根地址应补齐 OpenAI v1 Chat Completions 路径。
    #[test]
    fn appends_chat_completions_to_root_url() {
        assert_eq!(
            upstream_chat_endpoint("https://example.com")
                .unwrap()
                .as_str(),
            "https://example.com/v1/chat/completions"
        );
        assert_eq!(
            upstream_chat_endpoint("https://example.com/api/v1")
                .unwrap()
                .as_str(),
            "https://example.com/api/v1/chat/completions"
        );
    }

    /// 已包含完整接口路径时不得重复拼接。
    #[test]
    fn keeps_complete_chat_completions_url() {
        assert_eq!(
            upstream_chat_endpoint("https://example.com/v1/chat/completions")
                .unwrap()
                .as_str(),
            "https://example.com/v1/chat/completions"
        );
    }

    /// 时间线必须位于素材范围且每段至少 100 毫秒。
    #[test]
    fn validates_timeline_boundaries() {
        let valid = validate_clips(
            vec![AiClip {
                title: " Goal ".into(),
                start: 1.2345,
                end: 2.3456,
                reason: " action ".into(),
            }],
            10.0,
        )
        .unwrap();
        assert_eq!(valid[0].title, "Goal");
        assert_eq!(valid[0].start, 1.235);
        assert!(validate_clips(
            vec![AiClip {
                title: "bad".into(),
                start: 9.0,
                end: 10.1,
                reason: "outside".into(),
            }],
            10.0,
        )
        .is_err());
    }

    /// FFprobe 有理数帧率应转换为浮点值。
    #[test]
    fn parses_fractional_frame_rate() {
        assert_eq!(parse_frame_rate("50/1"), Some(50.0));
        assert_eq!(parse_frame_rate("30000/1001").unwrap().round(), 30.0);
        assert_eq!(parse_frame_rate("1/0"), None);
    }

    /// 导出标题应移除路径分隔符和标点。
    #[test]
    fn sanitizes_clip_title() {
        assert_eq!(safe_clip_title("Goal / Final!"), "Goal--Final");
        assert_eq!(safe_clip_title("///"), "clip");
    }
}
