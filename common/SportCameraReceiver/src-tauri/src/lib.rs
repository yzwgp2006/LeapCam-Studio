mod ai;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use futures_util::StreamExt;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use reqwest::{header, Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::IpAddr,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::{fs, io::AsyncWriteExt, sync::Mutex, time::sleep};
use url::Url;
use uuid::Uuid;

const SERVICE_TYPE: &str = "_sportcamera._tcp.local.";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DiscoveredDevice {
    service_name: String,
    device_id: String,
    platform: String,
    base_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TransferVideo {
    id: String,
    file_name: String,
    created_at: String,
    duration: f64,
    file_size: u64,
    resolution: String,
    fps: u32,
    pre_record_duration: f64,
    marker_count: u32,
    thumbnail_path: Option<String>,
    download_path: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LibraryPayload {
    api_version: u32,
    device_name: String,
    mode: String,
    videos: Vec<TransferVideo>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairingRequest {
    request_id: String,
    device_id: String,
    name: String,
    platform: String,
    token: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairingStatus {
    state: String,
    token: Option<String>,
    message: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HealthPayload {
    device_id: String,
    device_name: String,
    platform: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReceiverConfig {
    receiver_id: String,
    tokens: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadProgress {
    id: String,
    transferred: u64,
    total: u64,
    bytes_per_second: u64,
    state: String,
    message: Option<String>,
}

struct ReceiverState {
    client: Client,
    config_path: PathBuf,
    config: Mutex<ReceiverConfig>,
}

/// 在本地网络中发现 SportCamera Bonjour 服务。
#[tauri::command]
async fn discover_devices(timeout_ms: u64) -> Result<Vec<DiscoveredDevice>, String> {
    tokio::task::spawn_blocking(move || {
        let daemon = ServiceDaemon::new().map_err(|error| error.to_string())?;
        let receiver = daemon
            .browse(SERVICE_TYPE)
            .map_err(|error| error.to_string())?;
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.clamp(500, 10_000));
        let mut devices = HashMap::<String, DiscoveredDevice>::new();

        while Instant::now() < deadline {
            let timeout = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(timeout.min(Duration::from_millis(300))) {
                Ok(ServiceEvent::ServiceResolved(info)) => {
                    let address = preferred_address(info.get_addresses().iter().copied());
                    let Some(address) = address else { continue };
                    let device_id = info
                        .get_property_val_str("deviceID")
                        .unwrap_or(info.get_fullname())
                        .to_string();
                    let platform = info
                        .get_property_val_str("platform")
                        .unwrap_or("ios")
                        .to_string();
                    let base_url = match address {
                        IpAddr::V4(value) => format!("http://{}:{}", value, info.get_port()),
                        IpAddr::V6(value) => format!("http://[{}]:{}", value, info.get_port()),
                    };
                    devices.insert(
                        device_id.clone(),
                        DiscoveredDevice {
                            service_name: info
                                .get_fullname()
                                .trim_end_matches(SERVICE_TYPE)
                                .trim_end_matches('.')
                                .to_string(),
                            device_id,
                            platform,
                            base_url,
                        },
                    );
                }
                Ok(_) => {}
                Err(_) => {}
            }
        }
        let _ = daemon.stop_browse(SERVICE_TYPE);
        let _ = daemon.shutdown();
        let mut result: Vec<_> = devices.into_values().collect();
        result.sort_by(|left, right| left.service_name.cmp(&right.service_name));
        Ok(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// 读取手机健康接口，把手工地址转换为完整设备信息。
#[tauri::command]
async fn resolve_manual_device(
    state: State<'_, ReceiverState>,
    base_url: String,
) -> Result<DiscoveredDevice, String> {
    let base_url = normalize_base_url(&base_url)?;
    let health: HealthPayload = state
        .client
        .get(join_url(&base_url, "/api/v1/health")?)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    Ok(DiscoveredDevice {
        service_name: health.device_name,
        device_id: health.device_id,
        platform: health.platform,
        base_url,
    })
}

/// 发起首次手机确认，或使用已保存令牌恢复可信连接。
#[tauri::command]
async fn pair_device(
    state: State<'_, ReceiverState>,
    device: DiscoveredDevice,
) -> Result<(), String> {
    let base_url = normalize_base_url(&device.base_url)?;
    let (receiver_id, existing_token) = {
        let config = state.config.lock().await;
        (
            config.receiver_id.clone(),
            config.tokens.get(&device.device_id).cloned(),
        )
    };
    let request_id = Uuid::new_v4().to_string();
    let request = PairingRequest {
        request_id: request_id.clone(),
        device_id: receiver_id,
        name: computer_name(),
        platform: std::env::consts::OS.to_string(),
        token: existing_token.clone(),
    };
    let mut status: PairingStatus = state
        .client
        .post(join_url(&base_url, "/api/v1/pairing/request")?)
        .json(&request)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;

    let deadline = Instant::now() + Duration::from_secs(180);
    while status.state == "pending" && Instant::now() < deadline {
        sleep(Duration::from_millis(800)).await;
        status = state
            .client
            .get(join_url(
                &base_url,
                &format!("/api/v1/pairing/status/{request_id}"),
            )?)
            .send()
            .await
            .map_err(|error| error.to_string())?
            .error_for_status()
            .map_err(|error| error.to_string())?
            .json()
            .await
            .map_err(|error| error.to_string())?;
    }
    if status.state != "approved" {
        return Err(status.message);
    }
    let token = status
        .token
        .or(existing_token)
        .ok_or("手机未返回访问令牌")?;
    let mut config = state.config.lock().await;
    config.tokens.insert(device.device_id, token);
    save_config(&state.config_path, &config).await
}

/// 使用可信设备令牌加载手机完整媒体库。
#[tauri::command]
async fn load_library(
    state: State<'_, ReceiverState>,
    device: DiscoveredDevice,
) -> Result<LibraryPayload, String> {
    let (receiver_id, token) = credentials(&state, &device.device_id).await?;
    state
        .client
        .get(join_url(
            &normalize_base_url(&device.base_url)?,
            "/api/v1/library",
        )?)
        .header("X-SportCamera-Device-ID", receiver_id)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())
}

/// 通过 Rust 后端读取鉴权缩略图，令牌不进入 WebView。
#[tauri::command]
async fn load_thumbnail(
    state: State<'_, ReceiverState>,
    device: DiscoveredDevice,
    path: String,
) -> Result<Option<String>, String> {
    if !path.starts_with("/api/v1/videos/") || !path.ends_with("/thumbnail") {
        return Err("缩略图路径无效".into());
    }
    let (receiver_id, token) = credentials(&state, &device.device_id).await?;
    let response = state
        .client
        .get(join_url(&normalize_base_url(&device.base_url)?, &path)?)
        .header("X-SportCamera-Device-ID", receiver_id)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let mime = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("image/jpeg")
        .to_string();
    let bytes = response
        .error_for_status()
        .map_err(|error| error.to_string())?
        .bytes()
        .await
        .map_err(|error| error.to_string())?;
    Ok(Some(format!("data:{mime};base64,{}", BASE64.encode(bytes))))
}

/// 下载原视频到 `.part` 文件，并基于 ETag 与 Range 安全续传。
#[tauri::command]
async fn download_video(
    app: AppHandle,
    state: State<'_, ReceiverState>,
    device: DiscoveredDevice,
    video: TransferVideo,
    destination: String,
) -> Result<String, String> {
    let file_name = safe_file_name(&video.file_name)?;
    let destination = PathBuf::from(destination);
    if !destination.is_dir() {
        return Err("保存目录不存在".into());
    }
    let final_path = destination.join(&file_name);
    let partial_path = destination.join(format!("{file_name}.part"));
    let metadata_path = destination.join(format!("{file_name}.part.json"));
    let base_url = normalize_base_url(&device.base_url)?;
    let download_url = join_url(&base_url, &video.download_path)?;
    let (receiver_id, token) = credentials(&state, &device.device_id).await?;

    let head = state
        .client
        .head(download_url.clone())
        .header("X-SportCamera-Device-ID", &receiver_id)
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?;
    let total = head
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(video.file_size);
    let etag = head
        .headers()
        .get(header::ETAG)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();

    let existing_meta: Option<PartialMetadata> = fs::read(&metadata_path)
        .await
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok());
    if !can_resume_partial(existing_meta.as_ref(), &etag, total) {
        let _ = fs::remove_file(&partial_path).await;
    }
    let mut offset = fs::metadata(&partial_path)
        .await
        .map(|meta| meta.len())
        .unwrap_or(0);
    if offset > total {
        let _ = fs::remove_file(&partial_path).await;
        offset = 0;
    }
    fs::write(
        &metadata_path,
        serde_json::to_vec(&PartialMetadata {
            etag: etag.clone(),
            total,
        })
        .map_err(|error| error.to_string())?,
    )
    .await
    .map_err(|error| error.to_string())?;

    let mut request = state
        .client
        .get(download_url)
        .header("X-SportCamera-Device-ID", receiver_id)
        .bearer_auth(token);
    if offset > 0 {
        request = request.header(header::RANGE, format!("bytes={offset}-"));
    }
    let response = request.send().await.map_err(|error| error.to_string())?;
    if offset > 0 && response.status() != StatusCode::PARTIAL_CONTENT {
        offset = 0;
    }
    let response = response
        .error_for_status()
        .map_err(|error| error.to_string())?;
    let mut options = fs::OpenOptions::new();
    options.create(true).write(true);
    if offset > 0 {
        options.append(true);
    } else {
        options.truncate(true);
    }
    let mut output = options
        .open(&partial_path)
        .await
        .map_err(|error| error.to_string())?;
    let started = Instant::now();
    let initial_offset = offset;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| error.to_string())?;
        output
            .write_all(&chunk)
            .await
            .map_err(|error| error.to_string())?;
        offset += chunk.len() as u64;
        let elapsed = started.elapsed().as_secs_f64().max(0.1);
        let _ = app.emit(
            "download-progress",
            DownloadProgress {
                id: video.id.clone(),
                transferred: offset,
                total,
                bytes_per_second: ((offset - initial_offset) as f64 / elapsed) as u64,
                state: "downloading".into(),
                message: None,
            },
        );
    }
    output.flush().await.map_err(|error| error.to_string())?;
    drop(output);
    let actual = fs::metadata(&partial_path)
        .await
        .map_err(|error| error.to_string())?
        .len();
    if actual != total {
        return Err(format!("文件大小不完整：{actual}/{total}"));
    }
    if final_path.exists() {
        fs::remove_file(&final_path)
            .await
            .map_err(|error| error.to_string())?;
    }
    fs::rename(&partial_path, &final_path)
        .await
        .map_err(|error| error.to_string())?;
    let _ = fs::remove_file(metadata_path).await;
    let _ = app.emit(
        "download-progress",
        DownloadProgress {
            id: video.id,
            transferred: total,
            total,
            bytes_per_second: 0,
            state: "completed".into(),
            message: None,
        },
    );
    Ok(final_path.to_string_lossy().into_owned())
}

#[derive(Debug, Serialize, Deserialize)]
struct PartialMetadata {
    etag: String,
    total: u64,
}

/// 优先返回不依赖接口作用域的 IPv4，避免生成无法连接的链路本地 IPv6 URL。
fn preferred_address(addresses: impl IntoIterator<Item = IpAddr>) -> Option<IpAddr> {
    let mut ipv6 = None;
    for address in addresses {
        match address {
            IpAddr::V4(value) if !value.is_loopback() && !value.is_unspecified() => {
                return Some(IpAddr::V4(value));
            }
            IpAddr::V6(value)
                if !value.is_loopback()
                    && !value.is_unspecified()
                    && !value.is_unicast_link_local() =>
            {
                ipv6.get_or_insert(IpAddr::V6(value));
            }
            _ => {}
        }
    }
    ipv6
}

/// 只有续传元数据与手机当前文件完全一致时才复用已有部分文件。
fn can_resume_partial(metadata: Option<&PartialMetadata>, etag: &str, total: u64) -> bool {
    metadata.is_some_and(|value| value.etag == etag && value.total == total)
}

/// 限制手工地址只能使用局域网 HTTP 根地址。
fn normalize_base_url(value: &str) -> Result<String, String> {
    let mut url = Url::parse(value).map_err(|_| "手机地址格式无效")?;
    if url.scheme() != "http" || url.host_str().is_none() {
        return Err("只支持手机显示的局域网 HTTP 地址".into());
    }
    url.set_path("");
    url.set_query(None);
    url.set_fragment(None);
    Ok(url.as_str().trim_end_matches('/').to_string())
}

/// 将服务根地址与受控 API 路径合并。
fn join_url(base: &str, path: &str) -> Result<Url, String> {
    if !path.starts_with('/') || path.contains("..") {
        return Err("接口路径无效".into());
    }
    Url::parse(&format!("{}{}", base.trim_end_matches('/'), path))
        .map_err(|error| error.to_string())
}

/// 只接受单层文件名，避免桌面下载目录穿越。
fn safe_file_name(value: &str) -> Result<String, String> {
    let path = Path::new(value);
    if value.is_empty() || path.file_name().and_then(|name| name.to_str()) != Some(value) {
        return Err("视频文件名无效".into());
    }
    Ok(value.to_string())
}

/// 返回当前电脑可读名称。
fn computer_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "SportCamera Receiver".into())
}

/// 读取连接手机所需的接收端身份和令牌。
async fn credentials(
    state: &State<'_, ReceiverState>,
    phone_id: &str,
) -> Result<(String, String), String> {
    let config = state.config.lock().await;
    let token = config
        .tokens
        .get(phone_id)
        .cloned()
        .ok_or("请先在手机上允许此电脑")?;
    Ok((config.receiver_id.clone(), token))
}

/// 原子保存接收端身份和所有手机令牌。
async fn save_config(path: &Path, config: &ReceiverConfig) -> Result<(), String> {
    let parent = path.parent().ok_or("配置目录无效")?;
    fs::create_dir_all(parent)
        .await
        .map_err(|error| error.to_string())?;
    let temporary = path.with_extension("json.tmp");
    fs::write(
        &temporary,
        serde_json::to_vec(config).map_err(|error| error.to_string())?,
    )
    .await
    .map_err(|error| error.to_string())?;
    fs::rename(temporary, path)
        .await
        .map_err(|error| error.to_string())
}

/// 加载或创建本机稳定接收端身份。
fn load_config(path: &Path) -> ReceiverConfig {
    let mut config = std::fs::read(path)
        .ok()
        .and_then(|data| serde_json::from_slice::<ReceiverConfig>(&data).ok())
        .unwrap_or_default();
    if config.receiver_id.is_empty() {
        config.receiver_id = Uuid::new_v4().to_string();
    }
    config
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_path = app.path().app_data_dir()?.join("receiver.json");
            let config = load_config(&config_path);
            if let Some(parent) = config_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&config_path, serde_json::to_vec(&config)?)?;
            app.manage(ReceiverState {
                client: Client::builder()
                    .connect_timeout(Duration::from_secs(8))
                    .timeout(Duration::from_secs(60 * 60))
                    .build()?,
                config_path,
                config: Mutex::new(config),
            });
            app.manage(ai::AiState::new().map_err(std::io::Error::other)?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            discover_devices,
            resolve_manual_device,
            pair_device,
            load_library,
            load_thumbnail,
            download_video,
            ai::get_ai_settings,
            ai::save_ai_settings,
            ai::analyze_video,
            ai::ai_chat,
            ai::generate_timeline,
            ai::export_clips
        ])
        .run(tauri::generate_context!())
        .expect("error while running SportCamera Receiver");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    /// Bonjour 同时返回多种地址时优先使用不需要作用域标识的 IPv4。
    #[test]
    fn preferred_address_uses_ipv4_before_ipv6() {
        let addresses = [
            IpAddr::V6("2001:db8::1".parse::<Ipv6Addr>().unwrap()),
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 9)),
        ];

        assert_eq!(
            preferred_address(addresses),
            Some(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 9)))
        );
    }

    /// 缺少接口作用域的链路本地 IPv6 不能用于接收端连接 URL。
    #[test]
    fn preferred_address_rejects_link_local_ipv6() {
        let addresses = [IpAddr::V6("fe80::1".parse::<Ipv6Addr>().unwrap())];

        assert_eq!(preferred_address(addresses), None);
    }

    /// 部分文件必须同时匹配 ETag 和完整长度才允许续传。
    #[test]
    fn partial_resume_requires_matching_metadata() {
        let metadata = PartialMetadata {
            etag: "video-etag".into(),
            total: 1024,
        };

        assert!(can_resume_partial(Some(&metadata), "video-etag", 1024));
        assert!(!can_resume_partial(Some(&metadata), "changed", 1024));
        assert!(!can_resume_partial(Some(&metadata), "video-etag", 2048));
        assert!(!can_resume_partial(None, "video-etag", 1024));
    }

    /// 手工地址只接受 HTTP 根地址，并移除用户误带的路径与查询参数。
    #[test]
    fn normalize_base_url_keeps_only_http_origin() {
        assert_eq!(
            normalize_base_url("http://192.168.1.9:52000/path?value=1").unwrap(),
            "http://192.168.1.9:52000"
        );
        assert!(normalize_base_url("https://192.168.1.9:52000").is_err());
    }

    /// 下载目标只能使用单层文件名。
    #[test]
    fn safe_file_name_rejects_path_components() {
        assert_eq!(
            safe_file_name("SportCamera.mov").unwrap(),
            "SportCamera.mov"
        );
        assert!(safe_file_name("../SportCamera.mov").is_err());
        assert!(safe_file_name("folder/SportCamera.mov").is_err());
    }
}
