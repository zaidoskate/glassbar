# Security Policy & Architecture Guarantees

GlassBar is designed from the ground up to be auditable, minimal, and safe to run on a daily-driver Windows machine.

## Built-in Security Guarantees

1. **No Global Keyboard Hooks (`WH_KEYBOARD_LL`)**  
   GlassBar never installs low-level keyboard or mouse hooks. Global shortcuts use Windows' standard `RegisterHotKey` API, which only notifies the app when a specific registered shortcut is pressed.

2. **No Administrator Privileges Required**  
   GlassBar runs strictly as a normal standard user. It never requests UAC elevation, never modifies Windows services, and never touches system files or registry tweaks.

3. **No Auto-Updater & No Telemetry**  
   GlassBar never downloads or executes code from the internet. Updates are manual. The only optional outbound network request is to `api.open-meteo.com` / `geocoding-api.open-meteo.com` when the weather widget is enabled, using Windows' native WinHTTP stack.

4. **Reversible Native Taskbar Hiding**  
   Hiding the native Windows taskbar (`Shell_TrayWnd`) is strictly in-memory via `ShowWindow`. A `Drop` guard, Ctrl-C handler, and panic hook ensure the native taskbar is always restored when GlassBar exits or crashes. You can also launch with `--no-hide-taskbar`.

5. **Zero Browser Engine Bloat**  
   GlassBar renders natively using Direct2D, DirectWrite, and DWM Acrylic/Mica — no WebView2, no Electron, no embedded runtime.

## Reporting a Vulnerability

If you discover a security issue, please open a private security advisory or an issue on GitHub with reproduction steps.
