//! LCU / Riot Client process inspection (with ACE `lockfile` fallback) and pooled,
//! allowlisted HTTPS proxy gateway.

use orianna_core::security::{is_sgp_host, parse_lockfile_content, validate_proxy_url};
use reqwest::{Client, Method};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, System, UpdateKind};
use tauri::State;

/// Shared pooled HTTP clients managed by Tauri state.
pub struct HttpClients {
    /// Local loopback client (127.0.0.1 LCU / Riot Client self-signed certs).
    pub local: Client,
    /// Strict TLS client for public HTTPS endpoints (DDragon, CDragon, Orianna Hub, Riot API).
    pub strict: Client,
    /// Fallback client used ONLY for Tencent/Riot SGP endpoints if internal CA validation fails.
    pub sgp_compat: Client,
}

impl HttpClients {
    pub fn new() -> Result<Self, String> {
        let local = Client::builder()
            .danger_accept_invalid_certs(true)
            .no_proxy()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| format!("local HTTP client init error: {}", e))?;

        let strict = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("strict HTTP client init error: {}", e))?;

        let sgp_compat = Client::builder()
            .danger_accept_invalid_certs(true)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("sgp compat HTTP client init error: {}", e))?;

        Ok(Self {
            local,
            strict,
            sgp_compat,
        })
    }
}

#[derive(Serialize)]
pub struct LcuAuth {
    pub port: u16,
    pub token: String,
    pub pid: u32,
    pub region: String,
    pub rso_platform_id: String,
    pub rc_port: u16,
    pub rc_token: String,
    pub source: String,
}

fn read_lockfile(path: &Path) -> Option<(u32, u16, String)> {
    let content = std::fs::read_to_string(path).ok()?;
    parse_lockfile_content(&content)
}

fn try_read_riot_client_lockfile() -> Option<(u16, String)> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    let lockfile = PathBuf::from(local_app_data)
        .join("Riot Games")
        .join("Riot Client")
        .join("Config")
        .join("lockfile");
    let (_, port, token) = read_lockfile(&lockfile)?;
    Some((port, token))
}

#[cfg(windows)]
fn read_tencent_lol_registry_paths() -> Vec<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let mut dirs = Vec::new();
    let keys = [
        (HKEY_CURRENT_USER, r"Software\Tencent\LOL"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Tencent\LOL"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Tencent\LOL"),
    ];
    for (root, sub) in keys {
        if let Ok(k) = RegKey::predef(root).open_subkey(sub) {
            if let Ok(install_path) = k.get_value::<String, _>("InstallPath") {
                let p = PathBuf::from(install_path.trim());
                if !p.as_os_str().is_empty() {
                    dirs.push(p.join("LeagueClient").join("lockfile"));
                    dirs.push(p.join("lockfile"));
                }
            }
        }
    }
    dirs
}

#[cfg(not(windows))]
fn read_tencent_lol_registry_paths() -> Vec<PathBuf> {
    Vec::new()
}

fn try_find_lcu_lockfile(exe_dir: Option<&Path>) -> Option<(u32, u16, String)> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = exe_dir {
        candidates.push(dir.join("lockfile"));
        if let Some(parent) = dir.parent() {
            candidates.push(parent.join("lockfile"));
        }
    }
    candidates.extend(read_tencent_lol_registry_paths());
    // Common Riot / Tencent WeGame LeagueClient install locations on Windows
    for drive in ["C:", "D:", "E:", "F:"] {
        candidates.push(PathBuf::from(format!(r"{}\Riot Games\League of Legends\lockfile", drive)));
        candidates.push(PathBuf::from(format!(r"{}\WeGameApps\英雄联盟\LeagueClient\lockfile", drive)));
        candidates.push(PathBuf::from(format!(r"{}\Program Files\腾讯游戏\英雄联盟\LeagueClient\lockfile", drive)));
        candidates.push(PathBuf::from(format!(r"{}\腾讯游戏\英雄联盟\LeagueClient\lockfile", drive)));
    }
    for path in candidates {
        if path.is_file() {
            if let Some(parsed) = read_lockfile(&path) {
                return Some(parsed);
            }
        }
    }
    None
}

