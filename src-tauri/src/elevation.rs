//! Windows self-elevation bootstrap so Orianna can launch from native `HKCU\...\Run`
//! at Medium Integrity (bypassing Windows' `ERROR_ELEVATION_REQUIRED` block on logon)
//! and then transparently elevate itself via `ShellExecuteW("runas")` to read elevated
//! Tencent WeGame / LeagueClientUx command-line auth parameters.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevationOutcome {
    /// Proceed with launching the application in the current process.
    Continue,
    /// An elevated child instance was spawned successfully; current bootstrap process must exit.
    RelaunchedElevated,
}

const ELEVATION_ATTEMPTED_FLAG: &str = "--elevation-attempted";
const NO_ELEVATE_FLAG: &str = "--no-elevate";
const FORCE_ELEVATE_FLAG: &str = "--elevate";

#[derive(Debug, Clone, PartialEq, Eq)]
enum CompatLayerEdit {
    Unchanged,
    DeleteValue,
    SetValue(String),
}

fn should_attempt_elevation(is_elevated: bool, is_debug_build: bool, args: &[String]) -> bool {
    if is_elevated {
        return false;
    }
    if args
        .iter()
        .any(|a| a == ELEVATION_ATTEMPTED_FLAG || a == NO_ELEVATE_FLAG)
    {
        return false;
    }
    if is_debug_build {
        return args.iter().any(|a| a == FORCE_ELEVATE_FLAG);
    }
    true
}

/// Quote a single command-line argument following Win32 `CommandLineToArgvW` rules.
fn quote_win32_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.chars().any(|c| c == ' ' || c == '\t' || c == '"') {
        return arg.to_string();
    }

    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            for _ in 0..(backslashes * 2 + 1) {
                out.push('\\');
            }
            out.push('"');
            backslashes = 0;
        } else {
            for _ in 0..backslashes {
                out.push('\\');
            }
            backslashes = 0;
            out.push(ch);
        }
    }
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

fn build_relaunch_params(args: &[String]) -> String {
    let mut parts: Vec<String> = args.iter().map(|a| quote_win32_arg(a)).collect();
    if !args.iter().any(|a| a == ELEVATION_ATTEMPTED_FLAG) {
        parts.push(ELEVATION_ATTEMPTED_FLAG.to_string());
    }
    parts.join(" ")
}

fn strip_runasadmin_flag(raw: &str) -> CompatLayerEdit {
    let tokens: Vec<&str> = raw.split_whitespace().collect();
    let has_runasadmin = tokens.iter().any(|t| t.eq_ignore_ascii_case("RUNASADMIN"));
    if !has_runasadmin {
        return CompatLayerEdit::Unchanged;
    }

    let had_tilde = tokens.first().copied() == Some("~");
    let remaining: Vec<&str> = tokens
        .into_iter()
        .filter(|t| *t != "~" && !t.eq_ignore_ascii_case("RUNASADMIN"))
        .collect();

    if remaining.is_empty() {
        CompatLayerEdit::DeleteValue
    } else if had_tilde {
        CompatLayerEdit::SetValue(format!("~ {}", remaining.join(" ")))
    } else {
        CompatLayerEdit::SetValue(remaining.join(" "))
    }
}

