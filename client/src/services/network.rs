//! 网络检测服务

use shared::CAMPUS_NETWORK_PREFIXES;
use std::net::Ipv4Addr;
use tracing::info;

/// 获取任意可用的 IPv4 地址 (非回环)
pub fn get_any_ip() -> Option<String> {
    let interfaces = get_network_interfaces().ok()?;
    
    for (name, ip) in interfaces {
        let ip_str = ip.to_string();
        // 排除回环地址
        if !ip_str.starts_with("127.") {
            info!("Found IP: {} on interface {}", ip_str, name);
            return Some(ip_str);
        }
    }
    
    None
}

/// 获取校园网 IP 地址
pub fn get_campus_network_ip() -> Option<String> {
    // 获取所有网络接口
    let interfaces = match get_network_interfaces() {
        Ok(ifaces) => ifaces,
        Err(e) => {
            tracing::error!("Failed to get network interfaces: {}", e);
            return None;
        }
    };

    for (name, ip) in interfaces {
        let ip_str = ip.to_string();
        for prefix in CAMPUS_NETWORK_PREFIXES {
            if ip_str.starts_with(prefix) {
                info!("Found campus network IP: {} on interface {}", ip_str, name);
                return Some(ip_str);
            }
        }
    }

    None
}

/// 获取所有网络接口和 IP (Windows)
#[cfg(windows)]
fn get_network_interfaces() -> Result<Vec<(String, Ipv4Addr)>, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    // CREATE_NO_WINDOW = 0x08000000
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive", 
            "-Command",
            "Get-NetIPAddress -AddressFamily IPv4 | Select-Object -Property InterfaceAlias,IPAddress | ConvertTo-Json"
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;

    if !output.status.success() {
        return Err("PowerShell command failed".to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    
    // 解析 JSON
    let result: Vec<(String, Ipv4Addr)> = parse_powershell_output(&stdout);
    
    Ok(result)
}

#[cfg(windows)]
fn parse_powershell_output(output: &str) -> Vec<(String, Ipv4Addr)> {
    let mut result = Vec::new();
    
    // 简单的 JSON 解析
    if let Ok(json) = serde_json::from_str::<serde_json::Value>(output) {
        let items = if json.is_array() {
            json.as_array().cloned().unwrap_or_default()
        } else {
            vec![json]
        };

        for item in items {
            let alias = item.get("InterfaceAlias")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            let ip_str = item.get("IPAddress")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            
            if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
                result.push((alias.to_string(), ip));
            }
        }
    }

    result
}

#[cfg(not(windows))]
fn get_network_interfaces() -> Result<Vec<(String, Ipv4Addr)>, String> {
    // 非 Windows 平台的实现
    use std::process::Command;

    let output = Command::new("hostname")
        .args(["-I"])
        .output()
        .map_err(|e| e.to_string())?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut result = Vec::new();

    for ip_str in stdout.split_whitespace() {
        if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
            result.push(("eth0".to_string(), ip));
        }
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_campus_ip() {
        // 这个测试只在校园网环境下通过
        let ip = get_campus_network_ip();
        println!("Campus IP: {:?}", ip);
    }
}
