//! 连接管理服务

use std::sync::Arc;
use std::time::Duration;
use tracing::{info, warn};

use crate::models::RejectHistory;
use crate::services::app_state::AppState;
use shared::{ConnectionErrorCode, ServerMessage};

/// 连接请求超时时间 (秒)
const CONNECTION_TIMEOUT_SECONDS: u64 = 30;
/// 冷却期时间 (分钟)
const COOLDOWN_MINUTES: u64 = 1;
/// 永久拒绝阈值
const PERMANENT_REJECT_THRESHOLD: u32 = 3;
/// 有效 ID 范围
const MIN_CLIENT_ID: u32 = 100000;
const MAX_CLIENT_ID: u32 = 999999;

/// 处理连接请求
pub async fn handle_request_connection(
    state: Arc<AppState>,
    requester_id: u32,
    target_id: u32,
) {
    // 验证目标 ID 范围
    if target_id < MIN_CLIENT_ID || target_id > MAX_CLIENT_ID {
        send_error(&state, requester_id, ConnectionErrorCode::InvalidId);
        return;
    }

    // 检查目标是否存在
    let target_info = match state.clients.get(&target_id) {
        Some(info) => (info.ip_address.clone(), info.sender.clone()),
        None => {
            info!("[{}] Connection request failed: Target {} not found", requester_id, target_id);
            send_error(&state, requester_id, ConnectionErrorCode::TargetNotFound);
            return;
        }
    };

    // 检查是否已有待处理请求
    if state.has_pending_request(requester_id) {
        info!("[{}] Connection request rejected: Already has pending request", requester_id);
        send_error(&state, requester_id, ConnectionErrorCode::DuplicateRequest);
        return;
    }

    // 检查冷却期和永久拒绝
    let reject_key = (requester_id, target_id);
    if let Some(history) = state.reject_history.get(&reject_key) {
        if history.reject_count >= PERMANENT_REJECT_THRESHOLD {
            info!(
                "[{}] Connection permanently rejected by {}: {} times",
                requester_id, target_id, history.reject_count
            );
            send_error(&state, requester_id, ConnectionErrorCode::PermanentReject);
            return;
        }

        if history.is_in_cooldown(COOLDOWN_MINUTES) {
            info!(
                "[{}] Connection in cooldown for {}", 
                requester_id, target_id
            );
            send_error(&state, requester_id, ConnectionErrorCode::InCooldown);
            return;
        }
    }

    // 获取请求者信息
    let requester_ip = match state.clients.get(&requester_id) {
        Some(info) => info.ip_address.clone(),
        None => return,
    };

    info!("[{}] Connection request -> {}", requester_id, target_id);

    // 创建取消通道
    let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
    state.pending_requests.insert((requester_id, target_id), cancel_tx);

    // 发送连接请求给目标
    let request_msg = ServerMessage::ConnectionRequest {
        requester_id,
        requester_ip: requester_ip.clone(),
    };
    
    if let Ok(json) = serde_json::to_string(&request_msg) {
        let _ = target_info.1.send(json);
    }

    // 启动超时处理
    let state_clone = state.clone();
    tokio::spawn(async move {
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(CONNECTION_TIMEOUT_SECONDS)) => {
                // 超时处理
                if state_clone.pending_requests.remove(&(requester_id, target_id)).is_some() {
                    info!("[{}] Connection request timeout -> {}", requester_id, target_id);
                    
                    // 向请求方发送拒绝消息
                    let reject_msg = ServerMessage::ConnectionRejected { rejecter_id: target_id };
                    if let Ok(json) = serde_json::to_string(&reject_msg) {
                        state_clone.send_to_client(requester_id, &json);
                    }
                    
                    // 向被请求方发送超时消息
                    let timeout_msg = ServerMessage::ConnectionTimeout { requester_id };
                    if let Ok(json) = serde_json::to_string(&timeout_msg) {
                        state_clone.send_to_client(target_id, &json);
                    }
                }
            }
            _ = cancel_rx => {
                // 请求被正常处理 (接受、拒绝或取消)
                info!("[{}] Connection request handled -> {}", requester_id, target_id);
            }
        }
    });
}

