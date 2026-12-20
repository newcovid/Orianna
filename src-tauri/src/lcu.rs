//! LCU / Riot Client process inspection (with ACE `lockfile` fallback) and pooled,
//! allowlisted HTTPS proxy gateway.

use orianna_core::security::{is_sgp_host, parse_lockfile_content, validate_proxy_url};
use reqwest::{Client, Method};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use sysinfo::{Pid, ProcessRefreshKind, System, UpdateKind};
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

/// Targeted single-PID liveness check (zero full-system process enumeration) so stale
/// lockfiles left behind after a crash or client exit are never mistaken for a live client.
fn is_pid_alive_for_process(pid: u32, expected_name_substr: &str) -> bool {
    if pid == 0 {
        return false;
    }

    let mut sys = System::new();
    let target = Pid::from_u32(pid);
    if sys.refresh_process_specifics(target, ProcessRefreshKind::new()) {
        if let Some(proc_) = sys.process(target) {
            let name = proc_.name().to_lowercase();
            if !name.is_empty() && !name.contains(expected_name_substr) {
                // OS recycled the PID for an unrelated process — lockfile is stale.
                return false;
            }
        }
        return true;
    }

    // Under Windows anti-cheat (e.g. Tencent ACE), `OpenProcess` with read access may fail
    // with `ERROR_ACCESS_DENIED` even while the target PID is alive. Distinguish that from
    // a genuinely exited PID (`ERROR_INVALID_PARAMETER`).
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{
            CloseHandle, GetLastError, ERROR_ACCESS_DENIED, STILL_ACTIVE,
        };
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };

        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !handle.is_null() {
                let mut exit_code: u32 = 0;
                let ok = GetExitCodeProcess(handle, &mut exit_code);
                CloseHandle(handle);
                return ok != 0 && exit_code == (STILL_ACTIVE as u32);
            }
            if GetLastError() == ERROR_ACCESS_DENIED {
                return true;
            }
        }
    }

    false
}

fn try_read_riot_client_lockfile() -> Option<(u16, String)> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    let lockfile = PathBuf::from(local_app_data)
        .join("Riot Games")
        .join("Riot Client")
        .join("Config")
        .join("lockfile");
    let (pid, port, token) = read_lockfile(&lockfile)?;
    if !is_pid_alive_for_process(pid, "riotclient") {
        return None;
    }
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

fn try_find_live_lcu_lockfile(exe_dir: Option<&Path>) -> Option<(u32, u16, String)> {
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
        candidates.push(PathBuf::from(format!(
            r"{}\Riot Games\League of Legends\lockfile",
            drive
        )));
        candidates.push(PathBuf::from(format!(
            r"{}\WeGameApps\英雄联盟\LeagueClient\lockfile",
            drive
        )));
        candidates.push(PathBuf::from(format!(
            r"{}\Program Files\腾讯游戏\英雄联盟\LeagueClient\lockfile",
            drive
        )));
        candidates.push(PathBuf::from(format!(
            r"{}\腾讯游戏\英雄联盟\LeagueClient\lockfile",
            drive
        )));
    }

    let mut seen = HashSet::new();
    for path in candidates {
        if !seen.insert(path.clone()) {
            continue;
        }
        if path.is_file() {
            if let Some((pid, port, token)) = read_lockfile(&path) {
                if is_pid_alive_for_process(pid, "leagueclient") {
                    return Some((pid, port, token));
                }
            }
        }
    }
    None
}

async fn resolve_region_and_platform(
    client: &Client,
    port: u16,
    token: &str,
) -> (String, String, bool) {
    let mut region = String::new();
    let mut platform_id = String::new();
    let mut reachable = false;

    if let Ok(resp) = client
        .get(format!("https://127.0.0.1:{}/riotclient/region-locale", port))
        .basic_auth("riot", Some(token))
        .send()
        .await
    {
        reachable = true;
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            if let Some(r) = val.get("region").and_then(|v| v.as_str()) {
                region = r.to_string();
            }
        }
    }

    if let Ok(resp) = client
        .get(format!(
            "https://127.0.0.1:{}/lol-rso-auth/v1/authorization",
            port
        ))
        .basic_auth("riot", Some(token))
        .send()
        .await
    {
        reachable = true;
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
            reachable = true;
            if let Ok(val) = resp.json::<serde_json::Value>().await {
                if let Some(p) = val.get("platformId").and_then(|v| v.as_str()) {
                    platform_id = p.to_string();
                }
            }
        }
    }

    (region, platform_id, reachable)
}

struct UxCmdlineAuth {
    port: u16,
    token: String,
    pid: u32,
    region: String,
    rso_platform_id: String,
    rc_port: u16,
    rc_token: String,
}

