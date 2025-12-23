//! 防火墙配置服务

use tracing::{info, error};

// CREATE_NO_WINDOW = 0x08000000
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// 添加防火墙规则
/// 
/// 使用 netsh 添加入站和出站规则
pub async fn add_firewall_rule(ip_address: &str) -> Result<(), String> {
    let rule_name_in = format!("NNU_InterConnector_In_{}", ip_address.replace('.', "_"));
    let rule_name_out = format!("NNU_InterConnector_Out_{}", ip_address.replace('.', "_"));

    // 添加入站规则
    let result_in = run_netsh_command(&[
        "advfirewall", "firewall", "add", "rule",
        &format!("name={}", rule_name_in),
        "dir=in",
        "action=allow",
        &format!("remoteip={}/32", ip_address),
        "enable=yes",
    ]).await?;

    if !result_in.0 {
        error!("Failed to add inbound firewall rule: {}", result_in.1);
        return Err(format!("Failed to add inbound rule: {}", result_in.1));
    }

    // 添加出站规则
    let result_out = run_netsh_command(&[
        "advfirewall", "firewall", "add", "rule",
        &format!("name={}", rule_name_out),
        "dir=out",
        "action=allow",
        &format!("remoteip={}/32", ip_address),
        "enable=yes",
    ]).await?;

    if !result_out.0 {
        error!("Failed to add outbound firewall rule: {}", result_out.1);
        // 尝试回滚入站规则
        let _ = remove_firewall_rule(ip_address).await;
        return Err(format!("Failed to add outbound rule: {}", result_out.1));
    }

    info!("Firewall rules added for {}", ip_address);
    Ok(())
}

/// 移除防火墙规则
pub async fn remove_firewall_rule(ip_address: &str) -> Result<(), String> {
    let rule_name_in = format!("NNU_InterConnector_In_{}", ip_address.replace('.', "_"));
    let rule_name_out = format!("NNU_InterConnector_Out_{}", ip_address.replace('.', "_"));

    // 删除入站规则
    let result_in = run_netsh_command(&[
        "advfirewall", "firewall", "delete", "rule",
        &format!("name={}", rule_name_in),
    ]).await;

    // 删除出站规则
    let result_out = run_netsh_command(&[
        "advfirewall", "firewall", "delete", "rule",
        &format!("name={}", rule_name_out),
    ]).await;

    // 只要有一个成功就算成功
    let success_in = result_in.map(|r| r.0).unwrap_or(false);
    let success_out = result_out.map(|r| r.0).unwrap_or(false);

    if success_in || success_out {
        info!("Firewall rules removed for {}", ip_address);
        Ok(())
    } else {
        error!("Failed to remove firewall rules for {}", ip_address);
        Err("Failed to remove firewall rules".to_string())
    }
}

/// 执行 netsh 命令 (隐藏窗口)
#[cfg(windows)]
async fn run_netsh_command(args: &[&str]) -> Result<(bool, String), String> {
    use tokio::process::Command;

    let output = Command::new("netsh")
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
async fn run_netsh_command(_args: &[&str]) -> Result<(bool, String), String> {
    // 非 Windows 平台不支持
    Err("Firewall management not supported on this platform".to_string())
}
