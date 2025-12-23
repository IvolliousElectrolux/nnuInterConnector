//! Shared message types for NNU InterConnector
//! 
//! 定义客户端和服务端之间的通信消息格式

use serde::{Deserialize, Serialize};

/// 客户端 -> 服务端 消息
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ClientMessage {
    /// 注册客户端
    Register { uuid: String, ip: String },
    /// 心跳
    Heartbeat,
    /// 请求连接
    RequestConnection { target_id: u32 },
    /// 接受连接
    AcceptConnection { requester_id: u32 },
    /// 拒绝连接
    RejectConnection { requester_id: u32 },
    /// 取消连接请求
    CancelConnection { target_id: u32 },
    /// 断开与对方的连接
    DisconnectPeer { peer_id: u32 },
}

/// 服务端 -> 客户端 消息
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ServerMessage {
    /// 注册成功
    RegistrationSuccess { client_id: u32 },
    /// 收到连接请求
    ConnectionRequest { requester_id: u32, requester_ip: String },
    /// 连接已建立
    ConnectionEstablished { peer_id: u32, peer_ip: String },
    /// 连接被拒绝
    ConnectionRejected { rejecter_id: u32 },
    /// 连接失败
    ConnectionFailed { error_code: ConnectionErrorCode },
    /// 连接超时
    ConnectionTimeout { requester_id: u32 },
    /// 连接被取消
    ConnectionCancelled { other_id: u32 },
    /// 对方断开连接
    PeerDisconnected { peer_id: u32, peer_ip: String },
}

/// 连接错误码
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "u8", try_from = "u8")]
pub enum ConnectionErrorCode {
    /// 目标不存在
    TargetNotFound = 1,
    /// 目标不在线
    TargetOffline = 2,
    /// 连接超时
    ConnectionTimeout = 3,
    /// 重复请求
    DuplicateRequest = 4,
    /// 永久拒绝
    PermanentReject = 5,
    /// 冷却期内
    InCooldown = 6,
    /// 无效 ID
    InvalidId = 7,
}

impl From<ConnectionErrorCode> for u8 {
    fn from(code: ConnectionErrorCode) -> Self {
        code as u8
    }
}

impl TryFrom<u8> for ConnectionErrorCode {
    type Error = &'static str;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::TargetNotFound),
            2 => Ok(Self::TargetOffline),
            3 => Ok(Self::ConnectionTimeout),
            4 => Ok(Self::DuplicateRequest),
            5 => Ok(Self::PermanentReject),
            6 => Ok(Self::InCooldown),
            7 => Ok(Self::InvalidId),
            _ => Err("Invalid error code"),
        }
    }
}

/// 校园网网段前缀
pub const CAMPUS_NETWORK_PREFIXES: &[&str] = &[
    "10.0.", "10.7.", "10.20.", "10.24.", "10.28.", "10.29.",
    "10.30.", "10.100.", "10.128.", "10.132.", "10.136.", "10.137.",
    "10.247.", "10.252.", "10.253.",
];

/// 检查 IP 是否为校园网 IP
pub fn is_campus_ip(ip: &str) -> bool {
    CAMPUS_NETWORK_PREFIXES.iter().any(|prefix| ip.starts_with(prefix))
}

/// 判断两个 IP 是否在同一网段
pub fn is_same_subnet(ip1: &str, ip2: &str) -> bool {
    let parts1: Vec<&str> = ip1.split('.').collect();
    let parts2: Vec<&str> = ip2.split('.').collect();
    
    if parts1.len() < 2 || parts2.len() < 2 {
        return false;
    }
    
    parts1[0] == parts2[0] && parts1[1] == parts2[1]
}

/// 根据 IP 获取网关地址
pub fn get_gateway_for_ip(ip: &str) -> Option<String> {
    for prefix in CAMPUS_NETWORK_PREFIXES {
        if ip.starts_with(prefix) {
            let parts: Vec<&str> = prefix.split('.').collect();
            if parts.len() >= 2 {
                return Some(format!("10.{}.0.1", parts[1]));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_campus_ip() {
        assert!(is_campus_ip("10.20.1.1"));
        assert!(is_campus_ip("10.0.100.50"));
        assert!(!is_campus_ip("192.168.1.1"));
        assert!(!is_campus_ip("10.1.1.1"));
    }

    #[test]
    fn test_is_same_subnet() {
        assert!(is_same_subnet("10.20.1.1", "10.20.2.2"));
        assert!(!is_same_subnet("10.20.1.1", "10.24.1.1"));
    }

    #[test]
    fn test_get_gateway() {
        assert_eq!(get_gateway_for_ip("10.20.1.1"), Some("10.20.0.1".to_string()));
        assert_eq!(get_gateway_for_ip("10.0.1.1"), Some("10.0.0.1".to_string()));
        assert_eq!(get_gateway_for_ip("192.168.1.1"), None);
    }
}