async fn resolve_region_and_platform(
    client: &Client,
    port: u16,
    token: &str,
) -> (String, String) {
    let mut region = String::new();
    let mut platform_id = String::new();

    if let Ok(resp) = client
        .get(format!("https://127.0.0.1:{}/riotclient/region-locale", port))
        .basic_auth("riot", Some(token))
        .send()
        .await
    {
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            if let Some(r) = val.get("region").and_then(|v| v.as_str()) {
                region = r.to_string();
            }
        }
    }

    if let Ok(resp) = client
        .get(format!("https://127.0.0.1:{}/lol-rso-auth/v1/authorization", port))
        .basic_auth("riot", Some(token))
        .send()
        .await
    {
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            if let Some(p) = val
                .get("currentPlatformId")
                .or_else(|| val.get("platformId"))
                .and_then(|v| v.as_str())
            {
                platform_id = p.to_string();
            }
        }
    }

    if platform_id.is_empty() {
        if let Ok(resp) = client
            .get(format!(
                "https://127.0.0.1:{}/lol-platform-config/v1/namespaces/LoginDataPacket",
                port
            ))
            .basic_auth("riot", Some(token))
            .send()
            .await
        {
            if let Ok(val) = resp.json::<serde_json::Value>().await {
                if let Some(p) = val.get("platformId").and_then(|v| v.as_str()) {
                    platform_id = p.to_string();
                }
            }
        }
    }

    (region, platform_id)
}

#[tauri::command]
pub async fn get_lcu_auth(clients: State<'_, HttpClients>) -> Result<LcuAuth, String> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessRefreshKind::new()
            .with_cmd(UpdateKind::Always)
            .with_exe(UpdateKind::Always),
    );

    let mut fallback_exe_dir: Option<PathBuf> = None;

    for (pid, process) in sys.processes() {
        let name_lower = process.name().to_lowercase();
        if !name_lower.contains("leagueclientux") && !name_lower.contains("leagueclient") {
            continue;
        }

        if fallback_exe_dir.is_none() {
            if let Some(exe) = process.exe() {
                if let Some(parent) = exe.parent() {
                    fallback_exe_dir = Some(parent.to_path_buf());
                }
            }
        }

        if !name_lower.contains("leagueclientux") {
            continue;
        }

        let cmd = process.cmd();
        let mut port: u16 = 0;
        let mut token = String::new();
        let mut region = String::new();
        let mut rso_platform_id = String::new();
        let mut rc_port: u16 = 0;
        let mut rc_token = String::new();

        for arg in cmd {
            if let Some(v) = arg.strip_prefix("--app-port=") {
                port = v.parse().unwrap_or(0);
            } else if let Some(v) = arg.strip_prefix("--remoting-auth-token=") {
                token = v.to_string();
            } else if let Some(v) = arg.strip_prefix("--region=") {
                region = v.to_string();
            } else if let Some(v) = arg.strip_prefix("--rso_platform_id=") {
                rso_platform_id = v.to_string();
            } else if let Some(v) = arg.strip_prefix("--riotclient-app-port=") {
                rc_port = v.parse().unwrap_or(0);
            } else if let Some(v) = arg.strip_prefix("--riotclient-auth-token=") {
                rc_token = v.to_string();
            }
        }

        if port != 0 && !token.is_empty() {
            if rc_port == 0 || rc_token.is_empty() {
                if let Some((rp, rt)) = try_read_riot_client_lockfile() {
                    rc_port = rp;
                    rc_token = rt;
                }
            }
            return Ok(LcuAuth {
                port,
                token,
                pid: pid.as_u32(),
                region,
                rso_platform_id,
                rc_port,
                rc_token,
                source: "process_cmdline".to_string(),
            });
        }
    }

    // ACE / non-admin / restricted-cmdline fallback: inspect lockfile directly and
    // query LCU locally for region & rso_platform_id.
    if let Some((pid, port, token)) = try_find_lcu_lockfile(fallback_exe_dir.as_deref()) {
        let (rc_port, rc_token) = try_read_riot_client_lockfile().unwrap_or((0, String::new()));
        let (region, rso_platform_id) =
            resolve_region_and_platform(&clients.local, port, &token).await;
        return Ok(LcuAuth {
            port,
            token,
            pid,
            region,
            rso_platform_id,
            rc_port,
            rc_token,
            source: "lockfile_fallback".to_string(),
        });
    }

    Err("League Client is not running".to_string())
}

