use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};

pub const HOTKEY_QUICK_SETTINGS: i32 = 1;
pub const HOTKEY_TOGGLE_ISLAND: i32 = 2;

/// Registers safe global shortcuts via `RegisterHotKey` (never installs `WH_KEYBOARD_LL`).
pub fn register_default_hotkeys(hwnd: HWND) {
    let mods = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_NOREPEAT.0);
    unsafe {
        // Ctrl + Alt + G -> Quick Settings
        let _ = RegisterHotKey(hwnd, HOTKEY_QUICK_SETTINGS, mods, 'G' as u32);
        // Ctrl + Alt + I -> Toggle Dynamic Island
        let _ = RegisterHotKey(hwnd, HOTKEY_TOGGLE_ISLAND, mods, 'I' as u32);
    }
}

pub fn unregister_default_hotkeys(hwnd: HWND) {
    unsafe {
        let _ = UnregisterHotKey(hwnd, HOTKEY_QUICK_SETTINGS);
        let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE_ISLAND);
    }
}
