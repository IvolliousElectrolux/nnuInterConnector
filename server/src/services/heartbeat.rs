//! 心跳检测和客户端清理

use std::sync::Arc;
use std::time::Duration;
use tracing::{info, warn};

use crate::services::app_state::AppState;
use shared::ServerMessage;

/// 心跳超时时间 (分钟)
const HEARTBEAT_TIMEOUT_MINUTES: u64 = 2;
/// 清理检查间隔 (秒)
const CLEANUP_INTERVAL_SECONDS: u64 = 60;

/// 启动心跳清理任务
pub async fn start_cleanup_task(state: Arc<AppState>) {
    let mut interval = tokio::time::interval(Duration::from_secs(CLEANUP_INTERVAL_SECONDS));
    
    loop {
        interval.tick().await;
        cleanup_inactive_clients(&state).await;
    }
}

/// 清理不活跃的客户端
async fn cleanup_inactive_clients(state: &AppState) {
    let mut to_remove = Vec::new();
    
    // 收集需要清理的客户端
    for entry in state.clients.iter() {
        let id = *entry.key();
        let info = entry.value();
        
        if !info.is_alive(HEARTBEAT_TIMEOUT_MINUTES) {
            info!("[{}] Client heartbeat timeout, will be cleaned up", id);
            to_remove.push(id);
        }
    }
    
    // 清理客户端并通知连接的对方
    for id in to_remove {
        // 获取客户端信息
        let client_ip = state.clients.get(&id).map(|c| c.ip_address.clone());
        
        // 获取该客户端的所有连接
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
                    if state.send_to_client(peer_id, &json) {
                        info!("[{}] Notified peer {} about disconnection", id, peer_id);
                    }
                }
            }
            
            // 移除对方的连接记录
            if let Some(mut peer_conns) = state.connections.get_mut(&peer_id) {
                peer_conns.remove(&id);
            }
        }
        
        // 移除客户端
        if let Some(info) = state.remove_client(id) {
            warn!("[{}] Cleaned up inactive client, IP={}", id, info.ip_address);
        }
    }
}

