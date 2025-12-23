//! WebSocket 处理器

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::IntoResponse,
};
use futures::{SinkExt, StreamExt};
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{error, info, warn};

use crate::models::ClientInfo;
use crate::services::{app_state::AppState, connection};
use shared::{ClientMessage, ServerMessage};

/// WebSocket 升级处理器
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

/// 处理 WebSocket 连接
async fn handle_socket(socket: WebSocket, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();
    
    // 创建消息发送通道
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    
    // 客户端 ID (注册后才有)
    let mut client_id: Option<u32> = None;

    // 启动发送任务
    let send_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if sender.send(Message::Text(msg)).await.is_err() {
                break;
            }
        }
    });

    // 处理接收的消息
    while let Some(result) = receiver.next().await {
        let msg = match result {
            Ok(Message::Text(text)) => text,
            Ok(Message::Close(_)) => {
                info!("Client {:?} sent close frame", client_id);
                break;
            }
            Ok(_) => continue,
            Err(e) => {
                error!("WebSocket error: {}", e);
                break;
            }
        };

        // 解析消息
        let client_msg: ClientMessage = match serde_json::from_str(&msg) {
            Ok(m) => m,
            Err(e) => {
                warn!("Failed to parse message: {}", e);
                continue;
            }
        };

        // 处理消息
        match client_msg {
            ClientMessage::Register { uuid, ip } => {
                if client_id.is_some() {
                    continue; // 已注册, 忽略
                }

                // 检查是否有待处理的 HTTP 注册
                let registered_ip = state.take_pending_registration(&uuid).unwrap_or(ip);

                // 检查是否已有相同 UUID 的客户端
                if let Some(existing_id) = state.get_client_id_by_uuid(&uuid) {
                    // 更新连接
                    if let Some(mut info) = state.clients.get_mut(&existing_id) {
                        info.sender = tx.clone();
                        info.update_heartbeat();
                    }
                    client_id = Some(existing_id);
                    
                    let msg = ServerMessage::RegistrationSuccess { client_id: existing_id };
                    if let Ok(json) = serde_json::to_string(&msg) {
                        let _ = tx.send(json);
                    }
                    
                    info!("[{}] Client reconnected, UUID={}", existing_id, uuid);
                    continue;
                }

                // 生成新 ID
                let new_id = match state.generate_unique_id().await {
                    Some(id) => id,
                    None => {
                        error!("Failed to generate unique ID");
                        break;
                    }
                };

                // 创建客户端信息
                let info = ClientInfo::new(uuid.clone(), registered_ip.clone(), tx.clone());
                state.add_client(new_id, info);
                client_id = Some(new_id);

                // 发送注册成功消息
                let msg = ServerMessage::RegistrationSuccess { client_id: new_id };
                if let Ok(json) = serde_json::to_string(&msg) {
                    let _ = tx.send(json);
                }

                info!("[{}] New client registered, UUID={}, IP={}", new_id, uuid, registered_ip);
            }

            ClientMessage::Heartbeat => {
                if let Some(id) = client_id {
                    if let Some(mut info) = state.clients.get_mut(&id) {
                        info.update_heartbeat();
                    }
                }
            }

            ClientMessage::RequestConnection { target_id } => {
                if let Some(id) = client_id {
                    connection::handle_request_connection(state.clone(), id, target_id).await;
                }
            }

            ClientMessage::AcceptConnection { requester_id } => {
                if let Some(id) = client_id {
                    connection::handle_accept_connection(&state, id, requester_id);
                }
            }

            ClientMessage::RejectConnection { requester_id } => {
                if let Some(id) = client_id {
                    connection::handle_reject_connection(&state, id, requester_id);
                }
            }

            ClientMessage::CancelConnection { target_id } => {
                if let Some(id) = client_id {
                    connection::handle_cancel_connection(&state, id, target_id);
                }
            }

            ClientMessage::DisconnectPeer { peer_id } => {
                if let Some(id) = client_id {
                    connection::handle_disconnect_peer(&state, id, peer_id);
                }
            }
        }
    }

    // 清理客户端
    if let Some(id) = client_id {
        // 获取客户端信息
        let client_ip = state.clients.get(&id).map(|c| c.ip_address.clone());
        
        // 获取所有连接
        let connected_peers: Vec<u32> = state
            .connections
            .get(&id)
            .map(|c| c.iter().cloned().collect())
            .unwrap_or_default();

        // 通知所有连接的对方
        for peer_id in connected_peers {
            if let Some(ref ip) = client_ip {
                let msg = ServerMessage::PeerDisconnected {
                    peer_id: id,
                    peer_ip: ip.clone(),
                };
                
                if let Ok(json) = serde_json::to_string(&msg) {
                    state.send_to_client(peer_id, &json);
                }
            }
            
            // 移除对方的连接记录
            if let Some(mut peer_conns) = state.connections.get_mut(&peer_id) {
                peer_conns.remove(&id);
            }
        }

        // 移除客户端
        if let Some(info) = state.remove_client(id) {
            info!("[{}] Client disconnected, IP={}", id, info.ip_address);
        }
    }

    // 等待发送任务结束
    send_task.abort();
}

