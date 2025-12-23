//! WebSocket 客户端

use futures_util::{SinkExt, StreamExt};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{error, info, warn};

use crate::services::{firewall, route};
use crate::state::AppState;
use shared::{get_gateway_for_ip, is_same_subnet, ClientMessage, ServerMessage};

/// 服务器配置
#[derive(Clone)]
pub struct ServerConfig {
    pub ip: String,
    pub port: u16,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            ip: "127.0.0.1".to_string(),
            port: 8080,
        }
    }
}

/// 连接到服务器
pub async fn connect(
    app: AppHandle,
    config: ServerConfig,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    
    // 获取本机 IP (优先校园网 IP, 否则使用任意 IP)
    let my_ip = crate::services::network::get_campus_network_ip()
        .or_else(|| crate::services::network::get_any_ip())
        .unwrap_or_else(|| "127.0.0.1".to_string());
    
    info!("My IP: {}", my_ip);
    state.set_my_ip(my_ip.clone()).await;

    // 如果在同网段, 需要添加到服务器的路由
    if is_same_subnet(&my_ip, &config.ip) {
        if let Some(gateway) = get_gateway_for_ip(&my_ip) {
            let _ = route::add_route(&config.ip, &gateway).await;
        }
    }

    // 构建 WebSocket URL
    let ws_url = format!("ws://{}:{}/ws", config.ip, config.port);
    info!("Connecting to {}", ws_url);

    // 连接 WebSocket (直接使用字符串)
    let (ws_stream, response) = connect_async(ws_url.as_str())
        .await
        .map_err(|e| format!("WebSocket 连接失败: {}", e))?;
    
    info!("WebSocket connected, response status: {}", response.status());

    let (mut write, mut read) = ws_stream.split();

    // 创建消息发送通道
    let (tx, mut rx) = mpsc::unbounded_channel::<ClientMessage>();
    state.set_message_sender(Some(tx.clone())).await;

    // 发送注册消息
    let register_msg = ClientMessage::Register {
        uuid: state.uuid.clone(),
        ip: my_ip.clone(),
    };
    let json = serde_json::to_string(&register_msg).map_err(|e| e.to_string())?;
    write.send(Message::Text(json)).await.map_err(|e| e.to_string())?;

    // 启动心跳任务
    let tx_heartbeat = tx.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
        loop {
            interval.tick().await;
            if tx_heartbeat.send(ClientMessage::Heartbeat).is_err() {
                break;
            }
        }
    });

    // 启动发送任务
    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if let Ok(json) = serde_json::to_string(&msg) {
                if write.send(Message::Text(json)).await.is_err() {
                    break;
                }
            }
        }
    });

    // 启动接收任务
    let app_clone = app.clone();
    tokio::spawn(async move {
        while let Some(result) = read.next().await {
            match result {
                Ok(Message::Text(text)) => {
                    if let Err(e) = handle_server_message(&app_clone, &text).await {
                        error!("Failed to handle message: {}", e);
                    }
                }
                Ok(Message::Close(_)) => {
                    info!("Server closed connection");
                    break;
                }
                Err(e) => {
                    error!("WebSocket error: {}", e);
                    break;
                }
                _ => {}
            }
        }

        // 清理状态
        let state = app_clone.state::<AppState>();
        state.set_connected(false, None).await;
        state.set_message_sender(None).await;
        
        // 通知前端断开连接
        let _ = app_clone.emit("server-disconnected", ());
    });

    info!("WebSocket connection established");
    Ok(())
}

