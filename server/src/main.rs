//! NNU InterConnector Server
//! 
//! 信令服务器, 用于辅助 P2P 连接发现和 IP 交换

mod config;
mod handlers;
mod models;
mod services;

use axum::{
    routing::{get, post},
    Router,
};
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::services::app_state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 初始化日志
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "server=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // 加载配置
    let config = config::Config::load()?;
    info!("Server config loaded: {:?}", config);

    // 创建应用状态
    let state = Arc::new(AppState::new());

    // 启动心跳清理任务
    let cleanup_state = state.clone();
    tokio::spawn(async move {
        services::heartbeat::start_cleanup_task(cleanup_state).await;
    });

    // CORS 配置
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    // 构建路由
    let app = Router::new()
        .route("/api/registration", post(handlers::http::register))
        .route("/ws", get(handlers::websocket::ws_handler))
        .layer(cors)
        .with_state(state);

    // 启动服务器
    let addr = format!("{}:{}", config.ip_address, config.port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    info!("Server listening on http://{}", addr);
    info!("WebSocket endpoint: ws://{}/ws", addr);

    axum::serve(listener, app).await?;

    Ok(())
}

