# GlassBar

An ultra-lightweight, native Rust glass taskbar redesign, Dynamic Island, and desktop widget suite for Windows 10 and 11.

Built from scratch under the **MIT License** using pure Win32, Direct2D, DirectWrite, and DWM Acrylic/Mica — **no Electron, no WebView2, no keyboard hooks, no admin privileges, and no telemetry**.

## Features

- **Floating Glass Taskbar (AppBar)**
  - Registers via `SHAppBarMessage` so maximized windows cleanly respect the bar's reserved work area.
  - DWM rounded corners & Acrylic/Mica glass backdrop with crisp Direct2D/DirectWrite rendering.
  - Start button, customizable pinned apps, live running-window switcher (filters out cloaked UWP and tool windows), click-to-focus/minimize, and active window indicators.
  - Live system status pill: audio volume (scroll to adjust, click for quick settings), network status, battery percentage/charging indicator, and 12h/24h clock + date.
  - Safe native taskbar hiding (`Shell_TrayWnd` / `Shell_SecondaryTrayWnd`) with guaranteed restoration on exit, session end, or panic.

- **Dynamic Island (Top-Center Floating Pill)**
  - Smooth spring-animated pill that expands automatically on volume changes, media playback, or notifications.
  - Reads Windows System Media Transport Controls (SMTC) for currently playing track & artist with Play/Pause and Next/Previous buttons.

- **Desktop Widgets & Flyouts**
  - **Clock & Date Widget**: Minimal floating glass card on the desktop layer.
  - **Weather Widget**: Live temperature & condition via Open-Meteo (optional, uses native WinHTTP — zero extra TLS crates).
  - **System Monitor Widget**: Live CPU & RAM usage bars (`GetSystemTimes` + `GlobalMemoryStatusEx`).
  - **Calendar Flyout**: Click the taskbar clock for an instant month calendar popup.
  - **Quick Settings Flyout**: Click the status pill for volume slider, mute toggle, and quick toggles for widgets, island, and native taskbar.

- **System Tray & Safe Global Hotkeys**
  - Tray icon with menu to open/reload `config.toml`, toggle components, or exit cleanly.
  - Uses `RegisterHotKey` (never `WH_KEYBOARD_LL`):
    - `Ctrl + Alt + G`: Toggle Quick Settings
    - `Ctrl + Alt + I`: Expand/collapse Dynamic Island

## Why So Lightweight?

- **Pure native Win32 + Direct2D**: ~5–15 MB RAM, ~1–2 MB stripped release executable.
- **Event-driven loop**: Near-0% CPU when idle; 60 FPS animation timer only runs while springs are in motion.

## Building from Source

Requires **Rust (stable, MSVC toolchain)** and **Visual Studio C++ Build Tools** on Windows 10/11.

```powershell
git clone <your-repo-url>
cd glassbar
cargo build --release -p glassbar-app
.\target\release\glassbar.exe
```

### Useful CLI Flags

- `--no-hide-taskbar` — Keep the native Windows taskbar visible (great for testing).
- `--config <path>` — Use a custom TOML configuration file.

## Configuration

On first launch, GlassBar creates `%APPDATA%\GlassBar\config.toml`. Edit it directly and select **Reload Config** from the tray menu.

## License

MIT — see [LICENSE](LICENSE).
