//! 服务器配置

use serde::Deserialize;
use std::fs;

/// 服务器配置
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct Config {
    /// 监听 IP 地址
    #[serde(default = "default_ip")]
    pub ip_address: String,
    /// 监听端口
    #[serde(default = "default_port")]
    pub port: u16,
    /// 心跳超时时间 (分钟)
    #[serde(default = "default_heartbeat_timeout")]
    pub heartbeat_timeout_minutes: u64,
    /// 连接请求超时时间 (秒)
    #[serde(default = "default_connection_timeout")]
    pub connection_timeout_seconds: u64,
    /// 冷却期时间 (分钟)
    #[serde(default = "default_cooldown")]
    pub cooldown_minutes: u64,
    /// 永久拒绝阈值
    #[serde(default = "default_reject_threshold")]
    pub permanent_reject_threshold: u32,
}

fn default_ip() -> String {
    "0.0.0.0".to_string()
}

fn default_port() -> u16 {
    8080
}

fn default_heartbeat_timeout() -> u64 {
    2
}

fn default_connection_timeout() -> u64 {
    30
}

fn default_cooldown() -> u64 {
    1
}

fn default_reject_threshold() -> u32 {
    3
}

impl Default for Config {
    fn default() -> Self {
        Self {
            ip_address: default_ip(),
            port: default_port(),
            heartbeat_timeout_minutes: default_heartbeat_timeout(),
            connection_timeout_seconds: default_connection_timeout(),
            cooldown_minutes: default_cooldown(),
            permanent_reject_threshold: default_reject_threshold(),
        }
    }
}

impl Config {
    /// 从配置文件加载配置
    pub fn load() -> anyhow::Result<Self> {
        let config_path = "config.json";
        
        if let Ok(content) = fs::read_to_string(config_path) {
            let config: Config = serde_json::from_str(&content)?;
            Ok(config)
        } else {
            // 使用默认配置
            Ok(Config::default())
        }
    }
}

