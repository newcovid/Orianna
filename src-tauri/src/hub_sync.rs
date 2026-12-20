//! SQLite-backed Orianna Hub cloud sync commands using pooled `HttpClients::strict`.
//!
//! SECURITY INVARIANT:
//! - Only canonical `MatchBundle` / `TimelineSummary` JSON payloads are uploaded.
//! - Authenticated exclusively via the user-provisioned Scoped PAT (`Authorization: Bearer {pat}`).
//! - NEVER reads, stores, or transmits LCU, Riot Client, Entitlements, or SGP session tokens.

use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::State;
use url::Url;

use crate::db_commands::DbState;
use crate::lcu::HttpClients;

/// Serializes concurrent `hub_sync_flush` invocations so two flushes never upload duplicate batches.
pub struct HubSyncLock(pub Arc<tokio::sync::Mutex<()>>);

impl HubSyncLock {
    pub fn new() -> Self {
        Self(Arc::new(tokio::sync::Mutex::new(())))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubSyncStatus {
    pub unsynced_matches: u64,
    pub unsynced_timelines: u64,
    pub total_matches: u64,
    pub total_timelines: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubConnectionTestResult {
    pub username: String,
    pub hub_version: String,
    pub total_matches: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubSyncFlushResult {
    pub uploaded_matches: u64,
    pub uploaded_timelines: u64,
    pub squad_events_queued: u64,
    pub remaining_matches: u64,
    pub remaining_timelines: u64,
}

fn normalize_hub_base_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("Hub 服务器地址不能为空".to_string());
    }
    let parsed = Url::parse(trimmed).map_err(|e| format!("Hub 地址格式无效: {}", e))?;
    match parsed.scheme() {
        "https" | "http" => {}
        other => return Err(format!("Hub 地址仅支持 http/https 协议，当前为: {}", other)),
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Hub 地址不允许包含内嵌凭据".to_string());
    }
    if parsed.host_str().is_none() {
        return Err("Hub 地址缺少有效主机名".to_string());
    }
    Ok(trimmed.to_string())
}

fn normalize_pat(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("请填写有效的 PAT 访问令牌".to_string());
    }
    Ok(trimmed.to_string())
}

fn extract_http_error(status: StatusCode, body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        if let Some(msg) = val.get("error").and_then(|v| v.as_str()) {
            return format!("Hub 拒绝请求 (HTTP {}): {}", status.as_u16(), msg);
        }
    }
    let snippet: String = body.trim().chars().take(160).collect();
    if snippet.is_empty() {
        format!("Hub 请求失败 (HTTP {})", status.as_u16())
    } else {
        format!("Hub 请求失败 (HTTP {}): {}", status.as_u16(), snippet)
    }
}

#[tauri::command]
pub async fn hub_sync_status(state: State<'_, DbState>) -> Result<HubSyncStatus, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || {
        let (unsynced_matches, unsynced_timelines) =
            db.count_unsynced_hub().map_err(|e| e.to_string())?;
        let stats = db.get_db_stats().map_err(|e| e.to_string())?;
        Ok(HubSyncStatus {
            unsynced_matches,
            unsynced_timelines,
            total_matches: stats.total_matches,
            total_timelines: stats.total_timelines,
        })
    })
    .await
    .map_err(|e| format!("查询同步状态任务失败: {}", e))?
}

