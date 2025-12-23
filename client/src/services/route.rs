//! 路由配置服务

use tracing::{info, error};

// CREATE_NO_WINDOW = 0x08000000
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// 添加路由
/// 
/// 强制路由绕过 AP 隔离
pub async fn add_route(destination_ip: &str, gateway: &str) -> Result<(), String> {
    let (success, output) = run_route_command(&[
        "add",
        destination_ip,
        "mask",
        "255.255.255.255",
        gateway,
    ]).await?;

    // Windows route 命令成功时可能返回非零状态码, 但输出包含 "OK" 或 "操作完成"
    if success || output.contains("OK") || output.contains("操作完成") {
        info!("Route added: {} via {}", destination_ip, gateway);
        Ok(())
    } else {
        error!("Failed to add route: {}", output);
        Err(format!("Failed to add route: {}", output))
    }
}

/// 移除路由
pub async fn remove_route(destination_ip: &str) -> Result<(), String> {
    let (success, output) = run_route_command(&[
        "delete",
        destination_ip,
    ]).await?;

    if success || output.contains("OK") || output.contains("已删除") {
        info!("Route removed: {}", destination_ip);
        Ok(())
    } else {
        // 路由不存在也算成功
        error!("Failed to remove route for {}", destination_ip);
        Err("Failed to remove route".to_string())
    }
}

/// 执行 route 命令 (隐藏窗口)
#[cfg(windows)]
async fn run_route_command(args: &[&str]) -> Result<(bool, String), String> {
    use tokio::process::Command;

    let output = Command::new("route")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .await
        .map_err(|e| e.to_string())?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    Ok((output.status.success(), format!("{}{}", stdout, stderr)))
}

#[cfg(not(windows))]
async fn run_route_command(_args: &[&str]) -> Result<(bool, String), String> {
    // 非 Windows 平台不支持
    Err("Route management not supported on this platform".to_string())
}