pub fn normalize_windows_path_str(raw: &str) -> String {
    raw.strip_prefix(r"\\?\").unwrap_or(raw).to_string()
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::OsStr;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE};
    use winreg::RegKey;

    const APPCOMPAT_LAYERS_SUBKEY: &str =
        r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";

    fn to_wide_null(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    pub fn is_process_elevated() -> bool {
        unsafe {
            let mut token: HANDLE = ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0
                || token.is_null()
            {
                return false;
            }

            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut returned_len: u32 = 0;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                (&mut elevation as *mut TOKEN_ELEVATION).cast(),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut returned_len,
            );
            CloseHandle(token);

            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    pub fn ensure_elevated_if_needed() -> ElevationOutcome {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let elevated = is_process_elevated();
        if !should_attempt_elevation(elevated, cfg!(debug_assertions), &args) {
            return ElevationOutcome::Continue;
        }

        let Ok(exe_path) = std::env::current_exe() else {
            return ElevationOutcome::Continue;
        };

        let verb_w = to_wide_null(OsStr::new("runas"));
        let file_w = to_wide_null(exe_path.as_os_str());
        let params_str = build_relaunch_params(&args);
        let params_w = to_wide_null(OsStr::new(&params_str));
        let work_dir_w = exe_path.parent().map(|p| to_wide_null(p.as_os_str()));

        let is_silent = args
            .iter()
            .any(|a| a == "--autostart" || a == "--silent");
        let show_cmd = if is_silent { SW_HIDE } else { SW_SHOWNORMAL };

        let result = unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                verb_w.as_ptr(),
                file_w.as_ptr(),
                params_w.as_ptr(),
                work_dir_w
                    .as_ref()
                    .map_or(ptr::null(), |buf| buf.as_ptr()),
                show_cmd,
            )
        };

        // Per Win32 ShellExecuteW docs, any return value > 32 indicates the elevated process
        // was launched successfully. Values <= 32 (e.g. user clicked "No" on UAC) gracefully
        // fall back to continuing in standard Medium Integrity mode.
        if (result as isize) > 32 {
            ElevationOutcome::RelaunchedElevated
        } else {
            ElevationOutcome::Continue
        }
    }

    /// Removes any Windows Compatibility `RUNASADMIN` flag for the current executable in both
    /// `HKCU` and `HKLM` `AppCompatFlags\Layers`. Leaving `RUNASADMIN` set causes Explorer's
    /// Medium-Integrity logon runner to silently fail (`PID 0` / `ERROR_ELEVATION_REQUIRED`)
    /// when executing `HKCU\...\Run`.
    pub fn strip_runasadmin_compat_layer() {
        let Ok(exe_path) = std::env::current_exe() else {
            return;
        };
        let target_norm = normalize_windows_path_str(&exe_path.to_string_lossy());

        for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            let Ok(key) =
                RegKey::predef(root).open_subkey_with_flags(APPCOMPAT_LAYERS_SUBKEY, KEY_READ | KEY_SET_VALUE)
            else {
                continue;
            };

            let matching_entries: Vec<(String, String)> = key
                .enum_values()
                .filter_map(|item| item.ok())
                .filter_map(|(name, value)| {
                    let norm_name = normalize_windows_path_str(&name);
                    if norm_name.eq_ignore_ascii_case(&target_norm) {
                        let raw = value.to_string();
                        Some((name, raw))
                    } else {
                        None
                    }
                })
                .collect();

            for (value_name, raw_flags) in matching_entries {
                match strip_runasadmin_flag(&raw_flags) {
                    CompatLayerEdit::Unchanged => {}
                    CompatLayerEdit::DeleteValue => {
                        let _ = key.delete_value(&value_name);
                    }
                    CompatLayerEdit::SetValue(updated) => {
                        let _ = key.set_value(&value_name, &updated);
                    }
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn is_process_elevated() -> bool {
        true
    }

    pub fn ensure_elevated_if_needed() -> ElevationOutcome {
        ElevationOutcome::Continue
    }

    pub fn strip_runasadmin_compat_layer() {}
}

pub use imp::{ensure_elevated_if_needed, is_process_elevated, strip_runasadmin_compat_layer};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevation_decision_respects_loop_guard_and_build_mode() {
        assert!(!should_attempt_elevation(true, false, &[]));
        assert!(should_attempt_elevation(false, false, &[]));
        assert!(should_attempt_elevation(
            false,
            false,
            &["--autostart".into()]
        ));
        assert!(!should_attempt_elevation(
            false,
            false,
            &["--autostart".into(), "--elevation-attempted".into()]
        ));
        assert!(!should_attempt_elevation(
            false,
            false,
            &["--no-elevate".into()]
        ));
        assert!(!should_attempt_elevation(false, true, &[]));
        assert!(should_attempt_elevation(
            false,
            true,
            &["--elevate".into()]
        ));
    }

    #[test]
    fn relaunch_params_preserve_autostart_and_quote_safely() {
        assert_eq!(
            build_relaunch_params(&["--autostart".into()]),
            "--autostart --elevation-attempted"
        );
        assert_eq!(
            build_relaunch_params(&["--path".into(), r#"C:\My Dir\foo"bar\"#.into()]),
            r#"--path "C:\My Dir\foo\"bar\\" --elevation-attempted"#
        );
        assert_eq!(
            build_relaunch_params(&["--elevation-attempted".into()]),
            "--elevation-attempted"
        );
    }

    #[test]
    fn strip_runasadmin_preserves_other_compat_flags() {
        assert_eq!(
            strip_runasadmin_flag("~ RUNASADMIN"),
            CompatLayerEdit::DeleteValue
        );
        assert_eq!(
            strip_runasadmin_flag("RUNASADMIN"),
            CompatLayerEdit::DeleteValue
        );
        assert_eq!(
            strip_runasadmin_flag("~ HIGHDPIAWARE RUNASADMIN"),
            CompatLayerEdit::SetValue("~ HIGHDPIAWARE".into())
        );
        assert_eq!(
            strip_runasadmin_flag("~ HIGHDPIAWARE"),
            CompatLayerEdit::Unchanged
        );
    }
}
