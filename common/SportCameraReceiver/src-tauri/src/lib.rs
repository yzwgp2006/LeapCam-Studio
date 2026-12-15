mod library;
mod pairing_qr;
mod receiving;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use mdns_sd::{ServiceDaemon, ServiceEvent};
use reqwest::{header, Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::IpAddr,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tauri::{Manager, State};
use tokio::{fs, sync::Mutex, time::sleep};
use url::Url;
use uuid::Uuid;

const SERVICE_TYPE: &str = "_sportcamera._tcp.local.";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DiscoveredDevice {
    pub(crate) service_name: String,
    pub(crate) device_id: String,
    pub(crate) platform: String,
    pub(crate) base_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TransferVideo {
    pub(crate) id: String,
    pub(crate) file_name: String,
    pub(crate) created_at: String,
    pub(crate) duration: f64,
    pub(crate) file_size: u64,
    pub(crate) resolution: String,
    pub(crate) fps: u32,
    pub(crate) pre_record_duration: f64,
    pub(crate) markers: Vec<TransferMarker>,
    pub(crate) etag: String,
    pub(crate) thumbnail_path: Option<String>,
    pub(crate) download_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TransferMarker {
    pub(crate) id: String,
    pub(crate) offset: f64,
    pub(crate) created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LibraryPayload {
    pub(crate) api_version: u32,
    pub(crate) device_name: String,
    pub(crate) mode: String,
    pub(crate) videos: Vec<TransferVideo>,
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
    api_version: u32,
    device_id: String,
    device_name: String,
    platform: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReceiverConfig {
    pub(crate) receiver_id: String,
    pub(crate) tokens: HashMap<String, String>,
}

pub(crate) struct ReceiverState {
    pub(crate) client: Client,
    pub(crate) config_path: PathBuf,
    pub(crate) config: Mutex<ReceiverConfig>,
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

/// 仅在已保存过可信手机令牌时，通过 Bonjour 发现当前在线的已信任手机（用于重启后无感自动重连与端口刷新）。
#[tauri::command]
async fn discover_trusted_devices(
    state: State<'_, ReceiverState>,
    timeout_ms: u64,
) -> Result<Vec<DiscoveredDevice>, String> {
    let trusted_ids: std::collections::HashSet<String> = {
        let config = state.config.lock().await;
        config.tokens.keys().cloned().collect()
    };
    if trusted_ids.is_empty() {
        return Ok(Vec::new());
    }
    let found = discover_devices(timeout_ms).await?;
    Ok(found
        .into_iter()
        .filter(|d| trusted_ids.contains(&d.device_id))
        .collect())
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
        .get(join_url(&base_url, "/api/v2/health")?)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| format!("无法读取 v2 手机服务，请确认地址并同步升级双端：{error}"))?;
    if health.api_version != 2 {
        return Err("无线协议不匹配，请同步升级手机和电脑".into());
    }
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
    let resolved = resolve_manual_device(state.clone(), base_url.clone()).await?;
    if resolved.device_id != device.device_id {
        return Err("此地址的手机身份已变化，请重新连接".into());
    }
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
        .post(join_url(&base_url, "/api/v2/pairing/request")?)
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
                &format!("/api/v2/pairing/status/{request_id}"),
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

pub(crate) async fn load_library_internal(
    state: &ReceiverState,
    device: &DiscoveredDevice,
) -> Result<LibraryPayload, String> {
    let (receiver_id, token) = credentials(state, &device.device_id).await?;
    let payload: LibraryPayload = state
        .client
        .get(join_url(
            &normalize_base_url(&device.base_url)?,
            "/api/v2/library",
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
        .map_err(|error| error.to_string())?;
    if payload.api_version != 2 {
        return Err("无线协议不匹配，请同步升级双端".into());
    }
    Ok(payload)
}

/// 使用可信设备令牌加载手机完整媒体库。
#[tauri::command]
async fn load_library(
    state: State<'_, ReceiverState>,
    device: DiscoveredDevice,
) -> Result<LibraryPayload, String> {
    load_library_internal(&state, &device).await
}

#[tauri::command]
async fn list_collection_phone_video_ids(
    library_state: State<'_, library::LibraryState>,
    collection_id: String,
) -> Result<Vec<String>, String> {
    Ok(library::collection_phone_video_ids(&library_state, &collection_id)
        .await?
        .into_iter()
        .collect())
}

/// 通过 Rust 后端读取鉴权缩略图，令牌不进入 WebView。
#[tauri::command]
async fn load_thumbnail(
    state: State<'_, ReceiverState>,
    device: DiscoveredDevice,
    path: String,
) -> Result<Option<String>, String> {
    if !path.starts_with("/api/v2/videos/") || !path.ends_with("/thumbnail") {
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

/// 限制手工地址只能使用局域网 HTTP 根地址。
pub(crate) fn normalize_base_url(value: &str) -> Result<String, String> {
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
pub(crate) fn join_url(base: &str, path: &str) -> Result<Url, String> {
    if !path.starts_with('/') || path.contains("..") {
        return Err("接口路径无效".into());
    }
    Url::parse(&format!("{}{}", base.trim_end_matches('/'), path))
        .map_err(|error| error.to_string())
}

/// 只接受单层文件名，避免桌面下载目录穿越。
pub(crate) fn safe_file_name(value: &str) -> Result<String, String> {
    let path = Path::new(value);
    if value.is_empty()
        || value.ends_with('.')
        || value.ends_with(' ')
        || value
            .chars()
            .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
        || path.file_name().and_then(|name| name.to_str()) != Some(value)
    {
        return Err("视频文件名无效".into());
    }
    Ok(value.to_string())
}

/// 返回当前电脑可读名称（macOS 优先读取系统设置的电脑名称，失败时兜底中文名）。
pub(crate) fn computer_name() -> String {
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("/usr/sbin/scutil")
            .args(["--get", "ComputerName"])
            .output()
        {
            if output.status.success() {
                let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !name.is_empty() {
                    return name;
                }
            }
        }
    }

    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "跃影素材站".into())
}

/// 读取连接手机所需的接收端身份和令牌。
pub(crate) async fn credentials(
    state: &ReceiverState,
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
pub(crate) async fn save_config(path: &Path, config: &ReceiverConfig) -> Result<(), String> {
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
            app.manage(library::LibraryState::new(
                app.path().app_data_dir()?.join("studio-library.json"),
            ));
            app.manage(receiving::ReceiveState::new(
                app.path().app_data_dir()?.join("receive-jobs.json"),
            ));
            app.manage(pairing_qr::PairingQrState::new());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            discover_devices,
            discover_trusted_devices,
            resolve_manual_device,
            pair_device,
            load_library,
            load_thumbnail,
            list_collection_phone_video_ids,
            pairing_qr::get_pairing_qr_session,
            pairing_qr::refresh_pairing_qr_session,
            receiving::load_send_queue,
            receiving::list_receive_jobs,
            receiving::start_receive,
            receiving::stop_receive,
            receiving::clear_completed_receive_jobs,
            library::get_studio_library,
            library::set_studio_workspace,
            library::create_studio_collection,
            library::import_existing_collection,
            library::select_studio_collection,
            library::remove_studio_collection,
            library::get_studio_collection,
            library::generate_video_thumbnail,
            library::set_receive_folder,
            library::create_studio_folder,
            library::delete_studio_folder,
            library::move_studio_file,
            library::move_studio_files,
            library::move_local_videos_to_collection,
            library::reveal_studio_path,
            library::prepare_studio_preview
        ])
        .run(tauri::generate_context!())
        .expect("error while running LeapCam Studio");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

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

    #[test]
    fn preferred_address_rejects_link_local_ipv6() {
        let addresses = [IpAddr::V6("fe80::1".parse::<Ipv6Addr>().unwrap())];
        assert_eq!(preferred_address(addresses), None);
    }

    #[test]
    fn normalize_base_url_keeps_only_http_origin() {
        assert_eq!(
            normalize_base_url("http://192.168.1.9:52000/path?value=1").unwrap(),
            "http://192.168.1.9:52000"
        );
        assert!(normalize_base_url("https://192.168.1.9:52000").is_err());
    }

    #[test]
    fn safe_file_name_rejects_path_components() {
        assert_eq!(safe_file_name("SportCamera.mov").unwrap(), "SportCamera.mov");
        assert!(safe_file_name("../SportCamera.mov").is_err());
        assert!(safe_file_name("folder/SportCamera.mov").is_err());
    }
}