/// 处理接受连接
pub fn handle_accept_connection(
    state: &AppState,
    accepter_id: u32,
    requester_id: u32,
) {
    // 取消超时定时器
    if let Some((_, cancel_tx)) = state.pending_requests.remove(&(requester_id, accepter_id)) {
        let _ = cancel_tx.send(());
    }

    // 获取双方信息
    let requester_ip = match state.clients.get(&requester_id) {
        Some(info) => info.ip_address.clone(),
        None => return,
    };
    
    let accepter_ip = match state.clients.get(&accepter_id) {
        Some(info) => info.ip_address.clone(),
        None => return,
    };

    info!("[{}] Connection accepted <-> {}", requester_id, accepter_id);

    // 建立连接关系
    state.add_connection(requester_id, accepter_id);

    // 通知双方连接已建立
    let msg_to_requester = ServerMessage::ConnectionEstablished {
        peer_id: accepter_id,
        peer_ip: accepter_ip,
    };
    let msg_to_accepter = ServerMessage::ConnectionEstablished {
        peer_id: requester_id,
        peer_ip: requester_ip,
    };

    if let Ok(json) = serde_json::to_string(&msg_to_requester) {
        state.send_to_client(requester_id, &json);
    }
    if let Ok(json) = serde_json::to_string(&msg_to_accepter) {
        state.send_to_client(accepter_id, &json);
    }
}

/// 处理拒绝连接
pub fn handle_reject_connection(
    state: &AppState,
    rejecter_id: u32,
    requester_id: u32,
) {
    // 取消超时定时器
    if let Some((_, cancel_tx)) = state.pending_requests.remove(&(requester_id, rejecter_id)) {
        let _ = cancel_tx.send(());
    }

    info!("[{}] Connection rejected <- {}", requester_id, rejecter_id);

    // 更新拒绝历史
    let reject_key = (requester_id, rejecter_id);
    state.reject_history
        .entry(reject_key)
        .and_modify(|h| h.increment())
        .or_insert_with(RejectHistory::new);

    // 通知请求者被拒绝
    let msg = ServerMessage::ConnectionRejected { rejecter_id };
    if let Ok(json) = serde_json::to_string(&msg) {
        state.send_to_client(requester_id, &json);
    }
}

/// 处理取消连接
pub fn handle_cancel_connection(
    state: &AppState,
    requester_id: u32,
    target_id: u32,
) {
    // 取消超时定时器
    if let Some((_, cancel_tx)) = state.pending_requests.remove(&(requester_id, target_id)) {
        let _ = cancel_tx.send(());
    }

    info!("[{}] Connection cancelled -x-> {}", requester_id, target_id);

    // 通知双方
    let msg = ServerMessage::ConnectionCancelled { other_id: requester_id };
    if let Ok(json) = serde_json::to_string(&msg) {
        state.send_to_client(target_id, &json);
    }
    
    let msg = ServerMessage::ConnectionCancelled { other_id: target_id };
    if let Ok(json) = serde_json::to_string(&msg) {
        state.send_to_client(requester_id, &json);
    }
}

/// 处理断开连接
pub fn handle_disconnect_peer(
    state: &AppState,
    requester_id: u32,
    peer_id: u32,
) {
    // 检查连接是否存在
    let is_connected = state.connections
        .get(&requester_id)
        .map(|c| c.contains(&peer_id))
        .unwrap_or(false);

    if !is_connected {
        warn!(
            "[{}] Disconnect attempt for non-existent connection -/-> {}", 
            requester_id, peer_id
        );
        return;
    }

    // 获取请求者 IP
    let requester_ip = match state.clients.get(&requester_id) {
        Some(info) => info.ip_address.clone(),
        None => return,
    };

    info!("[{}] Connection disconnected -/-> {}", requester_id, peer_id);

    // 移除连接关系
    state.remove_connection(requester_id, peer_id);

    // 通知对方
    let msg = ServerMessage::PeerDisconnected {
        peer_id: requester_id,
        peer_ip: requester_ip,
    };
    if let Ok(json) = serde_json::to_string(&msg) {
        state.send_to_client(peer_id, &json);
    }
}

/// 发送错误消息
fn send_error(state: &AppState, client_id: u32, error_code: ConnectionErrorCode) {
    let msg = ServerMessage::ConnectionFailed { error_code };
    if let Ok(json) = serde_json::to_string(&msg) {
        state.send_to_client(client_id, &json);
    }
}

