//! 应用状态管理

use dashmap::DashMap;
use std::collections::HashSet;
use tokio::sync::RwLock;

use crate::models::{ClientInfo, RejectHistory};

/// 待处理的注册信息
#[derive(Debug, Clone)]
pub struct PendingRegistration {
    pub ip: String,
}

/// 应用状态
pub struct AppState {
    /// 客户端存储: client_id -> ClientInfo
    pub clients: DashMap<u32, ClientInfo>,
    /// UUID 到 ID 映射
    pub uuid_to_id: DashMap<String, u32>,
    /// 连接关系: client_id -> 已连接的 peer_ids
    pub connections: DashMap<u32, HashSet<u32>>,
    /// 待处理的连接请求: (requester_id, target_id) -> cancel_token
    pub pending_requests: DashMap<(u32, u32), tokio::sync::oneshot::Sender<()>>,
    /// 拒绝历史: (requester_id, target_id) -> RejectHistory
    pub reject_history: DashMap<(u32, u32), RejectHistory>,
    /// 待处理的 HTTP 注册: uuid -> PendingRegistration
    pub pending_registrations: DashMap<String, PendingRegistration>,
    /// ID 分配锁
    id_lock: RwLock<()>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            clients: DashMap::new(),
            uuid_to_id: DashMap::new(),
            connections: DashMap::new(),
            pending_requests: DashMap::new(),
            reject_history: DashMap::new(),
            pending_registrations: DashMap::new(),
            id_lock: RwLock::new(()),
        }
    }

    /// 生成唯一的客户端 ID (100000 - 999999)
    pub async fn generate_unique_id(&self) -> Option<u32> {
        let _guard = self.id_lock.read().await;
        
        use rand::Rng;
        let mut rng = rand::thread_rng();
        
        for _ in 0..100 {
            let id: u32 = rng.gen_range(100000..=999999);
            if !self.clients.contains_key(&id) {
                return Some(id);
            }
        }
        
        None
    }

    /// 添加客户端
    pub fn add_client(&self, id: u32, info: ClientInfo) {
        let uuid = info.uuid.clone();
        self.clients.insert(id, info);
        self.uuid_to_id.insert(uuid, id);
    }

    /// 移除客户端
    pub fn remove_client(&self, id: u32) -> Option<ClientInfo> {
        if let Some((_, info)) = self.clients.remove(&id) {
            self.uuid_to_id.remove(&info.uuid);
            self.connections.remove(&id);
            Some(info)
        } else {
            None
        }
    }

    /// 获取客户端 ID
    pub fn get_client_id_by_uuid(&self, uuid: &str) -> Option<u32> {
        self.uuid_to_id.get(uuid).map(|r| *r)
    }

    /// 检查客户端是否存在
    #[allow(dead_code)]
    pub fn client_exists(&self, id: u32) -> bool {
        self.clients.contains_key(&id)
    }

    /// 发送消息给客户端
    pub fn send_to_client(&self, id: u32, message: &str) -> bool {
        if let Some(client) = self.clients.get(&id) {
            client.sender.send(message.to_string()).is_ok()
        } else {
            false
        }
    }

    /// 添加连接关系
    pub fn add_connection(&self, id1: u32, id2: u32) {
        self.connections
            .entry(id1)
            .or_insert_with(HashSet::new)
            .insert(id2);
        self.connections
            .entry(id2)
            .or_insert_with(HashSet::new)
            .insert(id1);
    }

    /// 移除连接关系
    pub fn remove_connection(&self, id1: u32, id2: u32) {
        if let Some(mut conns) = self.connections.get_mut(&id1) {
            conns.remove(&id2);
        }
        if let Some(mut conns) = self.connections.get_mut(&id2) {
            conns.remove(&id1);
        }
    }

    /// 检查是否有待处理的请求
    pub fn has_pending_request(&self, requester_id: u32) -> bool {
        self.pending_requests
            .iter()
            .any(|entry| entry.key().0 == requester_id)
    }

    /// 添加待处理的注册
    pub fn add_pending_registration(&self, uuid: String, ip: String) {
        self.pending_registrations.insert(uuid, PendingRegistration { ip });
    }

    /// 获取并移除待处理的注册
    pub fn take_pending_registration(&self, uuid: &str) -> Option<String> {
        self.pending_registrations.remove(uuid).map(|(_, r)| r.ip)
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

