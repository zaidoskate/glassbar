use windows::core::w;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadIconW, SetForegroundWindow,
    TrackPopupMenu, IDI_APPLICATION, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RIGHTBUTTON,
};

pub const WM_TRAY_ICON: u32 = 0x8000 + 100;

pub const MENU_OPEN_CONFIG: usize = 1001;
pub const MENU_RELOAD_CONFIG: usize = 1002;
pub const MENU_TOGGLE_ISLAND: usize = 1003;
pub const MENU_TOGGLE_WIDGETS: usize = 1004;
pub const MENU_TOGGLE_NATIVE: usize = 1005;
pub const MENU_START_TIMER: usize = 1006;
pub const MENU_TEST_NOTIFS: usize = 1007;
pub const MENU_EXIT: usize = 1009;

pub struct TrayIcon {
    hwnd: HWND,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() },
            ..Default::default()
        };
        let tip: Vec<u16> = "GlassBar — Lightweight Glass Taskbar"
            .encode_utf16()
            .collect();
        let len = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..len].copy_from_slice(&tip[..len]);

        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
        Self { hwnd, added }
    }

    pub fn show_context_menu(&self) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN_CONFIG, w!("Open config.toml"));
            let _ = AppendMenuW(menu, MF_STRING, MENU_RELOAD_CONFIG, w!("Reload Config"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_START_TIMER,
                w!("Start 5-Min Island Timer"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_TEST_NOTIFS,
                w!("Test Queued Notifications"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_TOGGLE_ISLAND,
                w!("Toggle Dynamic Island"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_TOGGLE_WIDGETS,
                w!("Toggle Desktop Widgets"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_TOGGLE_NATIVE,
                w!("Toggle Native Taskbar"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, MENU_EXIT, w!("Exit GlassBar"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.added = false;
        }
    }
}
