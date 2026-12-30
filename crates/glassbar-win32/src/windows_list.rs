use glassbar_core::model::WindowItem;
use std::ffi::c_void;
use std::path::PathBuf;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_LWIN,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow,
    ShowWindow, GWL_EXSTYLE, GW_OWNER, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

struct EnumCtx {
    items: Vec<WindowItem>,
    foreground: HWND,
    excluded: Vec<isize>,
    browser_downloading: bool,
}

pub fn enumerate_windows(excluded_hwnds: &[isize]) -> Vec<WindowItem> {
    let mut ctx = EnumCtx {
        items: Vec::with_capacity(16),
        foreground: unsafe { GetForegroundWindow() },
        excluded: excluded_hwnds.to_vec(),
        browser_downloading: has_active_browser_download(),
    };
    unsafe {
        let ptr = &mut ctx as *mut EnumCtx;
        let _ = EnumWindows(Some(enum_proc), LPARAM(ptr as isize));
    }
    ctx.items
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    let raw_id = hwnd.0 as isize;
    if ctx.excluded.contains(&raw_id) {
        return BOOL(1);
    }

    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }

    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 || (ex_style & WS_EX_NOACTIVATE.0) != 0 {
        return BOOL(1);
    }

    if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
        if !owner.0.is_null() && (ex_style & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }
    }

    let mut cloaked: u32 = 0;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        (&mut cloaked as *mut u32).cast::<c_void>(),
        std::mem::size_of::<u32>() as u32,
    );
    if cloaked != 0 {
        return BOOL(1);
    }

    let title_len = GetWindowTextLengthW(hwnd);
    if title_len <= 0 {
        return BOOL(1);
    }
    let mut buf = vec![0u16; (title_len + 1) as usize];
    let copied = GetWindowTextW(hwnd, &mut buf);
    if copied <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&buf[..copied as usize]);
    if title == "Program Manager" || title == "Windows Input Experience" {
        return BOOL(1);
    }

    let (process_name, exe_path) = process_info_for_hwnd(hwnd);
    let mut download_progress = extract_title_percent(&title);
    if download_progress.is_none() && ctx.browser_downloading && is_browser_process(&process_name) {
        // Indeterminate/active download ring for browsers with an active .crdownload/.part file
        download_progress = Some(0.65);
    }

    ctx.items.push(WindowItem {
        hwnd: raw_id,
        title,
        process_name,
        exe_path,
        is_active: hwnd == ctx.foreground,
        is_minimized: IsIconic(hwnd).as_bool(),
        download_progress,
    });

    BOOL(1)
}

fn extract_title_percent(title: &str) -> Option<f32> {
    let bytes = title.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'%' && i > 0 {
            let mut start = i;
            while start > 0 && bytes[start - 1].is_ascii_digit() {
                start -= 1;
            }
            if start < i {
                if let Ok(num) = title[start..i].parse::<u32>() {
                    if num > 0 && num < 100 {
                        return Some(num as f32 / 100.0);
                    }
                }
            }
        }
    }
    None
}

fn is_browser_process(proc_name: &str) -> bool {
    matches!(
        proc_name.to_ascii_lowercase().as_str(),
        "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "vivaldi.exe"
    )
}

fn has_active_browser_download() -> bool {
    let Ok(profile) = std::env::var("USERPROFILE") else {
        return false;
    };
    let downloads = PathBuf::from(profile).join("Downloads");
    let Ok(entries) = std::fs::read_dir(downloads) else {
        return false;
    };
    for entry in entries.flatten().take(64) {
        if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
            let lower = ext.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "crdownload" | "part" | "opdownload" | "download"
            ) {
                return true;
            }
        }
    }
    false
}

fn process_info_for_hwnd(hwnd: HWND) -> (String, String) {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return (String::new(), String::new());
        }
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return (String::new(), String::new());
        };
        let mut buf = [0u16; 260];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || size == 0 {
            return (String::new(), String::new());
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        let name = full.rsplit('\\').next().unwrap_or("").to_string();
        (name, full)
    }
}

pub fn activate_or_toggle_window(hwnd_raw: isize) {
    let hwnd = HWND(hwnd_raw as *mut c_void);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        } else if GetForegroundWindow() == hwnd {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        } else {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

pub fn focus_window(hwnd_raw: isize) {
    let hwnd = HWND(hwnd_raw as *mut c_void);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

pub fn launch_command(command: &str, args: &str) {
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
    let params: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    let params_ptr = if args.is_empty() {
        PCWSTR::null()
    } else {
        PCWSTR(params.as_ptr())
    };
    unsafe {
        ShellExecuteW(
            HWND::default(),
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            params_ptr,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn open_wifi_settings() {
    launch_command("ms-settings:network-wifi", "");
}

/// Opens the native Windows Start menu without installing any keyboard hook.
pub fn open_start_menu() {
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_LWIN,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_LWIN,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
    ];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}
