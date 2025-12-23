//! NNU InterConnector Client
//! 
//! Tauri 桌面客户端

pub mod commands;
pub mod services;
pub mod state;
pub mod websocket;

use tauri::Manager;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// 初始化日志
pub fn init_logging() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "client=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();
}

/// 运行应用
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_logging();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            // 初始化应用状态
            let app_state = state::AppState::new();
            app.manage(app_state);
            
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_campus_ip,
            commands::connect_to_server,
            commands::disconnect_from_server,
            commands::request_connection,
            commands::accept_connection,
            commands::reject_connection,
            commands::cancel_connection,
            commands::disconnect_peer,
            commands::get_state,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

