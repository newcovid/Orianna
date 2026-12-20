//! Windows single-instance guard backed by a named Win32 Mutex + Auto-Reset Event.
//!
//! When a second `orianna.exe` launches:
//! 1. `CreateMutexW("Local\\OriannaDesktopSingleInstance")` reports `ERROR_ALREADY_EXISTS`.
//! 2. The second instance grants foreground permission (`AllowSetForegroundWindow(ASFW_ANY)`)
//!    and signals the primary instance's named Win32 event (`Local\\OriannaDesktopSingleInstanceWake`)
//!    so the running instance calls `show_and_focus_main` (works even when hidden in the tray,
//!    with zero risk of focusing unrelated windows titled "Orianna").
//! 3. As a fallback if the wakeup event is unavailable, it locates the window via `FindWindowW`
//!    and restores/focuses it with `ShowWindow(SW_RESTORE)` + `SetForegroundWindow`.
//! 4. The second instance exits cleanly without spawning WebView2 or touching SQLite.

use tauri::AppHandle;

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, WAIT_OBJECT_0,
    };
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

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub struct SingleInstanceGuard {
        mutex_handle: usize,
        wake_event: usize,
        shutdown: Arc<AtomicBool>,
        listener_thread: Mutex<Option<JoinHandle<()>>>,
    }

    impl SingleInstanceGuard {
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
            if mutex_handle.is_null() {
                // Fail open if Win32 mutex creation unexpectedly fails so the user is not locked out.
                return Some(Self {
                    mutex_handle: 0,
                    wake_event: 0,
                    shutdown: Arc::new(AtomicBool::new(false)),
                    listener_thread: Mutex::new(None),
                });
            }

            let last_err = unsafe { GetLastError() };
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
            let wake_event: HANDLE =
                unsafe { CreateEventW(ptr::null(), 0, 0, wide_event.as_ptr()) };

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

            let first = SingleInstanceGuard::acquire_named(&mutex_name, &event_name, false);
            assert!(first.is_some(), "first acquisition should succeed");

            let second = SingleInstanceGuard::acquire_named(&mutex_name, &event_name, false);
            assert!(
                second.is_none(),
                "second acquisition while first guard is held must fail"
            );

            drop(first);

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
        pub fn acquire() -> Option<Self> {
            Some(Self)
        }

        pub fn start_wakeup_listener(&self, _app_handle: AppHandle) {}
    }

    pub fn bring_hwnd_to_front(_raw_hwnd: *mut core::ffi::c_void) {}
}

pub use imp::{bring_hwnd_to_front, SingleInstanceGuard};
