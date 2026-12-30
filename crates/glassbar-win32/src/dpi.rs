use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

#[derive(Debug, Clone, Copy)]
pub struct MonitorMetrics {
    pub screen: RECT,
    pub work: RECT,
}

impl MonitorMetrics {
    pub fn width(&self) -> i32 {
        self.screen.right - self.screen.left
    }

    pub fn height(&self) -> i32 {
        self.screen.bottom - self.screen.top
    }
}

pub fn enable_per_monitor_dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn primary_monitor() -> MonitorMetrics {
    unsafe {
        let pt = windows::Win32::Foundation::POINT { x: 0, y: 0 };
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            MonitorMetrics {
                screen: info.rcMonitor,
                work: info.rcWork,
            }
        } else {
            let fallback = RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            };
            MonitorMetrics {
                screen: fallback,
                work: fallback,
            }
        }
    }
}

pub fn window_dpi_scale(hwnd: windows::Win32::Foundation::HWND) -> f32 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi == 0 {
            1.0
        } else {
            dpi as f32 / 96.0
        }
    }
}
