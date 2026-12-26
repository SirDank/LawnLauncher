// LawnLauncher — x64 Rust dinput8.dll Proxy Chain-Loader
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

pub mod manifest;

pub use manifest::{
    proxy_status_path_for_log, verify_dll_digest, write_proxy_status_report, CompanionDllSpec,
    LaunchManifest, LoadTiming, ProxyDllFailure, ProxyError, ProxyStatusReport, ServerBackendKind,
    ServerBackendSpec, LAUNCH_MANIFEST_FILENAME, PROXY_STATUS_FILENAME,
};

pub const MAX_PROXY_LOG_BYTES: u64 = 1024 * 1024; // 1 MiB rotation threshold

/// Rotates `log_path` to `<log_path>.1` when it reaches or exceeds `max_bytes`.
pub fn rotate_log_if_oversized(log_path: &std::path::Path, max_bytes: u64) {
    if let Ok(meta) = std::fs::metadata(log_path) {
        if meta.len() >= max_bytes {
            let mut backup_os = log_path.as_os_str().to_os_string();
            backup_os.push(".1");
            let backup_path = std::path::PathBuf::from(backup_os);
            let _ = std::fs::remove_file(&backup_path);
            let _ = std::fs::rename(log_path, &backup_path);
        }
    }
}

#[cfg(all(windows, not(test)))]
mod win32_proxy {
    use crate::manifest::{
        verify_dll_digest, write_proxy_status_report, LaunchManifest, LoadTiming, ProxyDllFailure,
        ProxyStatusReport, LAUNCH_MANIFEST_FILENAME,
    };
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::fs::OpenOptions;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex, Once, OnceLock};
    use std::thread;
    use std::time::Duration;
    use windows_sys::core::HRESULT;
    use windows_sys::Win32::Foundation::{GetLastError, BOOL, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{
        DisableThreadLibraryCalls, GetModuleFileNameW, GetProcAddress, LoadLibraryW,
    };
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    use windows_sys::Win32::System::Threading::CreateThread;

    const PATH_BUF_LEN: usize = 4096;
    const E_FAIL_HR: HRESULT = -2147467259; // 0x80004005
    const S_FALSE_HR: HRESULT = 1;
    const DLL_PROCESS_ATTACH: u32 = 1;
    const DLL_PROCESS_DETACH: u32 = 0;

    type DirectInput8CreateFn = unsafe extern "system" fn(
        hinst: HMODULE,
        dw_version: u32,
        riidltf: *const c_void,
        ppv_out: *mut *mut c_void,
        punk_outer: *mut c_void,
    ) -> HRESULT;

    type DllNoArgFn = unsafe extern "system" fn() -> HRESULT;
    type DllGetClassObjectFn = unsafe extern "system" fn(
        rclsid: *const c_void,
        riid: *const c_void,
        ppv: *mut *mut c_void,
    ) -> HRESULT;
    type GetdfDIJoystickFn = unsafe extern "system" fn() -> *const c_void;

    struct SystemDInput8 {
        direct_input8_create: Option<DirectInput8CreateFn>,
        dll_can_unload_now: Option<DllNoArgFn>,
        dll_get_class_object: Option<DllGetClassObjectFn>,
        dll_register_server: Option<DllNoArgFn>,
        dll_unregister_server: Option<DllNoArgFn>,
        get_df_di_joystick: Option<GetdfDIJoystickFn>,
    }

    // Exported function pointers from System32\dinput8.dll remain valid for process lifetime.
    unsafe impl Send for SystemDInput8 {}
    unsafe impl Sync for SystemDInput8 {}

    static PROXY_HMODULE: OnceLock<usize> = OnceLock::new();
    static SYSTEM_DINPUT8: OnceLock<Option<SystemDInput8>> = OnceLock::new();
    static CHAIN_INIT: Once = Once::new();
    static LOG_LOCK: Mutex<()> = Mutex::new(());

    thread_local! {
        static IN_CHAIN_INIT: Cell<bool> = const { Cell::new(false) };
    }

    struct ChainInitGuard;

    impl ChainInitGuard {
        fn enter() -> Option<Self> {
            IN_CHAIN_INIT.with(|flag| {
                if flag.get() {
                    None
                } else {
                    flag.set(true);
                    Some(Self)
                }
            })
        }
    }

    impl Drop for ChainInitGuard {
        fn drop(&mut self) {
            IN_CHAIN_INIT.with(|flag| flag.set(false));
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn append_log(log_path: &Path, line: &str) {
        let _guard = LOG_LOCK.lock().ok();
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        crate::rotate_log_if_oversized(log_path, crate::MAX_PROXY_LOG_BYTES);
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
            let _ = writeln!(file, "[dinput8-proxy] {line}");
        }
    }

    /// Lazily resolves %SystemRoot%\System32\dinput8.dll and its exports OUTSIDE DllMain
    /// to strictly obey Windows loader-lock rules.
    fn resolve_system_dinput8() -> Option<SystemDInput8> {
        let mut buf = vec![0u16; PATH_BUF_LEN];
        // SAFETY: Win32 GetSystemDirectoryW writes at most PATH_BUF_LEN UTF-16 code units into `buf`.
        let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), PATH_BUF_LEN as u32) } as usize;
        if len == 0 || len >= buf.len() {
            return None;
        }
        let sys_dir = String::from_utf16_lossy(&buf[..len]);
        let full_path = format!("{sys_dir}\\dinput8.dll");
        let wide = to_wide_null(&full_path);

        // SAFETY: `wide` is NUL-terminated UTF-16 path to System32\dinput8.dll; called outside DllMain.
        let module = unsafe { LoadLibraryW(wide.as_ptr()) };
        if module.is_null() {
            return None;
        }

        // SAFETY: Export names are NUL-terminated ASCII and signatures match System32\dinput8.dll.
        unsafe {
            let resolve = |name: &[u8]| GetProcAddress(module, name.as_ptr());
            Some(SystemDInput8 {
                direct_input8_create: resolve(b"DirectInput8Create\0")
                    .map(|p| std::mem::transmute::<_, DirectInput8CreateFn>(p)),
                dll_can_unload_now: resolve(b"DllCanUnloadNow\0")
                    .map(|p| std::mem::transmute::<_, DllNoArgFn>(p)),
                dll_get_class_object: resolve(b"DllGetClassObject\0")
                    .map(|p| std::mem::transmute::<_, DllGetClassObjectFn>(p)),
                dll_register_server: resolve(b"DllRegisterServer\0")
                    .map(|p| std::mem::transmute::<_, DllNoArgFn>(p)),
                dll_unregister_server: resolve(b"DllUnregisterServer\0")
                    .map(|p| std::mem::transmute::<_, DllNoArgFn>(p)),
                get_df_di_joystick: resolve(b"GetdfDIJoystick\0")
                    .map(|p| std::mem::transmute::<_, GetdfDIJoystickFn>(p)),
            })
        }
    }

    fn system_dinput8() -> Option<&'static SystemDInput8> {
        SYSTEM_DINPUT8.get_or_init(resolve_system_dinput8).as_ref()
    }

    fn current_dll_or_exe_dir() -> Option<PathBuf> {
        let mut buf = vec![0u16; PATH_BUF_LEN];
        let hmod = PROXY_HMODULE
            .get()
            .map(|&raw| raw as HMODULE)
            .unwrap_or(std::ptr::null_mut());
        // SAFETY: Queries proxy DLL (or process executable) path into UTF-16 buffer.
        let len =
            unsafe { GetModuleFileNameW(hmod, buf.as_mut_ptr(), PATH_BUF_LEN as u32) } as usize;
        if len == 0 || len >= buf.len() {
            return None;
        }
        let path = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
        path.parent().map(Path::to_path_buf)
    }

    fn record_required_failure(
        status: &Arc<Mutex<ProxyStatusReport>>,
        log_path: &Path,
        id: &str,
        dll_path: &str,
        reason: String,
    ) {
        if let Ok(mut guard) = status.lock() {
            guard.ok = false;
            guard.failures.push(ProxyDllFailure {
                id: id.to_string(),
                dll_path: dll_path.to_string(),
                reason,
                required: true,
            });
            let _ = write_proxy_status_report(log_path, &guard);
        }
    }

    fn load_verified_dll(
        id: &str,
        dll_path: &str,
        expected_sha256: &str,
        required: bool,
        log_path: &Path,
        status: &Arc<Mutex<ProxyStatusReport>>,
    ) {
        let path = Path::new(dll_path);
        match verify_dll_digest(path, expected_sha256) {
            Ok(()) => {
                let wide = to_wide_null(dll_path);
                // SAFETY: `wide` is a NUL-terminated UTF-16 path verified by SHA-256 above.
                let handle = unsafe { LoadLibraryW(wide.as_ptr()) };
                if handle.is_null() {
                    // SAFETY: Called immediately after LoadLibraryW failure on the same thread.
                    let win32_err = unsafe { GetLastError() };
                    let msg =
                        format!("LoadLibraryW failed for {dll_path} (Win32 error {win32_err})");
                    append_log(log_path, &msg);
                    if required {
                        record_required_failure(status, log_path, id, dll_path, msg);
                    }
                } else {
                    append_log(log_path, &format!("Loaded verified DLL: {dll_path}"));
                }
            }
            Err(err) => {
                let msg = format!("Blocked DLL load ({dll_path}): {err}");
                append_log(log_path, &msg);
                if required {
                    record_required_failure(status, log_path, id, dll_path, msg);
                }
            }
        }
    }

    fn initialize_chain_loader() {
        // Prevent same-thread re-entrant initialization if a loaded backend DLL calls
        // DirectInput8Create during its own DllMain / MinHook setup (avoids Once deadlock),
        // while allowing other threads to block until CHAIN_INIT finishes.
        let Some(_reentrancy_guard) = ChainInitGuard::enter() else {
            return;
        };
        // Ensure System32\dinput8.dll exports are resolved BEFORE any backend DLL hooks them.
        let _ = system_dinput8();
        CHAIN_INIT.call_once(|| {
            let Some(game_dir) = current_dll_or_exe_dir() else {
                return;
            };
            let manifest_path = game_dir.join(LAUNCH_MANIFEST_FILENAME);
            let fallback_log = game_dir.join("dinput8-proxy.log");
            let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
                // Pure pass-through mode when no launch manifest exists.
                return;
            };
            let manifest = match serde_json::from_str::<LaunchManifest>(&raw) {
                Ok(m) => m,
                Err(err) => {
                    append_log(
                        &fallback_log,
                        &format!("Malformed launch_manifest.json: {err}"),
                    );
                    return;
                }
            };
            let log_path = if manifest.log_path.trim().is_empty() {
                fallback_log
            } else {
                PathBuf::from(&manifest.log_path)
            };
            let status_report = Arc::new(Mutex::new(ProxyStatusReport {
                session_id: manifest.session_id.clone(),
                mode: manifest.mode.clone(),
                ok: true,
                failures: Vec::new(),
            }));
            if let Ok(guard) = status_report.lock() {
                let _ = write_proxy_status_report(&log_path, &guard);
            }

            append_log(
                &log_path,
                &format!(
                    "Session {} initializing (mode={})",
                    manifest.session_id, manifest.mode
                ),
            );

            if let Err(err) = manifest.validate() {
                let msg = format!("Manifest rejected: {err}");
                append_log(&log_path, &msg);
                record_required_failure(
                    &status_report,
                    &log_path,
                    "launch_manifest",
                    &manifest_path.to_string_lossy(),
                    msg,
                );
                return;
            }

            if let Some(backend) = manifest.server_backend.clone() {
                let backend_id = format!("{:?}", backend.kind).to_ascii_lowercase();
                append_log(
                    &log_path,
                    &format!("Loading exclusive server backend: {:?}", backend.kind),
                );
                load_verified_dll(
                    &backend_id,
                    &backend.dll_path,
                    &backend.expected_sha256,
                    true,
                    &log_path,
                    &status_report,
                );
            }

            for companion in manifest.companions {
                match companion.load_timing {
                    LoadTiming::Immediate => {
                        load_verified_dll(
                            &companion.id,
                            &companion.dll_path,
                            &companion.expected_sha256,
                            companion.required,
                            &log_path,
                            &status_report,
                        );
                    }
                    LoadTiming::DelayedMs => {
                        let log_clone = log_path.clone();
                        let status_clone = Arc::clone(&status_report);
                        thread::spawn(move || {
                            if companion.delay_ms > 0 {
                                thread::sleep(Duration::from_millis(companion.delay_ms));
                            }
                            load_verified_dll(
                                &companion.id,
                                &companion.dll_path,
                                &companion.expected_sha256,
                                companion.required,
                                &log_clone,
                                &status_clone,
                            );
                        });
                    }
                }
            }
        });
    }

    /// Detached Win32 bootstrap thread started from DllMain.
    /// Windows guarantees this thread does not run until DllMain returns and the OS loader
    /// lock is released, enabling early server-backend hooks (GardenGate/Cypress) with zero
    /// loader-lock deadlock risk. Runs at normal thread priority to avoid racing early
    /// CRT/MinHook initialization inside GW1 or backend DLLs.
    unsafe extern "system" fn bootstrap_thread_proc(_param: *mut c_void) -> u32 {
        let _ = system_dinput8();
        initialize_chain_loader();
        0
    }

    #[no_mangle]
    unsafe extern "system" fn DllMain(
        hinst_dll: HMODULE,
        fdw_reason: u32,
        _lpv_reserved: *mut c_void,
    ) -> BOOL {
        match fdw_reason {
            DLL_PROCESS_ATTACH => {
                let _ = PROXY_HMODULE.set(hinst_dll as usize);
                // SAFETY: Valid HMODULE during DLL_PROCESS_ATTACH.
                unsafe { DisableThreadLibraryCalls(hinst_dll) };
                // Spawn detached bootstrap thread; NEVER wait on it or call LoadLibraryW inside DllMain.
                let thread_handle = unsafe {
                    CreateThread(
                        std::ptr::null(),
                        0,
                        Some(bootstrap_thread_proc),
                        std::ptr::null(),
                        0,
                        std::ptr::null_mut(),
                    )
                };
                if !thread_handle.is_null() {
                    unsafe { windows_sys::Win32::Foundation::CloseHandle(thread_handle) };
                }
            }
            DLL_PROCESS_DETACH => {
                // Intentionally skip FreeLibrary inside DllMain to obey loader-lock safety.
            }
            _ => {}
        }
        1
    }

    #[no_mangle]
    pub unsafe extern "system" fn DirectInput8Create(
        hinst: HMODULE,
        dw_version: u32,
        riidltf: *const c_void,
        ppv_out: *mut *mut c_void,
        punk_outer: *mut c_void,
    ) -> HRESULT {
        initialize_chain_loader();
        match system_dinput8().and_then(|s| s.direct_input8_create) {
            Some(real_fn) => real_fn(hinst, dw_version, riidltf, ppv_out, punk_outer),
            None => E_FAIL_HR,
        }
    }

    #[no_mangle]
    pub unsafe extern "system" fn DllCanUnloadNow() -> HRESULT {
        match system_dinput8().and_then(|s| s.dll_can_unload_now) {
            Some(real_fn) => real_fn(),
            None => S_FALSE_HR,
        }
    }

    #[no_mangle]
    pub unsafe extern "system" fn DllGetClassObject(
        rclsid: *const c_void,
        riid: *const c_void,
        ppv: *mut *mut c_void,
    ) -> HRESULT {
        initialize_chain_loader();
        match system_dinput8().and_then(|s| s.dll_get_class_object) {
            Some(real_fn) => real_fn(rclsid, riid, ppv),
            None => E_FAIL_HR,
        }
    }

    #[no_mangle]
    pub unsafe extern "system" fn DllRegisterServer() -> HRESULT {
        match system_dinput8().and_then(|s| s.dll_register_server) {
            Some(real_fn) => real_fn(),
            None => E_FAIL_HR,
        }
    }

    #[no_mangle]
    pub unsafe extern "system" fn DllUnregisterServer() -> HRESULT {
        match system_dinput8().and_then(|s| s.dll_unregister_server) {
            Some(real_fn) => real_fn(),
            None => E_FAIL_HR,
        }
    }

    #[no_mangle]
    pub unsafe extern "system" fn GetdfDIJoystick() -> *const c_void {
        initialize_chain_loader();
        match system_dinput8().and_then(|s| s.get_df_di_joystick) {
            Some(real_fn) => real_fn(),
            None => std::ptr::null(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn rotates_oversized_proxy_log_to_dot_1() {
        let dir = tempdir().unwrap();
        let log = dir.path().join("dinput8-proxy.log");
        std::fs::write(&log, vec![b'x'; 2048]).unwrap();

        rotate_log_if_oversized(&log, 1024);
        assert!(!log.exists());
        let backup = dir.path().join("dinput8-proxy.log.1");
        assert_eq!(std::fs::metadata(&backup).unwrap().len(), 2048);
    }
}
