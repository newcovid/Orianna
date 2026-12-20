mod db_commands;
mod desktop_prefs;
mod lcu;

use desktop_prefs::{show_and_focus_main, DesktopPrefsState};
use orianna_core::OriannaDb;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent};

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
            let config_dir = app
                .path()
                .app_config_dir()
                .map_err(|e| format!("无法获取配置目录: {}", e))?;
            let _ = std::fs::create_dir_all(&config_dir);

            let db_path = resolve_db_path(app)?;
            let db = OriannaDb::open(&db_path)
                .map_err(|e| format!("初始化本地 SQLite 失败 ({:?}): {}", db_path, e))?;
            app.manage(db_commands::DbState(Arc::new(db)));

            let prefs_state = DesktopPrefsState::load(&config_dir);
            let current_prefs = prefs_state.get();
            app.manage(prefs_state);

            // Build native system tray icon & menu
            let show_item = MenuItem::with_id(app, "tray_show", "打开 Orianna 主界面", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "tray_quit", "退出 Orianna", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_item, &sep, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id("orianna-tray")
                .menu(&tray_menu)
                .tooltip("Orianna - 英雄联盟对局数据分析")
                .show_menu_on_left_click(false)
                .on_menu_event(|app_handle, event| match event.id.as_ref() {
                    "tray_show" => show_and_focus_main(app_handle),
                    "tray_quit" => app_handle.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_and_focus_main(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            tray_builder.build(app)?;

            // Show main window immediately unless launched silently at Windows logon (`--autostart`)
            let launched_via_autostart = std::env::args()
                .any(|arg| arg == "--autostart" || arg == "--silent");
            if !(launched_via_autostart && current_prefs.silent_start) {
                show_and_focus_main(app.handle());
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize_to_tray = window
                    .app_handle()
                    .try_state::<DesktopPrefsState>()
                    .map(|s| s.get().minimize_to_tray)
                    .unwrap_or(true);
                if minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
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
            desktop_prefs::get_desktop_prefs,
            desktop_prefs::set_desktop_prefs,
            desktop_prefs::show_main_window,
            desktop_prefs::quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
