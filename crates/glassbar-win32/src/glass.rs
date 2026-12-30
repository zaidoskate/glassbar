use std::ffi::c_void;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWM_SYSTEMBACKDROP_TYPE,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::UI::Controls::MARGINS;

/// Applies dark immersive mode, DWM rounded corners, and Acrylic/Mica glass backdrop
/// (gracefully degrades on Windows 10 where newer DWM attributes are unsupported).
pub fn apply_glass_style(hwnd: HWND, rounded: bool, acrylic: bool) {
    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const i32).cast::<c_void>(),
            std::mem::size_of::<i32>() as u32,
        );

        if rounded {
            // DWMWCP_ROUND = 2
            let pref = DWM_WINDOW_CORNER_PREFERENCE(2);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast::<c_void>(),
                std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
        }

        // Extend frame across entire client area for translucency
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        // DWMSBT_TRANSIENTWINDOW (3) = Acrylic, DWMSBT_MAINWINDOW (2) = Mica
        let backdrop = DWM_SYSTEMBACKDROP_TYPE(if acrylic { 3 } else { 2 });
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&backdrop as *const DWM_SYSTEMBACKDROP_TYPE).cast::<c_void>(),
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
    }
}
