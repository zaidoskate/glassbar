use glassbar_core::config::BarPosition;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
};

pub const WM_APPBAR_CALLBACK: u32 = 0x8000 + 42;

/// Reserves screen work-area space via `SHAppBarMessage` and automatically
/// releases it when dropped.
pub struct AppBarGuard {
    hwnd: HWND,
    registered: bool,
}

impl AppBarGuard {
    pub fn register(hwnd: HWND) -> Self {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uCallbackMessage: WM_APPBAR_CALLBACK,
            ..Default::default()
        };
        let ok = unsafe { SHAppBarMessage(ABM_NEW, &mut abd) != 0 };
        Self {
            hwnd,
            registered: ok,
        }
    }

    /// Queries and reserves the edge band on the monitor, returning the granted `RECT`.
    pub fn set_position(&self, screen: RECT, position: BarPosition, reserved_height: i32) -> RECT {
        let edge = match position {
            BarPosition::Bottom => ABE_BOTTOM,
            BarPosition::Top => ABE_TOP,
        };
        let mut rc = match position {
            BarPosition::Bottom => RECT {
                left: screen.left,
                top: screen.bottom - reserved_height,
                right: screen.right,
                bottom: screen.bottom,
            },
            BarPosition::Top => RECT {
                left: screen.left,
                top: screen.top,
                right: screen.right,
                bottom: screen.top + reserved_height,
            },
        };

        if !self.registered {
            return rc;
        }

        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.hwnd,
            uEdge: edge,
            rc,
            ..Default::default()
        };

        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            match position {
                BarPosition::Bottom => {
                    abd.rc.top = abd.rc.bottom - reserved_height;
                }
                BarPosition::Top => {
                    abd.rc.bottom = abd.rc.top + reserved_height;
                }
            }
            SHAppBarMessage(ABM_SETPOS, &mut abd);
        }
        rc = abd.rc;
        rc
    }
}

impl Drop for AppBarGuard {
    fn drop(&mut self) {
        if self.registered {
            let mut abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: self.hwnd,
                ..Default::default()
            };
            unsafe {
                SHAppBarMessage(ABM_REMOVE, &mut abd);
            }
            self.registered = false;
        }
    }
}
