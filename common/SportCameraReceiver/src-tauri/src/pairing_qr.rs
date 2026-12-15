use crate::{
    computer_name, library, normalize_base_url, receiving, save_config, DiscoveredDevice, ReceiverState,
};
use axum::{
    extract::State as AxumState,
    http::StatusCode,
    routing::post,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    net::{IpAddr, SocketAddr, UdpSocket},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Mutex;
use uuid::Uuid;

const CODE_TTL_SECS: u64 = 5 * 60;

#[derive(Clone)]
struct ActiveCode {
    code: String,
    expires_at_ms: u64,
    used: bool,
}

struct ServerHandle {
    port: u16,
}

pub struct PairingQrState {
    active_code: Arc<Mutex<Option<ActiveCode>>>,
    server: Mutex<Option<ServerHandle>>,
}

impl PairingQrState {
    pub fn new() -> Self {
        Self {
            active_code: Arc::new(Mutex::new(None)),
            server: Mutex::new(None),
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingQrSession {
    pub schema: String,
    pub endpoint: String,
    pub code: String,
    pub lan_ip: String,
    pub port: u16,
    pub receiver_id: String,
    pub receiver_name: String,
    pub platform: String,
    pub expires_at_ms: u64,
    pub payload_json: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct QrPayload {
    schema: String,
    endpoint: String,
    code: String,
    receiver_id: String,
    receiver_name: String,
    platform: String,
    expires_at_ms: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HandshakeRequest {
    code: String,
    phone_device_id: String,
    phone_name: String,
    phone_platform: String,
    phone_base_url: String,
    token: String,
    queue_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HandshakeResponse {
    accepted: bool,
    receiver_id: String,
    receiver_name: String,
    collection_name: Option<String>,
    folder_rel_path: Option<String>,
    auto_started: bool,
    message: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct QrConnectedEvent {
    device: DiscoveredDevice,
    queue_id: Option<String>,
    auto_started: bool,
    collection_name: Option<String>,
    folder_rel_path: Option<String>,
}

#[derive(Clone)]
struct HttpContext {
    app: AppHandle,
    active_code: Arc<Mutex<Option<ActiveCode>>>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis() as u64
}

fn generate_code() -> String {
    let raw = Uuid::new_v4().as_u128();
    format!("{:06}", (raw % 900_000) + 100_000)
}

/// 通过向外部保留地址建立无包 UDP 路由探测，获取本机局域网出口 IPv4。
fn detect_lan_ipv4() -> String {
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        for probe in ["192.0.2.1:80", "10.255.255.1:80", "8.8.8.8:80"] {
            if socket.connect(probe).is_ok() {
                if let Ok(local) = socket.local_addr() {
                    if let IpAddr::V4(v4) = local.ip() {
                        if !v4.is_loopback() && !v4.is_unspecified() {
                            return v4.to_string();
                        }
                    }
                }
            }
        }
    }
    "127.0.0.1".into()
}

fn verify_and_consume_code(slot: &mut Option<ActiveCode>, submitted: &str, now: u64) -> Result<(), &'static str> {
    let Some(entry) = slot.as_mut() else {
        return Err("电脑配对码尚未生成，请刷新二维码");
    };
    if entry.used {
        return Err("此二维码已被使用，请在电脑端刷新二维码");
    }
    if now > entry.expires_at_ms {
        return Err("二维码已过期，请在电脑端刷新二维码");
    }
    if entry.code != submitted.trim() {
        return Err("配对码不匹配，请扫描电脑端最新二维码");
    }
    entry.used = true;
    Ok(())
}

async fn ensure_server_port(app: &AppHandle, state: &PairingQrState) -> Result<u16, String> {
    let mut guard = state.server.lock().await;
    if let Some(handle) = guard.as_ref() {
        return Ok(handle.port);
    }
    let listener = tokio::net::TcpListener::bind("0.0.0.0:0")
        .await
        .map_err(|error| format!("无法启动本机扫码握手端口：{error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    let ctx = HttpContext {
        app: app.clone(),
        active_code: state.active_code.clone(),
    };
    let router = Router::new()
        .route("/api/v2/desktop/handshake", post(handle_handshake))
        .with_state(ctx);
    tauri::async_runtime::spawn(async move {
        let _ = axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });
    *guard = Some(ServerHandle { port });
    Ok(port)
}

async fn build_session(
    app: &AppHandle,
    state: &PairingQrState,
    receiver: &ReceiverState,
    force_rotate: bool,
) -> Result<PairingQrSession, String> {
    let port = ensure_server_port(app, state).await?;
    let lan_ip = detect_lan_ipv4();
    let now = now_ms();
    let code_entry = {
        let mut guard = state.active_code.lock().await;
        let need_new = force_rotate
            || guard
                .as_ref()
                .map(|c| c.used || now + 15_000 >= c.expires_at_ms)
                .unwrap_or(true);
        if need_new {
            let next = ActiveCode {
                code: generate_code(),
                expires_at_ms: now + CODE_TTL_SECS * 1000,
                used: false,
            };
            *guard = Some(next.clone());
            next
        } else {
            guard.clone().unwrap()
        }
    };
    let receiver_id = receiver.config.lock().await.receiver_id.clone();
    let receiver_name = computer_name();
    let platform = std::env::consts::OS.to_string();
    let endpoint = format!("http://{lan_ip}:{port}/api/v2/desktop/handshake");
    let payload = QrPayload {
        schema: "leapcam-pair-v2".into(),
        endpoint: endpoint.clone(),
        code: code_entry.code.clone(),
        receiver_id: receiver_id.clone(),
        receiver_name: receiver_name.clone(),
        platform: platform.clone(),
        expires_at_ms: code_entry.expires_at_ms,
    };
    let payload_json = serde_json::to_string(&payload).map_err(|error| error.to_string())?;
    Ok(PairingQrSession {
        schema: payload.schema,
        endpoint,
        code: code_entry.code,
        lan_ip,
        port,
        receiver_id,
        receiver_name,
        platform,
        expires_at_ms: code_entry.expires_at_ms,
        payload_json,
    })
}

async fn handle_handshake(
    AxumState(ctx): AxumState<HttpContext>,
    Json(req): Json<HandshakeRequest>,
) -> (StatusCode, Json<HandshakeResponse>) {
    let receiver_state = ctx.app.state::<ReceiverState>();
    let receiver_id = receiver_state.config.lock().await.receiver_id.clone();
    let receiver_name = computer_name();

    let reject = |status: StatusCode, msg: &str| {
        (
            status,
            Json(HandshakeResponse {
                accepted: false,
                receiver_id: receiver_id.clone(),
                receiver_name: receiver_name.clone(),
                collection_name: None,
                folder_rel_path: None,
                auto_started: false,
                message: msg.into(),
            }),
        )
    };

    if req.phone_device_id.trim().is_empty() || req.token.trim().len() < 16 {
        return reject(StatusCode::BAD_REQUEST, "手机身份或访问令牌无效");
    }
    let phone_base_url = match normalize_base_url(&req.phone_base_url) {
        Ok(url) => url,
        Err(msg) => return reject(StatusCode::BAD_REQUEST, &msg),
    };

    {
        let mut guard = ctx.active_code.lock().await;
        if let Err(msg) = verify_and_consume_code(&mut guard, &req.code, now_ms()) {
            return reject(StatusCode::FORBIDDEN, msg);
        }
    }

    // 持久化手机签发的可信令牌（与旧配对共用 receiver.json）。
    {
        let mut config = receiver_state.config.lock().await;
        config
            .tokens
            .insert(req.phone_device_id.clone(), req.token.clone());
        if let Err(error) = save_config(&receiver_state.config_path, &config).await {
            return reject(StatusCode::INTERNAL_SERVER_ERROR, &format!("保存配对凭据失败：{error}"));
        }
    }

    let device = DiscoveredDevice {
        service_name: if req.phone_name.trim().is_empty() {
            "iPhone".into()
        } else {
            req.phone_name.trim().to_string()
        },
        device_id: req.phone_device_id,
        platform: if req.phone_platform.trim().is_empty() {
            "ios".into()
        } else {
            req.phone_platform
        },
        base_url: phone_base_url,
    };

    let library_state = ctx.app.state::<library::LibraryState>();
    let target_opt = library::active_collection_target(&library_state)
        .await
        .ok()
        .flatten();
    let collection_name = target_opt.as_ref().map(|(c, _)| c.name.clone());
    let folder_rel_path = target_opt.as_ref().map(|(_, f)| f.clone());

    let mut auto_started = false;
    if let (Some(queue_id), Some((col, rel))) = (req.queue_id.as_ref(), target_opt.as_ref()) {
        if !queue_id.trim().is_empty() {
            let receive_state = ctx.app.state::<receiving::ReceiveState>();
            if receiving::start_receive_internal(
                ctx.app.clone(),
                &receive_state,
                &receiver_state,
                &library_state,
                device.clone(),
                col.id.clone(),
                Some(rel.clone()),
                Some(queue_id.clone()),
                Vec::new(),
                None,
            )
            .await
            .is_ok()
            {
                auto_started = true;
            }
        }
    }

    let _ = ctx.app.emit(
        "qr-phone-connected",
        QrConnectedEvent {
            device,
            queue_id: req.queue_id,
            auto_started,
            collection_name: collection_name.clone(),
            folder_rel_path: folder_rel_path.clone(),
        },
    );

    (
        StatusCode::OK,
        Json(HandshakeResponse {
            accepted: true,
            receiver_id,
            receiver_name,
            collection_name,
            folder_rel_path,
            auto_started,
            message: if auto_started {
                "配对成功，电脑已开始自动接收"
            } else {
                "配对成功，电脑已连接手机"
            }
            .into(),
        }),
    )
}

#[tauri::command]
pub async fn get_pairing_qr_session(
    app: AppHandle,
    state: State<'_, PairingQrState>,
    receiver: State<'_, ReceiverState>,
) -> Result<PairingQrSession, String> {
    build_session(&app, &state, &receiver, false).await
}

#[tauri::command]
pub async fn refresh_pairing_qr_session(
    app: AppHandle,
    state: State<'_, PairingQrState>,
    receiver: State<'_, ReceiverState>,
) -> Result<PairingQrSession, String> {
    build_session(&app, &state, &receiver, true).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_code_is_single_use_and_expires() {
        let mut slot = Some(ActiveCode {
            code: "123456".into(),
            expires_at_ms: 10_000,
            used: false,
        });
        assert!(verify_and_consume_code(&mut slot, "999999", 5_000).is_err());
        assert!(verify_and_consume_code(&mut slot, "123456", 10_001).is_err());
        assert!(verify_and_consume_code(&mut slot, "123456", 5_000).is_ok());
        // 第二次重放必须拒绝。
        assert!(verify_and_consume_code(&mut slot, "123456", 5_001).is_err());
    }
}
