//! Windows single-instance guard backed by a named Win32 Mutex + Auto-Reset Event.
//!
//! When a second `orianna.exe` launches:
//! 1. Before attempting UAC self-elevation, `try_wake_existing` probes the named wake event
//!    (`Local\OriannaDesktopSingleInstanceWake`, created with a Medium-accessible DACL/SACL).
//!    If an already-running elevated instance exists, a Medium-integrity duplicate wakes it
//!    immediately without triggering elevation.
//! 2. `CreateMutexW("Local\OriannaDesktopSingleInstance")` reports `ERROR_ALREADY_EXISTS`
//!    (or `ERROR_ACCESS_DENIED` if owned by a higher-integrity process).
//! 3. The duplicate instance grants foreground permission (`AllowSetForegroundWindow(ASFW_ANY)`)
//!    and signals the primary instance's wake event so the running instance calls
//!    `show_and_focus_main` (works even when hidden in the tray, with zero risk of focusing
//!    unrelated windows titled "Orianna").
//! 4. As a fallback if the wake event is unavailable, it locates the window via `FindWindowW`
//!    and restores/focuses it with `ShowWindow(SW_RESTORE)` + `SetForegroundWindow`.
//! 5. The second instance exits cleanly without spawning WebView2 or touching SQLite.

use tauri::AppHandle;

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::OsStr;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, LocalFree, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, HANDLE,
        HWND, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
        INFINITE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, FindWindowW, IsIconic, SetForegroundWindow, ShowWindow,
        ASFW_ANY, SW_RESTORE, SW_SHOW,
    };

    const MUTEX_NAME: &str = r"Local\OriannaDesktopSingleInstance";
    const WAKE_EVENT_NAME: &str = r"Local\OriannaDesktopSingleInstanceWake";
    const MAIN_WINDOW_TITLE: &str = "Orianna";

    /// Allow SYSTEM, Administrators, and the Interactive User (same `Local\` logon session)
    /// to signal the wake event even when the primary Orianna process runs at High Integrity
    /// and a duplicate launcher starts at Medium Integrity.
    const WAKE_EVENT_SDDL: &str = "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x001F0003;;;IU)S:(ML;;NW;;;ME)";

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    struct OwnedSecurityAttributes {
        sd: PSECURITY_DESCRIPTOR,
        attrs: SECURITY_ATTRIBUTES,
    }

    impl OwnedSecurityAttributes {
        fn from_sddl(sddl: &str) -> Option<Self> {
            let wide_sddl = to_wide_null(sddl);
            let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
            let ok = unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    wide_sddl.as_ptr(),
                    SDDL_REVISION_1,
                    &mut sd,
                    ptr::null_mut(),
                )
            };
            if ok == 0 || sd.is_null() {
                return None;
            }
            Some(Self {
                sd,
                attrs: SECURITY_ATTRIBUTES {
                    nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: sd,
                    bInheritHandle: 0,
                },
            })
        }

        fn as_ptr(&self) -> *const SECURITY_ATTRIBUTES {
            &self.attrs
        }
    }

    impl Drop for OwnedSecurityAttributes {
        fn drop(&mut self) {
            if !self.sd.is_null() {
                unsafe {
                    LocalFree(self.sd);
                }
            }
        }
    }

    pub struct SingleInstanceGuard {
        mutex_handle: usize,
        wake_event: usize,
        shutdown: Arc<AtomicBool>,
        listener_thread: Mutex<Option<JoinHandle<()>>>,
    }

    impl SingleInstanceGuard {
        /// Read-only probe before self-elevation: if an Orianna instance is already running
        /// with a Medium-accessible wake event, optionally wake its main window and return `true`.
        pub fn try_wake_existing(signal_wake: bool) -> bool {
            Self::try_wake_named(WAKE_EVENT_NAME, signal_wake)
        }

        pub(crate) fn try_wake_named(wake_event_name: &str, signal_wake: bool) -> bool {
            let wide_event = to_wide_null(wake_event_name);
            let wake_handle =
                unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, wide_event.as_ptr()) };
            if wake_handle.is_null() {
                return false;
            }

            unsafe {
                if signal_wake {
                    AllowSetForegroundWindow(ASFW_ANY);
                    SetEvent(wake_handle);
                }
                CloseHandle(wake_handle);
            }
            true
        }

        /// Attempt to acquire the desktop single-instance lock.
        /// Returns `Some(guard)` for the primary instance, or `None` after signaling the
        /// already-running instance to show & focus its main window.
        pub fn acquire() -> Option<Self> {
            Self::acquire_named(MUTEX_NAME, WAKE_EVENT_NAME, true)
        }

        pub(crate) fn acquire_named(
            mutex_name: &str,
            wake_event_name: &str,
            notify_on_duplicate: bool,
        ) -> Option<Self> {
            let wide_mutex = to_wide_null(mutex_name);
            let mutex_handle: HANDLE =
                unsafe { CreateMutexW(ptr::null(), 0, wide_mutex.as_ptr()) };
            let last_err = unsafe { GetLastError() };

            if mutex_handle.is_null() {
                if last_err == ERROR_ACCESS_DENIED {
                    // An elevated primary instance already owns the mutex.
                    if notify_on_duplicate {
                        notify_existing_instance(wake_event_name);
                    }
                    return None;
                }
                // Fail open if Win32 mutex creation unexpectedly fails so the user is not locked out.
                return Some(Self {
                    mutex_handle: 0,
                    wake_event: 0,
                    shutdown: Arc::new(AtomicBool::new(false)),
                    listener_thread: Mutex::new(None),
                });
            }

            if last_err == ERROR_ALREADY_EXISTS {
                unsafe {
                    CloseHandle(mutex_handle);
                }
                if notify_on_duplicate {
                    notify_existing_instance(wake_event_name);
                }
                return None;
            }

            // Create an auto-reset event immediately so even a duplicate launch during early boot
            // latches a wakeup signal until `start_wakeup_listener` consumes it.
            let wide_event = to_wide_null(wake_event_name);
            let wake_sa = OwnedSecurityAttributes::from_sddl(WAKE_EVENT_SDDL);
            let wake_event: HANDLE = unsafe {
                let ev = CreateEventW(
                    wake_sa.as_ref().map_or(ptr::null(), |sa| sa.as_ptr()),
                    0,
                    0,
                    wide_event.as_ptr(),
                );
                if ev.is_null() && wake_sa.is_some() {
                    CreateEventW(ptr::null(), 0, 0, wide_event.as_ptr())
                } else {
                    ev
                }
            };

            Some(Self {
                mutex_handle: mutex_handle as usize,
                wake_event: wake_event as usize,
                shutdown: Arc::new(AtomicBool::new(false)),
                listener_thread: Mutex::new(None),
            })
        }

        /// Spawn a zero-CPU background thread waiting on the named Win32 event to bring the
        /// primary window (even when hidden in tray) to the foreground on duplicate launches.
        pub fn start_wakeup_listener(&self, app_handle: AppHandle) {
            if self.wake_event == 0 {
                return;
            }
            let mut slot = self.listener_thread.lock().unwrap();
            if slot.is_some() {
                return;
            }

            let event_raw = self.wake_event;
            let shutdown = self.shutdown.clone();

            let handle = std::thread::Builder::new()
                .name("orianna-single-instance-wake".into())
                .spawn(move || loop {
                    let wait_res =
                        unsafe { WaitForSingleObject(event_raw as HANDLE, INFINITE) };
                    if shutdown.load(Ordering::Acquire) {
                        break;
                    }
                    if wait_res != WAIT_OBJECT_0 {
                        break;
                    }
                    let app_clone = app_handle.clone();
                    let _ = app_handle.run_on_main_thread(move || {
                        crate::desktop_prefs::show_and_focus_main(&app_clone);
                    });
                })
                .ok();

            *slot = handle;
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            self.shutdown.store(true, Ordering::Release);
            if self.wake_event != 0 {
                unsafe {
                    SetEvent(self.wake_event as HANDLE);
                }
            }
            if let Ok(mut guard) = self.listener_thread.lock() {
                if let Some(join) = guard.take() {
                    let _ = join.join();
                }
            }
            if self.wake_event != 0 {
                unsafe {
                    CloseHandle(self.wake_event as HANDLE);
                }
            }
            if self.mutex_handle != 0 {
                unsafe {
                    CloseHandle(self.mutex_handle as HANDLE);
                }
            }
        }
    }

    /// Bring a known Win32 window handle to front reliably (handles hidden-in-tray & minimized).
    pub fn bring_hwnd_to_front(raw_hwnd: *mut core::ffi::c_void) {
        if raw_hwnd.is_null() {
            return;
        }
        let hwnd: HWND = raw_hwnd;
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            } else {
                ShowWindow(hwnd, SW_SHOW);
            }
            SetForegroundWindow(hwnd);
        }
    }

    fn notify_existing_instance(wake_event_name: &str) {
        unsafe {
            // Permit the running Orianna instance to steal foreground focus from this launcher.
            AllowSetForegroundWindow(ASFW_ANY);

            let wide_event = to_wide_null(wake_event_name);
            let wake_handle = OpenEventW(EVENT_MODIFY_STATE, 0, wide_event.as_ptr());
            if !wake_handle.is_null() {
                SetEvent(wake_handle);
                CloseHandle(wake_handle);
                return;
            }

            // Fallback: locate top-level window by title and restore/focus directly.
            let wide_title = to_wide_null(MAIN_WINDOW_TITLE);
            let hwnd = FindWindowW(ptr::null(), wide_title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn prevents_duplicate_mutex_acquisition_until_dropped() {
            let suffix = std::process::id();
            let mutex_name = format!(r"Local\OriannaUnitTestMutex_{}", suffix);
            let event_name = format!(r"Local\OriannaUnitTestWake_{}", suffix);

            assert!(
                !SingleInstanceGuard::try_wake_named(&event_name, false),
                "wake probe should report false when no primary instance holds the event"
            );

            let first = SingleInstanceGuard::acquire_named(&mutex_name, &event_name, false);
            assert!(first.is_some(), "first acquisition should succeed");
            assert!(
                first.as_ref().unwrap().wake_event != 0,
                "wake event with Medium-accessible SDDL should be created"
            );
            assert!(
                SingleInstanceGuard::try_wake_named(&event_name, false),
                "wake probe should detect active wake event"
            );

            let second = SingleInstanceGuard::acquire_named(&mutex_name, &event_name, false);
            assert!(
                second.is_none(),
                "second acquisition while first guard is held must fail"
            );

            drop(first);

            assert!(
                !SingleInstanceGuard::try_wake_named(&event_name, false),
                "wake probe should report false after primary guard is dropped"
            );

            let third = SingleInstanceGuard::acquire_named(&mutex_name, &event_name, false);
            assert!(
                third.is_some(),
                "acquisition should succeed again after guard is dropped"
            );
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct SingleInstanceGuard;

    impl SingleInstanceGuard {
        pub fn try_wake_existing(_signal_wake: bool) -> bool {
            false
        }

        pub fn acquire() -> Option<Self> {
            Some(Self)
        }

        pub fn start_wakeup_listener(&self, _app_handle: AppHandle) {}
    }

    pub fn bring_hwnd_to_front(_raw_hwnd: *mut core::ffi::c_void) {}
}

pub use imp::{bring_hwnd_to_front, SingleInstanceGuard};