/// Two-stage lightweight process inspection:
/// 1. Refresh ONLY process names & PIDs (`ProcessRefreshKind::new()`, zero `OpenProcess` on
///    unrelated processes).
/// 2. Only if a `LeagueClient*` PID exists, refresh `cmd` and `exe` for those 1-2 target PIDs.
fn scan_league_client_processes() -> (Option<UxCmdlineAuth>, Option<PathBuf>) {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessRefreshKind::new());

    let mut ux_pids: Vec<Pid> = Vec::new();
    let mut other_lol_pids: Vec<Pid> = Vec::new();
    for (&pid, proc_) in sys.processes() {
        let name_lower = proc_.name().to_lowercase();
        if name_lower.contains("leagueclientux") {
            ux_pids.push(pid);
        } else if name_lower.contains("leagueclient") {
            other_lol_pids.push(pid);
        }
    }

    if ux_pids.is_empty() && other_lol_pids.is_empty() {
        return (None, None);
    }

    let detail_kind = ProcessRefreshKind::new()
        .with_cmd(UpdateKind::Always)
        .with_exe(UpdateKind::Always);

    let mut fallback_exe_dir: Option<PathBuf> = None;

    for pid in ux_pids {
        if !sys.refresh_process_specifics(pid, detail_kind) {
            continue;
        }
        let Some(process) = sys.process(pid) else {
            continue;
        };
        if fallback_exe_dir.is_none() {
            if let Some(parent) = process.exe().and_then(|p| p.parent()) {
                fallback_exe_dir = Some(parent.to_path_buf());
            }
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
            return (
                Some(UxCmdlineAuth {
                    port,
                    token,
                    pid: pid.as_u32(),
                    region,
                    rso_platform_id,
                    rc_port,
                    rc_token,
                }),
                fallback_exe_dir,
            );
        }
    }

    if fallback_exe_dir.is_none() {
        for pid in other_lol_pids {
            if sys.refresh_process_specifics(pid, ProcessRefreshKind::new().with_exe(UpdateKind::Always)) {
                if let Some(parent) = sys
                    .process(pid)
                    .and_then(|p| p.exe())
                    .and_then(|exe| exe.parent())
                {
                    fallback_exe_dir = Some(parent.to_path_buf());
                    break;
                }
            }
        }
    }

    (None, fallback_exe_dir)
}

#[tauri::command]
pub async fn get_lcu_auth(clients: State<'_, HttpClients>) -> Result<LcuAuth, String> {
    // Tier 1 (Fast-path): Check known/registry `lockfile` paths and verify the lockfile PID
    // is alive via targeted single-PID inspection before enumerating any system processes.
    let fast_lockfile = tokio::task::spawn_blocking(|| {
        let lcu = try_find_live_lcu_lockfile(None);
        let rc = lcu.as_ref().and_then(|_| try_read_riot_client_lockfile());
        (lcu, rc)
    })
    .await
    .map_err(|e| format!("LCU 快速探测任务失败: {}", e))?;

    if let (Some((pid, port, token)), rc_opt) = fast_lockfile {
        let (mut rc_port, mut rc_token) = rc_opt.unwrap_or((0, String::new()));
        let (mut region, mut rso_platform_id, reachable) =
            resolve_region_and_platform(&clients.local, port, &token).await;

        let mut ux_confirmed = false;
        // Supplement missing RC / region fields from `LeagueClientUx` cmdline if needed
        // (e.g. Tencent WeGame where Riot Client lockfile may not exist).
        if !reachable
            || rc_port == 0
            || rc_token.is_empty()
            || region.is_empty()
            || rso_platform_id.is_empty()
        {
            if let Ok((Some(ux), _)) =
                tokio::task::spawn_blocking(scan_league_client_processes).await
            {
                ux_confirmed = true;
                if rc_port == 0 || rc_token.is_empty() {
                    rc_port = ux.rc_port;
                    rc_token = ux.rc_token;
                }
                if region.is_empty() {
                    region = ux.region;
                }
                if rso_platform_id.is_empty() {
                    rso_platform_id = ux.rso_platform_id;
                }
            }
        }

        if reachable || ux_confirmed {
            return Ok(LcuAuth {
                port,
                token,
                pid,
                region,
                rso_platform_id,
                rc_port,
                rc_token,
                source: "lockfile_fast_path".to_string(),
            });
        }
    }

    // Tier 2: Lightweight process-name scan + targeted single-PID cmdline inspection for
    // custom install paths or non-standard lockfile directories.
    let (ux_opt, fallback_exe_dir, rc_opt) = tokio::task::spawn_blocking(|| {
        let (ux, dir) = scan_league_client_processes();
        let rc = if ux.is_some() || dir.is_some() {
            try_read_riot_client_lockfile()
        } else {
            None
        };
        (ux, dir, rc)
    })
    .await
    .map_err(|e| format!("LCU 进程扫描任务失败: {}", e))?;

    if let Some(mut ux) = ux_opt {
        if ux.rc_port == 0 || ux.rc_token.is_empty() {
            if let Some((rp, rt)) = rc_opt {
                ux.rc_port = rp;
                ux.rc_token = rt;
            }
        }
        if ux.region.is_empty() || ux.rso_platform_id.is_empty() {
            let (region, platform_id, _) =
                resolve_region_and_platform(&clients.local, ux.port, &ux.token).await;
            if ux.region.is_empty() {
                ux.region = region;
            }
            if ux.rso_platform_id.is_empty() {
                ux.rso_platform_id = platform_id;
            }
        }
        return Ok(LcuAuth {
            port: ux.port,
            token: ux.token,
            pid: ux.pid,
            region: ux.region,
            rso_platform_id: ux.rso_platform_id,
            rc_port: ux.rc_port,
            rc_token: ux.rc_token,
            source: "process_cmdline".to_string(),
        });
    }

    // Tier 3 (ACE / restricted-cmdline fallback): Inspect lockfile next to discovered LoL exe dir.
    if let Some(dir) = fallback_exe_dir {
        let fallback_lockfile =
            tokio::task::spawn_blocking(move || try_find_live_lcu_lockfile(Some(&dir)))
                .await
                .map_err(|e| format!("LCU 回退探测任务失败: {}", e))?;

        if let Some((pid, port, token)) = fallback_lockfile {
            let (rc_port, rc_token) = rc_opt.unwrap_or((0, String::new()));
            let (region, rso_platform_id, _) =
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
