//! Tauri Commands
//! 
//! 前端可调用的命令

use tauri::{AppHandle, Manager, State};
use tracing::info;

use crate::services::{firewall, network, route};
use crate::state::{AppState, ClientState};
use crate::websocket::{self, ServerConfig};
use shared::ClientMessage;

/// 获取校园网 IP
#[tauri::command]
pub async fn get_campus_ip() -> Result<String, String> {
    network::get_campus_network_ip()
        .ok_or_else(|| "无法获取校园网 IP, 请确保在校园网环境内".to_string())
}

/// 连接到服务器
#[tauri::command]
pub async fn connect_to_server(
    app: AppHandle,
    server_ip: Option<String>,
    server_port: Option<u16>,
) -> Result<(), String> {
    let config = ServerConfig {
        ip: server_ip.unwrap_or_else(|| "127.0.0.1".to_string()),
        port: server_port.unwrap_or(8080),
    };

    info!("Connecting to server: {}:{}", config.ip, config.port);
    websocket::connect(app, config).await
}

/// 断开服务器连接
#[tauri::command]
pub async fn disconnect_from_server(state: State<'_, AppState>) -> Result<(), String> {
    // 清理消息发送通道
    state.set_message_sender(None).await;
    state.set_connected(false, None).await;
    Ok(())
}

/// 请求连接
#[tauri::command]
pub async fn request_connection(
    state: State<'_, AppState>,
    target_id: u32,
) -> Result<(), String> {
    info!("Requesting connection to {}", target_id);
    state.send_message(ClientMessage::RequestConnection { target_id }).await
}

/// 接受连接
#[tauri::command]
pub async fn accept_connection(
    state: State<'_, AppState>,
    requester_id: u32,
) -> Result<(), String> {
    info!("Accepting connection from {}", requester_id);
    state.send_message(ClientMessage::AcceptConnection { requester_id }).await
}

/// 拒绝连接
#[tauri::command]
pub async fn reject_connection(
    state: State<'_, AppState>,
    requester_id: u32,
) -> Result<(), String> {
    info!("Rejecting connection from {}", requester_id);
    state.send_message(ClientMessage::RejectConnection { requester_id }).await
}

/// 取消连接请求
#[tauri::command]
pub async fn cancel_connection(
    state: State<'_, AppState>,
    target_id: u32,
) -> Result<(), String> {
    info!("Cancelling connection to {}", target_id);
    state.send_message(ClientMessage::CancelConnection { target_id }).await
}

/// 断开与对方的连接
#[tauri::command]
pub async fn disconnect_peer(
    app: AppHandle,
    peer_id: u32,
) -> Result<(), String> {
    info!("Disconnecting peer {}", peer_id);
    
    let state = app.state::<AppState>();
    
    // 获取对方 IP
    let client_state = state.get_state().await;
    let peer_ip = client_state.connections
        .iter()
        .find(|c| c.peer_id == peer_id)
        .map(|c| c.peer_ip.clone());

    // 发送断开消息
    state.send_message(ClientMessage::DisconnectPeer { peer_id }).await?;

    // 清理本地配置
    if let Some(ip) = peer_ip {
        let _ = firewall::remove_firewall_rule(&ip).await;
        let _ = route::remove_route(&ip).await;
    }

    // 移除连接记录
    state.remove_connection(peer_id).await;

    Ok(())
}

/// 获取当前状态
#[tauri::command]
pub async fn get_state(state: State<'_, AppState>) -> Result<ClientState, String> {
    Ok(state.get_state().await)
}

