//! `-restart`: restart the LGTV Companion service and daemon, so they read
//! `config.json` again after a setup command changed it (plan.md decisions
//! 2026-12-11). Needed until the IPC stage, when the service writes the config itself.
//!
//! Windows: port of `LGTV Companion UI WinUI/ServiceClient.cpp` `RestartService()` and
//! `RestartDaemon()`, i.e. exactly what the WinUI app does when it applies settings.
//! Per-OS code, so it lives in the CLI (CLAUDE.md). Other OSes have nothing to restart
//! yet (the Rust service comes in Stage 2).

use serde_json::{Value, json};

/// How restarting the service went.
/// Port of: ServiceClient.h `RestartResult`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum ServiceResult {
    Restarted,
    NotInstalled,
    Failed,
    TimedOut,
}

/// How restarting the daemon went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum DaemonResult {
    /// Its window got the restart message.
    Restarted,
    /// No daemon window: `LGTVdaemon.exe -restart` was launched.
    Started,
    Failed,
}

/// Restart both and return the `-restart` output. Blocking (waits up to 30 s for the
/// service to stop), so call it from `spawn_blocking`.
pub fn restart() -> Value {
    match restart_parts() {
        Some((service, daemon)) => result_json(service, daemon),
        None => {
            json!({ "error": "Nothing to restart: LGTV Companion has no service on this system yet." })
        }
    }
}

