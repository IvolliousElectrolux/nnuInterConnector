//! 客户端信息模型

use std::time::Instant;
use tokio::sync::mpsc;

/// 客户端信息
#[derive(Debug)]
pub struct ClientInfo {
    /// 客户端 UUID
    pub uuid: String,
    /// IP 地址
    pub ip_address: String,
    /// 最后心跳时间
    pub last_heartbeat: Instant,
    /// 消息发送通道
    pub sender: mpsc::UnboundedSender<String>,
}

impl ClientInfo {
    pub fn new(uuid: String, ip_address: String, sender: mpsc::UnboundedSender<String>) -> Self {
        Self {
            uuid,
            ip_address,
            last_heartbeat: Instant::now(),
            sender,
        }
    }

    pub fn update_heartbeat(&mut self) {
        self.last_heartbeat = Instant::now();
    }

    pub fn is_alive(&self, timeout_minutes: u64) -> bool {
        self.last_heartbeat.elapsed().as_secs() < timeout_minutes * 60
    }
}

/// 拒绝历史记录
#[derive(Debug, Clone)]
pub struct RejectHistory {
    /// 拒绝次数
    pub reject_count: u32,
    /// 最后拒绝时间
    pub last_reject_time: Instant,
}

impl RejectHistory {
    pub fn new() -> Self {
        Self {
            reject_count: 1,
            last_reject_time: Instant::now(),
        }
    }

    pub fn increment(&mut self) {
        self.reject_count += 1;
        self.last_reject_time = Instant::now();
    }

    pub fn is_in_cooldown(&self, cooldown_minutes: u64) -> bool {
        self.last_reject_time.elapsed().as_secs() < cooldown_minutes * 60
    }
}

impl Default for RejectHistory {
    fn default() -> Self {
        Self::new()
    }
}