/// 处理服务器消息
async fn handle_server_message(app: &AppHandle, text: &str) -> Result<(), String> {
    let msg: ServerMessage = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let state = app.state::<AppState>();

    match msg {
        ServerMessage::RegistrationSuccess { client_id } => {
            info!("Registered with ID: {}", client_id);
            state.set_connected(true, Some(client_id)).await;
            app.emit("registration-success", client_id).map_err(|e| e.to_string())?;
        }

        ServerMessage::ConnectionRequest { requester_id, requester_ip } => {
            info!("Connection request from {} ({})", requester_id, requester_ip);
            app.emit("connection-request", serde_json::json!({
                "requesterId": requester_id,
                "requesterIp": requester_ip,
            })).map_err(|e| e.to_string())?;
        }

        ServerMessage::ConnectionEstablished { peer_id, peer_ip } => {
            info!("Connection established with {} ({})", peer_id, peer_ip);
            
            // 添加连接记录
            state.add_connection(peer_id, peer_ip.clone()).await;
            
            // 配置防火墙和路由
            let app_clone = app.clone();
            let peer_ip_clone = peer_ip.clone();
            tokio::spawn(async move {
                let success = setup_peer_connection(&app_clone, peer_id, &peer_ip_clone).await;
                let state = app_clone.state::<AppState>();
                let status = if success { "connected" } else { "failed" };
                state.update_connection_status(peer_id, status).await;
                let _ = app_clone.emit("connection-status-changed", serde_json::json!({
                    "peerId": peer_id,
                    "status": status,
                }));
            });

            app.emit("connection-established", serde_json::json!({
                "peerId": peer_id,
                "peerIp": peer_ip,
            })).map_err(|e| e.to_string())?;
        }

        ServerMessage::ConnectionRejected { rejecter_id } => {
            info!("Connection rejected by {}", rejecter_id);
            app.emit("connection-rejected", rejecter_id).map_err(|e| e.to_string())?;
        }

        ServerMessage::ConnectionFailed { error_code } => {
            warn!("Connection failed: {:?}", error_code);
            app.emit("connection-failed", error_code as u8).map_err(|e| e.to_string())?;
        }

        ServerMessage::ConnectionTimeout { requester_id } => {
            info!("Connection request from {} timed out", requester_id);
            app.emit("connection-timeout", requester_id).map_err(|e| e.to_string())?;
        }

        ServerMessage::ConnectionCancelled { other_id } => {
            info!("Connection with {} cancelled", other_id);
            app.emit("connection-cancelled", other_id).map_err(|e| e.to_string())?;
        }

        ServerMessage::PeerDisconnected { peer_id, peer_ip } => {
            info!("Peer {} ({}) disconnected", peer_id, peer_ip);
            
            // 清理连接配置
            cleanup_peer_connection(app, peer_id, &peer_ip).await;
            
            // 移除连接记录
            state.remove_connection(peer_id).await;
            
            app.emit("peer-disconnected", serde_json::json!({
                "peerId": peer_id,
                "peerIp": peer_ip,
            })).map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}

/// 配置对等连接 (防火墙 + 路由)
async fn setup_peer_connection(app: &AppHandle, _peer_id: u32, peer_ip: &str) -> bool {
    let state = app.state::<AppState>();
    let client_state = state.get_state().await;
    let my_ip = client_state.my_ip.unwrap_or_default();

    // 本地回环地址不需要配置
    if peer_ip.starts_with("127.") || peer_ip == my_ip {
        info!("Local connection, skipping firewall/route setup");
        return true;
    }

    // 添加防火墙规则 (失败只警告, 不阻止连接)
    if let Err(e) = firewall::add_firewall_rule(peer_ip).await {
        warn!("Failed to add firewall rule (may need admin): {}", e);
        // 继续尝试, 不返回 false
    }

    // 如果同网段, 添加路由
    if is_same_subnet(&my_ip, peer_ip) {
        if let Some(gateway) = get_gateway_for_ip(&my_ip) {
            if let Err(e) = route::add_route(peer_ip, &gateway).await {
                warn!("Failed to add route (may need admin): {}", e);
                // 继续, 不返回 false
            }
        }
    }

    true
}

/// 清理对等连接配置
async fn cleanup_peer_connection(_app: &AppHandle, _peer_id: u32, peer_ip: &str) {
    // 移除防火墙规则
    let _ = firewall::remove_firewall_rule(peer_ip).await;
    
    // 移除路由
    let _ = route::remove_route(peer_ip).await;
}

