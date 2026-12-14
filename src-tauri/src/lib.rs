mod db_commands;
mod lcu;

use orianna_core::OriannaDb;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::Manager;

fn resolve_db_path(app: &tauri::App) -> Result<PathBuf, String> {
    // Match legacy `tauri-plugin-sql` (`sqlite:orianna.db`) directory (`app_config_dir`) so
    // existing v1.x user databases are transparently discovered and migrated to v2 schema.
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("无法获取配置目录: {}", e))?;
    let primary = config_dir.join("orianna.db");
    if primary.exists() {
        return Ok(primary);
    }

    if let Ok(data_dir) = app.path().app_data_dir() {
        let secondary = data_dir.join("orianna.db");
        if secondary.exists() {
            return Ok(secondary);
        }
    }

    Ok(primary)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let clients = lcu::HttpClients::new().expect("failed to initialize HTTP clients");

    tauri::Builder::default()
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_opener::init())
        .manage(clients)
        .setup(|app| {
            let db_path = resolve_db_path(app)?;
            let db = OriannaDb::open(&db_path)
                .map_err(|e| format!("初始化本地 SQLite 失败 ({:?}): {}", db_path, e))?;
            app.manage(db_commands::DbState(Arc::new(db)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            lcu::get_lcu_auth,
            lcu::lcu_request,
            lcu::rc_request,
            lcu::proxy_request,
            db_commands::db_ingest_sgp_games,
            db_commands::db_ingest_sgp_timeline,
            db_commands::db_has_timeline,
            db_commands::db_run_plugin_query,
            db_commands::db_validate_plugin,
            db_commands::db_query_matches,
            db_commands::db_get_match_detail,
            db_commands::db_count_matches,
            db_commands::db_get_squad_synergy,
            db_commands::db_get_stats,
            db_commands::db_vacuum,
            db_commands::db_clear_all,
            db_commands::db_export_json,
            db_commands::db_import_json,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
