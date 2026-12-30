use std::ffi::c_void;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMNCRP_DISABLED, DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWM_WINDOW_CORNER_PREFERENCE,
};

/// Disables DWM non-client frame, borders, and corner clipping completely so
/// `UpdateLayeredWindow` per-pixel alpha capsules render with zero rectangular
/// artifacts or borders peeking out behind rounded corners.
pub fn disable_dwm_frame(hwnd: HWND) {
    unsafe {
        let policy = DWMNCRP_DISABLED.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            (&policy as *const i32).cast::<c_void>(),
            std::mem::size_of::<i32>() as u32,
        );

        // DWMWCP_DONOTROUND = 1 (we draw our own anti-aliased capsules in Direct2D)
        let pref = DWM_WINDOW_CORNER_PREFERENCE(1);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast::<c_void>(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );

        // DWMWA_COLOR_NONE = 0xFFFFFFFE
        let no_border: u32 = 0xFFFFFFFE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&no_border as *const u32).cast::<c_void>(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}
