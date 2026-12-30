use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DrawIconEx, GetClassLongPtrW, SendMessageTimeoutW, DI_NORMAL, GCLP_HICON,
    GCLP_HICONSM, HICON, ICON_BIG, ICON_SMALL2, SMTO_ABORTIFHUNG, WM_GETICON,
};

#[derive(Debug, Clone)]
pub struct IconRgba {
    pub width: u32,
    pub height: u32,
    /// Premultiplied BGRA pixels ready for `ID2D1RenderTarget::CreateBitmap`.
    pub bgra: Vec<u8>,
}

/// Extracts a 32x32 premultiplied BGRA icon for a window or executable path.
pub fn extract_app_icon(hwnd_raw: Option<isize>, exe_path: &str) -> Option<IconRgba> {
    if let Some(raw) = hwnd_raw {
        let hwnd = HWND(raw as *mut c_void);
        if let Some(hicon) = get_window_hicon(hwnd) {
            if let Some(img) = hicon_to_bgra(hicon, 32) {
                return Some(img);
            }
        }
    }

    if !exe_path.is_empty() {
        let resolved = resolve_exe_path(exe_path);
        if let Some(hicon) = get_file_hicon(&resolved) {
            let img = hicon_to_bgra(hicon, 32);
            unsafe {
                let _ = DestroyIcon(hicon);
            }
            if img.is_some() {
                return img;
            }
        }
    }

    None
}

fn resolve_exe_path(cmd: &str) -> String {
    if cmd.contains('\\') || cmd.contains('/') {
        return cmd.to_string();
    }
    if let Ok(win_dir) = std::env::var("WINDIR") {
        let sys = format!("{win_dir}\\System32\\{cmd}");
        if std::path::Path::new(&sys).exists() {
            return sys;
        }
        let root = format!("{win_dir}\\{cmd}");
        if std::path::Path::new(&root).exists() {
            return root;
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let apps = format!("{local}\\Microsoft\\WindowsApps\\{cmd}");
        if std::path::Path::new(&apps).exists() {
            return apps;
        }
    }
    cmd.to_string()
}

fn get_window_hicon(hwnd: HWND) -> Option<HICON> {
    unsafe {
        for flag in [ICON_BIG as usize, ICON_SMALL2 as usize] {
            let mut res: usize = 0;
            let ok = SendMessageTimeoutW(
                hwnd,
                WM_GETICON,
                WPARAM(flag),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                40,
                Some(&mut res),
            );
            if ok.0 != 0 && res != 0 {
                return Some(HICON(res as *mut c_void));
            }
        }
        for idx in [GCLP_HICON, GCLP_HICONSM] {
            let h = GetClassLongPtrW(hwnd, idx);
            if h != 0 {
                return Some(HICON(h as *mut c_void));
            }
        }
    }
    None
}

fn get_file_hicon(path: &str) -> Option<HICON> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut info = SHFILEINFOW::default();
    let res = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if res != 0 && !info.hIcon.0.is_null() {
        Some(info.hIcon)
    } else {
        None
    }
}

fn hicon_to_bgra(hicon: HICON, size: u32) -> Option<IconRgba> {
    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.0.is_null() {
            return None;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32), // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(hdc);
            return None;
        };
        if bits.is_null() {
            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(hdc);
            return None;
        }

        let len = (size * size * 4) as usize;
        std::ptr::write_bytes(bits.cast::<u8>(), 0, len);

        let old = SelectObject(hdc, hbmp);
        let drew = DrawIconEx(
            hdc,
            0,
            0,
            hicon,
            size as i32,
            size as i32,
            0,
            None,
            DI_NORMAL,
        )
        .is_ok();
        SelectObject(hdc, old);

        let mut bgra = vec![0u8; len];
        if drew {
            std::ptr::copy_nonoverlapping(bits.cast::<u8>(), bgra.as_mut_ptr(), len);
            // Ensure premultiplied alpha for Direct2D
            let mut any_alpha = false;
            for px in bgra.as_chunks::<4>().0 {
                if px[3] > 0 {
                    any_alpha = true;
                    break;
                }
            }
            if !any_alpha {
                // Legacy icon without alpha channel: set alpha=255 for non-black pixels
                for px in bgra.as_chunks_mut::<4>().0 {
                    if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                        px[3] = 255;
                    }
                }
            } else {
                for px in bgra.as_chunks_mut::<4>().0 {
                    let a = px[3] as u32;
                    px[0] = ((px[0] as u32 * a) / 255) as u8;
                    px[1] = ((px[1] as u32 * a) / 255) as u8;
                    px[2] = ((px[2] as u32 * a) / 255) as u8;
                }
            }
        }

        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(hdc);

        if drew {
            Some(IconRgba {
                width: size,
                height: size,
                bgra,
            })
        } else {
            None
        }
    }
}