/// Restart the service, then the daemon. None where there is nothing to restart
/// (everywhere but Windows, until the Rust service exists). Blocking, as [`restart`].
pub fn restart_parts() -> Option<(ServiceResult, DaemonResult)> {
    #[cfg(windows)]
    {
        Some((windows::restart_service(), windows::restart_daemon()))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// `{"service":{…},"daemon":{…}}` (plan.md decision 2026-12-11; texts from the WinUI app).
fn result_json(service: ServiceResult, daemon: DaemonResult) -> Value {
    let service = match service {
        ServiceResult::Restarted => json!({ "info": "Restarted." }),
        ServiceResult::NotInstalled => {
            json!({ "error": "The LGTV Companion service is not installed." })
        }
        ServiceResult::Failed => {
            json!({ "error": "The LGTV Companion service could not be restarted." })
        }
        ServiceResult::TimedOut => {
            json!({ "error": "The LGTV Companion service could not be stopped within 30 seconds." })
        }
    };
    let daemon = match daemon {
        DaemonResult::Restarted => json!({ "info": "Restarted." }),
        DaemonResult::Started => json!({ "info": "Started." }),
        DaemonResult::Failed => {
            json!({ "error": "The LGTV Companion daemon could not be started." })
        }
    };
    json!({ "service": service, "daemon": daemon })
}

/// The folder of the exe in a service's command line (`"C:\…\LGTVsvc.exe" args` or
/// unquoted), without a trailing backslash.
#[cfg_attr(not(windows), allow(dead_code))]
fn exe_folder(command_line: &str) -> Option<String> {
    let command_line = command_line.trim();
    let exe = if let Some(rest) = command_line.strip_prefix('"') {
        rest.split('"').next()?
    } else {
        // Unquoted: up to and including ".exe", else the whole text
        let lower = command_line.to_ascii_lowercase();
        match lower.find(".exe") {
            Some(at) => &command_line[..at + 4],
            None => command_line,
        }
    };
    let slash = exe.rfind(['\\', '/'])?;
    Some(exe[..slash].to_string())
}

#[cfg(windows)]
mod windows {
    use super::{DaemonResult, ServiceResult, exe_folder};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        ERROR_INSUFFICIENT_BUFFER, ERROR_SERVICE_ALREADY_RUNNING, GetLastError, HWND, LPARAM,
    };
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW, QUERY_SERVICE_CONFIGW,
        QueryServiceConfigW, QueryServiceStatusEx, SC_HANDLE, SC_MANAGER_CONNECT,
        SC_STATUS_PROCESS_INFO, SERVICE_CONTROL_STOP, SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS,
        SERVICE_START, SERVICE_STATUS, SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOPPED,
        StartServiceW,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, PostMessageW, RegisterWindowMessageW, SW_HIDE,
    };
    use windows_sys::core::BOOL;

    /// Port of: ServiceClient.cpp SERVICE_NAME, SERVICE_STOP_TIMEOUT_MS
    const SERVICE_NAME: &str = "LGTVsvc";
    const STOP_TIMEOUT: Duration = Duration::from_millis(30000);
    const STOP_POLL: Duration = Duration::from_millis(100);
    /// The daemon's window title is "LGTV Companion Daemon v<C++ version>"; lgtvcli
    /// doesn't know that version, so only the start is compared (decision 2026-12-11).
    const DAEMON_TITLE_PREFIX: &str = "LGTV Companion Daemon v";
    /// Common/common_app_define.h CUSTOM_MESSAGE_RESTART
    const RESTART_MESSAGE: &str = "LGTVC_CUSTOM_MESSAGE_RESTART";

    /// A NUL-terminated UTF-16 string for the W functions.
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// A service manager handle that is closed when dropped, like a std::unique_ptr
    /// with CloseServiceHandle as its deleter.
    struct Handle(SC_HANDLE);

    impl Handle {
        fn open(handle: SC_HANDLE) -> Option<Handle> {
            (!handle.is_null()).then_some(Handle(handle))
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from OpenSCManagerW/OpenServiceW, is not null and
            // is closed only here, once.
            unsafe { CloseServiceHandle(self.0) };
        }
    }

    fn open_service(access: u32) -> Result<Handle, ServiceResult> {
        // SAFETY: null machine and database names mean "this PC, the active database".
        let manager =
            unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
        let manager = Handle::open(manager).ok_or(ServiceResult::Failed)?;
        let name = wide(SERVICE_NAME);
        // SAFETY: `manager` is a valid handle and `name` a NUL-terminated string that
        // outlives the call.
        let service = unsafe { OpenServiceW(manager.0, name.as_ptr(), access) };
        Handle::open(service).ok_or(ServiceResult::NotInstalled)
    }

    /// The service's current state (SERVICE_STOPPED, SERVICE_RUNNING, …).
    fn current_state(service: &Handle) -> Option<u32> {
        // SAFETY: SERVICE_STATUS_PROCESS is plain data, so all-zero is a valid value.
        let mut status: SERVICE_STATUS_PROCESS = unsafe { std::mem::zeroed() };
        let mut needed = 0u32;
        // SAFETY: the buffer is `status` itself, with its exact size.
        let ok = unsafe {
            QueryServiceStatusEx(
                service.0,
                SC_STATUS_PROCESS_INFO,
                (&mut status as *mut SERVICE_STATUS_PROCESS).cast(),
                std::mem::size_of::<SERVICE_STATUS_PROCESS>() as u32,
                &mut needed,
            )
        };
        (ok != 0).then_some(status.dwCurrentState)
    }

    /// Stop the service (waiting up to 30 s), then start it.
    ///
    /// Port of: LGTV Companion UI WinUI/ServiceClient.cpp ServiceClient::RestartService()
    pub fn restart_service() -> ServiceResult {
        let service = match open_service(SERVICE_QUERY_STATUS | SERVICE_STOP | SERVICE_START) {
            Ok(service) => service,
            Err(result) => return result,
        };
        let mut result = ServiceResult::Restarted;
        if current_state(&service).is_some_and(|state| state != SERVICE_STOPPED) {
            // SAFETY: SERVICE_STATUS is plain data; the call writes into it.
            let mut unused: SERVICE_STATUS = unsafe { std::mem::zeroed() };
            // SAFETY: valid handle and a writable status struct.
            unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut unused) };
            let started = Instant::now();
            while current_state(&service).is_some_and(|state| state != SERVICE_STOPPED) {
                if started.elapsed() >= STOP_TIMEOUT {
                    result = ServiceResult::TimedOut;
                    break;
                }
                std::thread::sleep(STOP_POLL);
            }
        }
        if result == ServiceResult::Restarted {
            // SAFETY: valid handle; no arguments.
            let started = unsafe { StartServiceW(service.0, 0, std::ptr::null()) };
            // SAFETY: reads this thread's last error, set by StartServiceW.
            if started == 0 && unsafe { GetLastError() } != ERROR_SERVICE_ALREADY_RUNNING {
                result = ServiceResult::Failed;
            }
        }
        result
    }

    /// Called by EnumWindows for every top-level window; stops at the daemon's.
    /// `found` (passed as the LPARAM) receives its handle.
    unsafe extern "system" fn find_daemon(window: HWND, found: LPARAM) -> BOOL {
        let mut title = [0u16; 256];
        // SAFETY: `title` is writable for its full length.
        let length = unsafe { GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
        let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
        if title.starts_with(DAEMON_TITLE_PREFIX) {
            // SAFETY: `found` is the address of the HWND in daemon_window(), alive for
            // the whole EnumWindows call.
            unsafe { *(found as *mut HWND) = window };
            return 0; // stop enumerating
        }
        1
    }

    fn daemon_window() -> Option<HWND> {
        let mut found: HWND = std::ptr::null_mut();
        // SAFETY: the callback only writes to `found`, which outlives the call.
        unsafe { EnumWindows(Some(find_daemon), &mut found as *mut HWND as LPARAM) };
        (!found.is_null()).then_some(found)
    }

    /// Tell a running daemon to restart (it starts its scheduled task and closes);
    /// without one, run `LGTVdaemon.exe -restart` (UAC prompt), as the WinUI app does.
    ///
    /// Port of: LGTV Companion UI WinUI/ServiceClient.cpp ServiceClient::RestartDaemon()
    // PORT-NOTE: C++ ignores whether PostMessage/ShellExecute succeeded; here a failure
    // is reported ("could not be started").
    pub fn restart_daemon() -> DaemonResult {
        if let Some(window) = daemon_window() {
            let name = wide(RESTART_MESSAGE);
            // SAFETY: `name` is NUL-terminated and outlives the call.
            let message = unsafe { RegisterWindowMessageW(name.as_ptr()) };
            // SAFETY: posting a registered message with no parameters; an invalid
            // window only makes the call fail.
            let posted = message != 0 && unsafe { PostMessageW(window, message, 0, 0) } != 0;
            return if posted {
                DaemonResult::Restarted
            } else {
                DaemonResult::Failed
            };
        }
        launch_daemon_restart()
    }

    /// Run `LGTVdaemon.exe -restart` from the install folder. The exe requires admin
    /// rights, so Windows shows a UAC prompt; the elevated process then starts the
    /// daemon's scheduled task and exits. (A non-elevated process can't start that
    /// task itself: "Access is denied".)
    fn launch_daemon_restart() -> DaemonResult {
        let Some(folder) = install_folder() else {
            return DaemonResult::Failed;
        };
        let exe = wide(&format!("{folder}\\LGTVdaemon.exe"));
        let (verb, arguments, directory) = (wide("open"), wide("-restart"), wide(&folder));
        // SAFETY: all strings are NUL-terminated and outlive the call; no owner window.
        let instance = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                exe.as_ptr(),
                arguments.as_ptr(),
                directory.as_ptr(),
                SW_HIDE,
            )
        };
        // ShellExecute returns a value greater than 32 on success; declining the UAC
        // prompt makes it fail.
        if instance as isize > 32 {
            DaemonResult::Started
        } else {
            DaemonResult::Failed
        }
    }

    /// The folder of the installed service's exe (where LGTVdaemon.exe is too), read
    /// from the service manager. Replaces the WinUI app's `helpers::InstallFolder()`,
    /// which uses its own exe folder; lgtvcli isn't installed there.
    fn install_folder() -> Option<String> {
        let service = open_service(SERVICE_QUERY_CONFIG).ok()?;
        let mut needed = 0u32;
        // SAFETY: asking for the size only (null buffer, size 0).
        unsafe { QueryServiceConfigW(service.0, std::ptr::null_mut(), 0, &mut needed) };
        // SAFETY: reads this thread's last error.
        if unsafe { GetLastError() } != ERROR_INSUFFICIENT_BUFFER || needed == 0 {
            return None;
        }
        // u64 elements keep the buffer 8-byte aligned, as the struct needs.
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
        let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        // SAFETY: `buffer` is at least `needed` bytes, aligned for the struct, and
        // outlives the call.
        if unsafe { QueryServiceConfigW(service.0, config, needed, &mut needed) } == 0 {
            return None;
        }
        // SAFETY: on success the struct is filled in; lpBinaryPathName points to a
        // NUL-terminated string inside `buffer` (or is null).
        let path = unsafe { (*config).lpBinaryPathName };
        if path.is_null() {
            return None;
        }
        // SAFETY: `path` is a NUL-terminated UTF-16 string inside `buffer`.
        let text = unsafe {
            let length = (0..).take_while(|&i| *path.add(i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(path, length))
        };
        exe_folder(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_per_part() {
        assert_eq!(
            result_json(ServiceResult::Restarted, DaemonResult::Restarted).to_string(),
            r#"{"daemon":{"info":"Restarted."},"service":{"info":"Restarted."}}"#
        );
        assert_eq!(
            result_json(ServiceResult::NotInstalled, DaemonResult::Failed).to_string(),
            r#"{"daemon":{"error":"The LGTV Companion daemon could not be started."},"service":{"error":"The LGTV Companion service is not installed."}}"#
        );
        let timed_out = result_json(ServiceResult::TimedOut, DaemonResult::Started);
        assert_eq!(
            timed_out["service"]["error"],
            "The LGTV Companion service could not be stopped within 30 seconds."
        );
        assert_eq!(timed_out["daemon"]["info"], "Started.");
        assert_eq!(
            result_json(ServiceResult::Failed, DaemonResult::Started)["service"]["error"],
            "The LGTV Companion service could not be restarted."
        );
    }

    #[test]
    fn service_exe_folder() {
        assert_eq!(
            exe_folder(r#""C:\Program Files\LGTV Companion\LGTVsvc.exe""#).as_deref(),
            Some(r"C:\Program Files\LGTV Companion")
        );
        assert_eq!(
            exe_folder(r#""C:\Program Files\LGTV Companion\LGTVsvc.exe" -arg"#).as_deref(),
            Some(r"C:\Program Files\LGTV Companion")
        );
        assert_eq!(
            exe_folder(r"C:\Apps\LGTVC\LGTVsvc.EXE -x").as_deref(),
            Some(r"C:\Apps\LGTVC")
        );
        assert_eq!(exe_folder("LGTVsvc.exe"), None);
        assert_eq!(exe_folder(""), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn nothing_to_restart_elsewhere() {
        assert_eq!(
            restart().to_string(),
            r#"{"error":"Nothing to restart: LGTV Companion has no service on this system yet."}"#
        );
    }
}
