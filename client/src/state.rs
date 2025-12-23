//! 应用状态管理

use tokio::sync::{mpsc, RwLock};
use shared::ClientMessage;

/// 连接信息
#[derive(Debug, Clone, serde::Serialize)]
pub struct ConnectionInfo {
    pub peer_id: u32,
    pub peer_ip: String,
    pub status: String,
    pub connected_time: String,
}

/// 客户端状态
#[derive(Debug, Clone, serde::Serialize)]
pub struct ClientState {
    /// 是否已连接到服务器
    pub connected: bool,
    /// 客户端 ID
    pub client_id: Option<u32>,
    /// 本机校园网 IP
    pub my_ip: Option<String>,
    /// 已建立的连接列表
    pub connections: Vec<ConnectionInfo>,
    /// 连接模式: "manual", "auto_accept", "auto_reject"
    pub connection_mode: String,
}

impl Default for ClientState {
    fn default() -> Self {
        Self {
            connected: false,
            client_id: None,
            my_ip: None,
            connections: Vec::new(),
            connection_mode: "manual".to_string(),
        }
    }
}

/// 应用状态
pub struct AppState {
    /// 客户端状态
    pub state: RwLock<ClientState>,
    /// 消息发送通道
    pub message_tx: RwLock<Option<mpsc::UnboundedSender<ClientMessage>>>,
    /// 客户端 UUID
    pub uuid: String,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            state: RwLock::new(ClientState::default()),
            message_tx: RwLock::new(None),
            uuid: uuid::Uuid::new_v4().to_string(),
        }
    }

    /// 获取当前状态
    pub async fn get_state(&self) -> ClientState {
        self.state.read().await.clone()
    }

    /// 设置连接状态
    pub async fn set_connected(&self, connected: bool, client_id: Option<u32>) {
        let mut state = self.state.write().await;
        state.connected = connected;
        state.client_id = client_id;
    }

    /// 设置本机 IP
    pub async fn set_my_ip(&self, ip: String) {
        let mut state = self.state.write().await;
        state.my_ip = Some(ip);
    }

    /// 添加连接
    pub async fn add_connection(&self, peer_id: u32, peer_ip: String) {
        let mut state = self.state.write().await;
        
        // 检查是否已存在
        if state.connections.iter().any(|c| c.peer_id == peer_id) {
            return;
        }

        state.connections.push(ConnectionInfo {
            peer_id,
            peer_ip,
            status: "connecting".to_string(),
            connected_time: chrono_now(),
        });
    }

    /// 更新连接状态
    pub async fn update_connection_status(&self, peer_id: u32, status: &str) {
        let mut state = self.state.write().await;
        if let Some(conn) = state.connections.iter_mut().find(|c| c.peer_id == peer_id) {
            conn.status = status.to_string();
        }
    }

    /// 移除连接
    pub async fn remove_connection(&self, peer_id: u32) {
        let mut state = self.state.write().await;
        state.connections.retain(|c| c.peer_id != peer_id);
    }

    /// 发送消息到服务器
    pub async fn send_message(&self, msg: ClientMessage) -> Result<(), String> {
        let tx = self.message_tx.read().await;
        if let Some(ref sender) = *tx {
            sender.send(msg).map_err(|e| e.to_string())
        } else {
            Err("Not connected".to_string())
        }
    }

    /// 设置消息发送通道
    pub async fn set_message_sender(&self, tx: Option<mpsc::UnboundedSender<ClientMessage>>) {
        let mut sender = self.message_tx.write().await;
        *sender = tx;
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

/// 获取当前时间字符串
fn chrono_now() -> String {
    use std::time::SystemTime;
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let hours = (secs / 3600) % 24;
    let mins = (secs / 60) % 60;
    let secs = secs % 60;
    format!("{:02}:{:02}:{:02}", hours, mins, secs)
}

