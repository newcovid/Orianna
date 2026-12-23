mod db_commands;
mod desktop_prefs;
mod elevation;
mod hub_sync;
mod lcu;
mod single_instance;

use desktop_prefs::{show_and_focus_main, DesktopPrefsState};
use hub_sync::HubSyncLock;
use orianna_core::OriannaDb;
use single_instance::SingleInstanceGuard;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent, Wry};

const TRAY_ID: &str = "orianna-tray";

pub struct TrayMenuState {
    pub status_item: MenuItem<Wry>,
}

#[tauri::command]
fn update_tray_status(
    app: AppHandle,
    tray_state: State<'_, TrayMenuState>,
    tooltip: String,
    status_text: String,
) -> Result<(), String> {
    let clean_tooltip = tooltip.trim();
    if !clean_tooltip.is_empty() {
        if let Some(tray) = app.tray_by_id(TRAY_ID) {
            tray.set_tooltip(Some(clean_tooltip))
                .map_err(|e| format!("更新托盘提示失败: {}", e))?;
        }
    }

    let clean_status = status_text.trim();
    if !clean_status.is_empty() {
        tray_state
            .status_item
            .set_text(clean_status)
            .map_err(|e| format!("更新托盘状态菜单失败: {}", e))?;
    }

    Ok(())
}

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
    let launched_via_autostart = std::env::args()
        .any(|arg| arg == "--autostart" || arg == "--silent");

    // Fast-path before UAC self-elevation: if an elevated Orianna instance is already running,
    // wake its main window (for manual launches) and exit immediately with zero UAC prompt.
    if SingleInstanceGuard::try_wake_existing(!launched_via_autostart) {
        return;
    }

    // Self-elevate on Windows release launches so `HKCU\...\Run` can start Orianna at Medium
    // Integrity on logon and Orianna then transparently elevates itself to read elevated
    // LeagueClientUx command-line auth parameters.
    if let elevation::ElevationOutcome::RelaunchedElevated = elevation::ensure_elevated_if_needed() {
        return;
    }

    // Automatically remove any stale Compatibility `RUNASADMIN` flag that blocks `HKCU\...\Run`.
    if elevation::is_process_elevated() {
        elevation::strip_runasadmin_compat_layer();
    }

    // Enforce single-instance desktop process on Windows before opening WebView2 or SQLite.
    // If another instance is already running, it is signaled to show/focus its main window
    // (even if hidden in the tray) and this duplicate instance exits cleanly.
    let Some(single_instance_guard) = SingleInstanceGuard::acquire() else {
        return;
    };

    let clients = lcu::HttpClients::new().expect("failed to initialize HTTP clients");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(single_instance_guard)
        .manage(clients)
        .manage(HubSyncLock::new())
        .setup(|app| {
            app.state::<SingleInstanceGuard>()
                .start_wakeup_listener(app.handle().clone());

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

            // Build native system tray icon & dynamic status menu
            let status_item = MenuItem::with_id(
                app,
                "tray_status",
                "状态：等待英雄联盟客户端...",
                false,
                None::<&str>,
            )?;
            let sep_top = PredefinedMenuItem::separator(app)?;
            let show_item =
                MenuItem::with_id(app, "tray_show", "打开 Orianna 主界面", true, None::<&str>)?;
            let sync_item =
                MenuItem::with_id(app, "tray_sync", "立即同步当前战绩", true, None::<&str>)?;
            let sep_bottom = PredefinedMenuItem::separator(app)?;
            let quit_item =
                MenuItem::with_id(app, "tray_quit", "退出 Orianna", true, None::<&str>)?;
            let tray_menu = Menu::with_items(
                app,
                &[
                    &status_item,
                    &sep_top,
                    &show_item,
                    &sync_item,
                    &sep_bottom,
                    &quit_item,
                ],
            )?;
            app.manage(TrayMenuState { status_item });

            let mut tray_builder = TrayIconBuilder::with_id(TRAY_ID)
                .menu(&tray_menu)
                .tooltip("Orianna - 等待英雄联盟客户端")
                .show_menu_on_left_click(false)
                .on_menu_event(|app_handle, event| match event.id.as_ref() {
                    "tray_show" => show_and_focus_main(app_handle),
                    "tray_sync" => {
                        let _ = app_handle.emit("orianna://tray-sync", ());
                    }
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
            db_commands::db_get_match_timeline_analysis,
            db_commands::db_count_matches,
            db_commands::db_get_squad_synergy,
            db_commands::db_get_stats,
            db_commands::db_vacuum,
            db_commands::db_clear_all,
            db_commands::db_export_json,
            db_commands::db_import_json,
            hub_sync::hub_sync_status,
            hub_sync::hub_test_connection,
            hub_sync::hub_sync_flush,
            desktop_prefs::get_desktop_prefs,
            desktop_prefs::set_desktop_prefs,
            desktop_prefs::show_main_window,
            desktop_prefs::quit_app,
            update_tray_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