fn validate_local_endpoint(endpoint: &str) -> Result<(), String> {
    if !endpoint.starts_with('/') || endpoint.contains("://") {
        return Err(format!("非法本地端点路径: {}", endpoint));
    }
    Ok(())
}

#[tauri::command]
pub async fn lcu_request(
    clients: State<'_, HttpClients>,
    port: u16,
    token: String,
    method: String,
    endpoint: String,
    body: Option<String>,
) -> Result<String, String> {
    validate_local_endpoint(&endpoint)?;
    let url = format!("https://127.0.0.1:{}{}", port, endpoint);
    let req_method = Method::from_bytes(method.as_bytes()).unwrap_or(Method::GET);

    let mut req = clients
        .local
        .request(req_method, url)
        .basic_auth("riot", Some(token));

    if let Some(b) = body {
        req = req.header("Content-Type", "application/json").body(b);
    }

    let res = req
        .send()
        .await
        .map_err(|e| format!("LCU 网络请求失败: {}", e))?;
    let text = res
        .text()
        .await
        .map_err(|e| format!("LCU 响应解析失败: {}", e))?;

    Ok(text)
}

#[tauri::command]
pub async fn rc_request(
    clients: State<'_, HttpClients>,
    port: u16,
    token: String,
    method: String,
    endpoint: String,
    body: Option<String>,
) -> Result<String, String> {
    validate_local_endpoint(&endpoint)?;
    let url = format!("https://127.0.0.1:{}{}", port, endpoint);
    let req_method = Method::from_bytes(method.as_bytes()).unwrap_or(Method::GET);

    let mut req = clients
        .local
        .request(req_method, url)
        .basic_auth("riot", Some(token));

    if let Some(b) = body {
        req = req.header("Content-Type", "application/json").body(b);
    }

    let res = req
        .send()
        .await
        .map_err(|e| format!("RC 网络请求失败: {}", e))?;
    let text = res
        .text()
        .await
        .map_err(|e| format!("RC 响应解析失败: {}", e))?;

    Ok(text)
}

#[tauri::command]
pub async fn proxy_request(
    clients: State<'_, HttpClients>,
    method: String,
    url: String,
    headers: HashMap<String, String>,
    body: Option<String>,
) -> Result<String, String> {
    let parsed_url = validate_proxy_url(&url).map_err(|e| e.to_string())?;
    let host = parsed_url.host_str().unwrap_or_default().to_string();
    let req_method = Method::from_bytes(method.as_bytes()).unwrap_or(Method::GET);

    let send_with = |client: &Client| {
        let mut req = client.request(req_method.clone(), parsed_url.clone());
        for (k, v) in &headers {
            req = req.header(k.as_str(), v.as_str());
        }
        if let Some(b) = &body {
            req = req.body(b.clone());
        }
        req.send()
    };

    // Always try strict TLS first; only fall back to compat client for Riot/Tencent SGP hosts
    // whose internal cluster CA may not be in the Windows system trust store.
    let res = match send_with(&clients.strict).await {
        Ok(r) => r,
        Err(strict_err) if is_sgp_host(&host) => send_with(&clients.sgp_compat)
            .await
            .map_err(|e| format!("代理请求发送失败: {} (strict: {})", e, strict_err))?,
        Err(e) => return Err(format!("代理请求发送失败: {}", e)),
    };

    let status = res.status();
    let text = res
        .text()
        .await
        .map_err(|e| format!("代理响应解析失败: {}", e))?;

    if !status.is_success() {
        return Err(format!("HTTP 状态异常 {}: {}", status, text));
    }

    Ok(text)
}