#[tauri::command]
pub async fn hub_test_connection(
    clients: State<'_, HttpClients>,
    hub_url: String,
    pat: String,
) -> Result<HubConnectionTestResult, String> {
    let base = normalize_hub_base_url(&hub_url)?;
    let token = normalize_pat(&pat)?;

    // 1. Check Hub health & match counts
    let health_resp = clients
        .strict
        .get(format!("{}/api/v1/health", base))
        .send()
        .await
        .map_err(|e| format!("无法连接 Orianna Hub: {}", e))?;
    let health_status = health_resp.status();
    let health_text = health_resp
        .text()
        .await
        .map_err(|e| format!("读取 Hub 健康响应失败: {}", e))?;
    if !health_status.is_success() {
        return Err(extract_http_error(health_status, &health_text));
    }
    let health_json: Value = serde_json::from_str(&health_text)
        .map_err(|e| format!("解析 Hub 健康响应 JSON 失败: {}", e))?;

    // 2. Validate PAT identity via `/api/v1/me`
    let me_resp = clients
        .strict
        .get(format!("{}/api/v1/me", base))
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| format!("验证 PAT 令牌失败: {}", e))?;
    let me_status = me_resp.status();
    let me_text = me_resp
        .text()
        .await
        .map_err(|e| format!("读取 Hub 身份响应失败: {}", e))?;
    if !me_status.is_success() {
        return Err(extract_http_error(me_status, &me_text));
    }
    let me_json: Value = serde_json::from_str(&me_text)
        .map_err(|e| format!("解析 Hub 身份响应 JSON 失败: {}", e))?;

    let username = me_json
        .get("user")
        .and_then(|u| u.get("username"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let hub_version = health_json
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    let total_matches = health_json
        .get("stats")
        .and_then(|s| s.get("totalMatches"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    Ok(HubConnectionTestResult {
        username,
        hub_version,
        total_matches,
    })
}

#[tauri::command]
pub async fn hub_sync_flush(
    db_state: State<'_, DbState>,
    clients: State<'_, HttpClients>,
    sync_lock: State<'_, HubSyncLock>,
    hub_url: String,
    pat: String,
    max_matches: Option<u32>,
    sync_matches: Option<bool>,
    sync_timelines: Option<bool>,
) -> Result<HubSyncFlushResult, String> {
    let base = normalize_hub_base_url(&hub_url)?;
    let token = normalize_pat(&pat)?;
    let _guard = sync_lock.0.lock().await;

    let limit = max_matches.unwrap_or(100).clamp(1, 500) as usize;
    let do_matches = sync_matches.unwrap_or(true);
    let do_timelines = sync_timelines.unwrap_or(true);

    let mut uploaded_matches: u64 = 0;
    let mut uploaded_timelines: u64 = 0;
    let mut squad_events_queued: u64 = 0;

    // Phase 1: Upload unsynced MatchBundles in chunks of 10
    if do_matches {
        let db = db_state.0.clone();
        let bundles = tokio::task::spawn_blocking(move || {
            db.list_unsynced_matches(limit).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("读取待同步对局失败: {}", e))??;

        for chunk in bundles.chunks(10) {
            let payload = json!({
                "platformHint": "",
                "bundles": chunk,
            });
            let resp = clients
                .strict
                .post(format!("{}/api/v1/ingest/sgp", base))
                .bearer_auth(&token)
                .json(&payload)
                .send()
                .await
                .map_err(|e| format!("上传对局批次失败: {}", e))?;

            let status = resp.status();
            let text = resp
                .text()
                .await
                .map_err(|e| format!("读取对局上传响应失败: {}", e))?;
            if !status.is_success() {
                return Err(extract_http_error(status, &text));
            }

            if let Ok(val) = serde_json::from_str::<Value>(&text) {
                if let Some(ev) = val.get("squadEventsQueued").and_then(|v| v.as_u64()) {
                    squad_events_queued += ev;
                }
            }

            let keys: Vec<(String, i64)> = chunk
                .iter()
                .map(|b| (b.match_info.platform_id.clone(), b.match_info.game_id))
                .collect();
            let chunk_len = keys.len() as u64;
            let db_mark = db_state.0.clone();
            tokio::task::spawn_blocking(move || {
                db_mark
                    .mark_matches_hub_synced(&keys)
                    .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| format!("标记对局同步状态失败: {}", e))??;

            uploaded_matches += chunk_len;
        }
    }

    // Phase 2: Upload unsynced TimelineSummaries (only for synced matches when match sync is active,
    // preventing foreign-key errors on Hub during partial incremental backfills).
    if do_timelines {
        let db = db_state.0.clone();
        let timelines = tokio::task::spawn_blocking(move || {
            if do_matches {
                db.list_ready_unsynced_timelines(limit)
                    .map_err(|e| e.to_string())
            } else {
                db.list_unsynced_timelines(limit).map_err(|e| e.to_string())
            }
        })
        .await
        .map_err(|e| format!("读取待同步时间线失败: {}", e))??;

        for (platform_id, game_id, summary) in timelines {
            let payload = json!({
                "platformId": platform_id,
                "gameId": game_id,
                "summary": summary,
            });
            let resp = clients
                .strict
                .post(format!("{}/api/v1/ingest/timeline", base))
                .bearer_auth(&token)
                .json(&payload)
                .send()
                .await
                .map_err(|e| format!("上传时间线 ({}#{}) 失败: {}", platform_id, game_id, e))?;

            let status = resp.status();
            let text = resp
                .text()
                .await
                .map_err(|e| format!("读取时间线上传响应失败: {}", e))?;
            if !status.is_success() {
                return Err(extract_http_error(status, &text));
            }

            let db_mark = db_state.0.clone();
            let pid_clone = platform_id.clone();
            tokio::task::spawn_blocking(move || {
                db_mark
                    .mark_timeline_hub_synced(&pid_clone, game_id)
                    .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| format!("标记时间线同步状态失败: {}", e))??;

            uploaded_timelines += 1;
        }
    }

    let db_count = db_state.0.clone();
    let (remaining_matches, remaining_timelines) = tokio::task::spawn_blocking(move || {
        db_count.count_unsynced_hub().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("统计剩余待同步记录失败: {}", e))??;

    Ok(HubSyncFlushResult {
        uploaded_matches,
        uploaded_timelines,
        squad_events_queued,
        remaining_matches,
        remaining_timelines,
    })
}
