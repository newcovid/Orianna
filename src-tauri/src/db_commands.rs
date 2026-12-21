//! Tauri commands bridging frontend `TauriLocalProvider` to Rust `orianna-core` (`OriannaDb`).

use orianna_core::{
    analyze_match_timeline_bundle, parse_sgp_game_summary, parse_sgp_timeline,
    validate_plugin_config, DbStats, GlobalFilters, IngestStats, MatchBundle, MatchFullDetail,
    MatchListFilter, MatchListPage, OriannaDb, PlayerDataset, PlayerQueryInput, PluginConfig,
    PluginDataQuery, PluginFilters, SquadSynergyRow, TimelineAnalysisBundle, ValidationReport,
};
use serde_json::Value;
use std::sync::Arc;
use tauri::State;

pub struct DbState(pub Arc<OriannaDb>);

#[tauri::command]
pub async fn db_ingest_sgp_games(
    state: State<'_, DbState>,
    games: Vec<Value>,
    platform_hint: String,
) -> Result<IngestStats, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || {
        let mut bundles: Vec<MatchBundle> = Vec::with_capacity(games.len());
        for raw in &games {
            if let Ok(bundle) = parse_sgp_game_summary(raw, &platform_hint) {
                bundles.push(bundle);
            }
        }
        db.upsert_matches(&bundles).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_ingest_sgp_timeline(
    state: State<'_, DbState>,
    platform_id: String,
    game_id: i64,
    timeline: Value,
) -> Result<(), String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || {
        let summary = parse_sgp_timeline(&timeline).map_err(|e| e.to_string())?;
        db.upsert_timeline(&platform_id, game_id, &summary)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_has_timeline(
    state: State<'_, DbState>,
    platform_id: String,
    game_id: i64,
) -> Result<bool, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || {
        db.has_timeline(&platform_id, game_id)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_run_plugin_query(
    state: State<'_, DbState>,
    query: PluginDataQuery,
    players: Vec<PlayerQueryInput>,
    global_filters: Option<GlobalFilters>,
) -> Result<Vec<PlayerDataset>, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || {
        db.run_plugin_query(&query, &players, global_filters.as_ref())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_validate_plugin(config: PluginConfig) -> Result<ValidationReport, String> {
    Ok(validate_plugin_config(&config))
}

#[tauri::command]
pub async fn db_query_matches(
    state: State<'_, DbState>,
    filter: MatchListFilter,
) -> Result<MatchListPage, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || db.query_matches(&filter).map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_get_match_detail(
    state: State<'_, DbState>,
    platform_id: String,
    game_id: i64,
) -> Result<Option<MatchFullDetail>, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || {
        db.get_match_detail(&platform_id, game_id)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_get_match_timeline_analysis(
    state: State<'_, DbState>,
    platform_id: String,
    game_id: i64,
    target_puuid: Option<String>,
) -> Result<Option<TimelineAnalysisBundle>, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || {
        let detail = db
            .get_match_detail(&platform_id, game_id)
            .map_err(|e| e.to_string())?;
        Ok(detail.and_then(|d| analyze_match_timeline_bundle(&d, target_puuid.as_deref())))
    })
    .await
    .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_count_matches(
    state: State<'_, DbState>,
    puuid: String,
    filters: Option<PluginFilters>,
) -> Result<u64, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || {
        db.count_matches_matching(&puuid, filters.as_ref())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_get_squad_synergy(
    state: State<'_, DbState>,
    puuid: String,
    limit_games: Option<u32>,
    min_together: Option<u32>,
) -> Result<Vec<SquadSynergyRow>, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || {
        db.get_squad_synergy(&puuid, limit_games.unwrap_or(100), min_together.unwrap_or(2))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_get_stats(state: State<'_, DbState>) -> Result<DbStats, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || db.get_db_stats().map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_vacuum(state: State<'_, DbState>) -> Result<(), String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || db.vacuum().map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_clear_all(state: State<'_, DbState>) -> Result<(), String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || db.clear_all_matches().map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_export_json(state: State<'_, DbState>) -> Result<String, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || db.export_matches_json().map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("任务执行失败: {}", e))?
}

#[tauri::command]
pub async fn db_import_json(
    state: State<'_, DbState>,
    raw: String,
) -> Result<IngestStats, String> {
    let db = state.0.clone();
    tokio::task::spawn_blocking(move || db.import_matches_json(&raw).map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("任务执行失败: {}", e))?
}
