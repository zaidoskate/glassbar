use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, ShowWindow, SW_HIDE, SW_SHOW,
};

static NATIVE_HIDDEN: AtomicBool = AtomicBool::new(false);

/// Installs a panic hook that guarantees the native Windows taskbar is restored
/// if GlassBar ever panics.
pub fn install_restore_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_native_taskbar();
        prev(info);
    }));
}

pub fn set_native_taskbar_hidden(hide: bool) {
    unsafe {
        let cmd = if hide { SW_HIDE } else { SW_SHOW };
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
            if !primary.0.is_null() {
                let _ = ShowWindow(primary, cmd);
            }
        }
        // Also hide/show secondary monitor taskbars
        let flag = if hide { 1isize } else { 0isize };
        let _ = EnumWindows(Some(enum_secondary_tray), LPARAM(flag));
    }
    NATIVE_HIDDEN.store(hide, Ordering::SeqCst);
}

pub fn restore_native_taskbar() {
    if NATIVE_HIDDEN.swap(false, Ordering::SeqCst) {
        set_native_taskbar_hidden(false);
    }
}

pub fn is_native_taskbar_hidden() -> bool {
    NATIVE_HIDDEN.load(Ordering::SeqCst)
}

unsafe extern "system" fn enum_secondary_tray(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut buf);
    if len > 0 {
        let class_name = String::from_utf16_lossy(&buf[..len as usize]);
        if class_name == "Shell_SecondaryTrayWnd" {
            let cmd = if lparam.0 != 0 { SW_HIDE } else { SW_SHOW };
            let _ = ShowWindow(hwnd, cmd);
        }
    }
    BOOL(1)
}

/// RAII guard that restores the native Windows taskbar on drop.
pub struct NativeTaskbarGuard;

impl NativeTaskbarGuard {
    pub fn new(hide: bool) -> Self {
        if hide {
            set_native_taskbar_hidden(true);
        }
        Self
    }
}

impl Drop for NativeTaskbarGuard {
    fn drop(&mut self) {
        restore_native_taskbar();
    }
}
