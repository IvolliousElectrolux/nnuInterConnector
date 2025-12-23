//! HTTP 处理器

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use std::sync::Arc;
use tracing::info;

use crate::services::app_state::AppState;

/// HTTP 注册端点
/// 
/// 客户端首先通过 HTTP POST 注册, 提供 UUID 和 IP 地址
/// 然后通过 WebSocket 连接完成实际注册
pub async fn register(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let uuid = headers
        .get("X-Client-UUID")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    
    let ip = headers
        .get("X-Client-IP")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if uuid.is_empty() || ip.is_empty() {
        return StatusCode::BAD_REQUEST;
    }

    info!("HTTP registration: UUID={}, IP={}", uuid, ip);
    
    // 存储待处理的注册信息
    state.add_pending_registration(uuid.to_string(), ip.to_string());

    StatusCode::OK
}

