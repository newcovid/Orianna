//! Native desktop preferences: Windows Registry Run autostart (zero Task Scheduler),
//! silent startup to system tray (`--autostart`), and close-to-tray behavior.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopPrefs {
    pub auto_start: bool,
    pub silent_start: bool,
    pub minimize_to_tray: bool,
}

impl Default for DesktopPrefs {
    fn default() -> Self {
        Self {
            auto_start: false,
            silent_start: true,
            minimize_to_tray: true,
        }
    }
}

pub struct DesktopPrefsState {
    pub path: PathBuf,
    pub prefs: Arc<Mutex<DesktopPrefs>>,
}

impl DesktopPrefsState {
    pub fn load(config_dir: &Path) -> Self {
        let path = config_dir.join("desktop_prefs.json");
        let mut prefs = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<DesktopPrefs>(&raw).ok())
            .unwrap_or_default();

        // Reconcile autostart & silent flag with actual Windows HKCU\...\Run registry state
        if let Some((reg_enabled, reg_silent)) = read_windows_autostart_state() {
            prefs.auto_start = reg_enabled;
            if reg_enabled {
                prefs.silent_start = reg_silent;
            }
        }

        Self {
            path,
            prefs: Arc::new(Mutex::new(prefs)),
        }
    }

    pub fn get(&self) -> DesktopPrefs {
        let mut guard = self.prefs.lock().unwrap();
        if let Some((reg_enabled, reg_silent)) = read_windows_autostart_state() {
            guard.auto_start = reg_enabled;
            if reg_enabled {
                guard.silent_start = reg_silent;
            }
        }
        guard.clone()
    }

    pub fn update(&self, next: DesktopPrefs) -> Result<DesktopPrefs, String> {
        apply_windows_autostart(next.auto_start, next.silent_start)?;

        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let serialized = serde_json::to_string_pretty(&next)
            .map_err(|e| format!("序列化桌面偏好失败: {}", e))?;
        std::fs::write(&self.path, serialized)
            .map_err(|e| format!("保存桌面偏好失败: {}", e))?;

        let mut guard = self.prefs.lock().unwrap();
        *guard = next.clone();
        Ok(next)
    }
}

#[cfg(windows)]
const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const RUN_VALUE_NAME: &str = "Orianna";

#[cfg(windows)]
fn read_windows_autostart_state() -> Option<(bool, bool)> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run_key = hkcu.open_subkey(RUN_SUBKEY).ok()?;
    match run_key.get_value::<String, _>(RUN_VALUE_NAME) {
        Ok(val) if !val.trim().is_empty() => {
            let silent = val.contains("--autostart") || val.contains("--silent");
            Some((true, silent))
        }
        _ => Some((false, true)),
    }
}

#[cfg(not(windows))]
fn read_windows_autostart_state() -> Option<(bool, bool)> {
    None
}

#[cfg(windows)]
fn apply_windows_autostart(enabled: bool, silent: bool) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run_key, _) = hkcu
        .create_subkey_with_flags(RUN_SUBKEY, KEY_SET_VALUE)
        .map_err(|e| format!("无法打开 Windows 启动项注册表: {}", e))?;

    if !enabled {
        let _ = run_key.delete_value(RUN_VALUE_NAME);
        return Ok(());
    }

    let exe_path = std::env::current_exe()
        .map_err(|e| format!("无法定位当前程序路径: {}", e))?;
    let exe_str = crate::elevation::normalize_windows_path_str(&exe_path.to_string_lossy());
    let cmd = if silent {
        format!("\"{}\" --autostart", exe_str)
    } else {
        format!("\"{}\"", exe_str)
    };

    run_key
        .set_value(RUN_VALUE_NAME, &cmd)
        .map_err(|e| format!("写入 Windows 开机自启注册表失败: {}", e))?;

    // Clear any stale Compatibility `RUNASADMIN` entry that would block `HKCU\...\Run` at logon.
    crate::elevation::strip_runasadmin_compat_layer();
    Ok(())
}

#[cfg(not(windows))]
fn apply_windows_autostart(_enabled: bool, _silent: bool) -> Result<(), String> {
    Ok(())
}

pub fn show_and_focus_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        #[cfg(windows)]
        {
            if let Ok(hwnd) = win.hwnd() {
                crate::single_instance::bring_hwnd_to_front(hwnd.0);
            }
        }
    }
}

#[tauri::command]
pub fn get_desktop_prefs(state: State<'_, DesktopPrefsState>) -> DesktopPrefs {
    state.get()
}

#[tauri::command]
pub fn set_desktop_prefs(
    state: State<'_, DesktopPrefsState>,
    prefs: DesktopPrefs,
) -> Result<DesktopPrefs, String> {
    state.update(prefs)
}

#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    show_and_focus_main(&app);
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}
