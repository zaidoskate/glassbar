#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tray;

use glassbar_core::config::{AppConfig, BarPosition};
use glassbar_core::layout::{BarHit, BarLayout, IslandControlsLayout, IslandHit};
use glassbar_core::model::{IslandMode, MediaState, SystemStatus, WeatherData, WindowItem};
use glassbar_core::motion::Spring;
use glassbar_render::flyouts::{
    quick_settings_hit_test, render_calendar_flyout, render_quick_settings, QuickSettingsHit,
};
use glassbar_render::island::render_island;
use glassbar_render::taskbar::render_taskbar;
use glassbar_render::widgets::render_widgets_panel;
use glassbar_render::{D2DContext, RenderSurface};
use glassbar_win32::appbar::AppBarGuard;
use glassbar_win32::dpi::{enable_per_monitor_dpi, primary_monitor};
use glassbar_win32::glass::apply_glass_style;
use glassbar_win32::hotkey::{
    register_default_hotkeys, unregister_default_hotkeys, HOTKEY_QUICK_SETTINGS,
    HOTKEY_TOGGLE_ISLAND,
};
use glassbar_win32::media::{poll_media_state, send_media_action, MediaAction};
use glassbar_win32::status::SystemMonitor;
use glassbar_win32::taskbar::{
    install_restore_panic_hook, is_native_taskbar_hidden, restore_native_taskbar,
    set_native_taskbar_hidden, NativeTaskbarGuard,
};
use glassbar_win32::weather::fetch_weather;
use glassbar_win32::windows_list::{
    activate_or_toggle_window, enumerate_windows, launch_command, open_start_menu,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tray::{
    TrayIcon, MENU_EXIT, MENU_OPEN_CONFIG, MENU_RELOAD_CONFIG, MENU_TOGGLE_ISLAND,
    MENU_TOGGLE_NATIVE, MENU_TOGGLE_WIDGETS, WM_TRAY_ICON,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{InvalidateRect, ValidateRect};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, LoadCursorW,
    PostQuitMessage, RegisterClassExW, SetTimer, SetWindowPos, ShowWindow, TranslateMessage,
    CS_HREDRAW, CS_VREDRAW, HWND_BOTTOM, HWND_TOPMOST, IDC_ARROW, MSG, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, WM_COMMAND, WM_DESTROY, WM_ENDSESSION, WM_HOTKEY,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_QUERYENDSESSION, WM_RBUTTONUP,
    WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

const TIMER_POLL_ID: usize = 1;
const TIMER_ANIM_ID: usize = 2;

const ISLAND_IDLE_W: f32 = 168.0;
const ISLAND_IDLE_H: f32 = 34.0;
const ISLAND_VOL_W: f32 = 240.0;
const ISLAND_VOL_H: f32 = 52.0;
const ISLAND_EXPANDED_W: f32 = 360.0;
const ISLAND_EXPANDED_H: f32 = 74.0;

const WIDGETS_W: i32 = 264;
const WIDGETS_H: i32 = 336;
const CAL_W: i32 = 280;
const CAL_H: i32 = 276;
const QS_W: i32 = 280;
const QS_H: i32 = 240;

#[derive(Default)]
struct SharedAsyncState {
    media: MediaState,
    weather: Option<WeatherData>,
}

struct AppState {
    cfg: AppConfig,
    cfg_path: PathBuf,
    d2d: D2DContext,
    monitor: SystemMonitor,
    status: SystemStatus,
    windows: Vec<WindowItem>,
    shared: Arc<Mutex<SharedAsyncState>>,

    bar_hwnd: HWND,
    bar_surface: RenderSurface,
    bar_layout: BarLayout,
    bar_hovered: Option<BarHit>,
    _appbar: AppBarGuard,
    _native_guard: NativeTaskbarGuard,
    tray: TrayIcon,

    island_hwnd: HWND,
    island_surface: RenderSurface,
    island_mode: IslandMode,
    island_w: Spring,
    island_h: Spring,
    island_revert_at: Option<Instant>,
    last_anim_tick: Instant,

    widgets_hwnd: HWND,
    widgets_surface: RenderSurface,

    cal_hwnd: HWND,
    cal_surface: RenderSurface,
    cal_visible: bool,

    qs_hwnd: HWND,
    qs_surface: RenderSurface,
    qs_visible: bool,
}

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn parse_args() -> (PathBuf, bool) {
    let mut cfg_path = AppConfig::default_path();
    let mut force_keep_native = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--no-hide-taskbar" => force_keep_native = true,
            "--config" => {
                if let Some(p) = args.next() {
                    cfg_path = PathBuf::from(p);
                }
            }
            _ => {}
        }
    }
    (cfg_path, force_keep_native)
}

fn main() {
    install_restore_panic_hook();
    enable_per_monitor_dpi();

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let (cfg_path, force_keep_native) = parse_args();
    let mut cfg = AppConfig::load_or_create(&cfg_path);
    if force_keep_native {
        cfg.bar.hide_native_taskbar = false;
    }

    let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None).unwrap_or_default().into() };
    register_window_class(hinstance);

    let d2d = match D2DContext::new() {
        Ok(ctx) => ctx,
        Err(_) => {
            restore_native_taskbar();
            return;
        }
    };

    let mon = primary_monitor();
    let native_guard = NativeTaskbarGuard::new(cfg.bar.hide_native_taskbar);

    // 1. Taskbar AppBar window
    let bar_x = mon.screen.left + cfg.bar.margin;
    let bar_w = (mon.width() - cfg.bar.margin * 2).max(400);
    let bar_h = cfg.bar.height.max(36);
    let bar_y = match cfg.bar.position {
        BarPosition::Bottom => mon.screen.bottom - bar_h - cfg.bar.margin,
        BarPosition::Top => mon.screen.top + cfg.bar.margin,
    };

    let bar_hwnd = create_glass_window(
        hinstance,
        w!("GlassBar"),
        bar_x,
        bar_y,
        bar_w,
        bar_h,
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        true,
        true,
    );

    let appbar = AppBarGuard::register(bar_hwnd);
    let _reserved = appbar.set_position(mon.screen, cfg.bar.position, bar_h + cfg.bar.margin * 2);
    unsafe {
        let _ = SetWindowPos(
            bar_hwnd,
            HWND_TOPMOST,
            bar_x,
            bar_y,
            bar_w,
            bar_h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }

    register_default_hotkeys(bar_hwnd);
    let tray = TrayIcon::new(bar_hwnd);

    // 2. Dynamic Island window (top-center)
    let island_x = mon.screen.left + (mon.width() - ISLAND_IDLE_W as i32) / 2;
    let island_y = mon.screen.top + cfg.island.top_margin;
    let island_hwnd = create_glass_window(
        hinstance,
        w!("GlassBar Island"),
        island_x,
        island_y,
        ISLAND_IDLE_W as i32,
        ISLAND_IDLE_H as i32,
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        true,
        true,
    );
    if !cfg.island.enabled {
        unsafe {
            let _ = ShowWindow(island_hwnd, SW_HIDE);
        }
    }

    // 3. Desktop Widgets window (pinned to desktop layer via HWND_BOTTOM)
    let widgets_x = mon.screen.right - WIDGETS_W - cfg.widgets.right_margin;
    let widgets_y = mon.screen.top + cfg.widgets.top_margin;
    let widgets_hwnd = create_glass_window(
        hinstance,
        w!("GlassBar Widgets"),
        widgets_x,
        widgets_y,
        WIDGETS_W,
        WIDGETS_H,
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        true,
        true,
    );
    unsafe {
        let _ = SetWindowPos(
            widgets_hwnd,
            HWND_BOTTOM,
            widgets_x,
            widgets_y,
            WIDGETS_W,
            WIDGETS_H,
            SWP_NOACTIVATE,
        );
        if !cfg.widgets.enabled {
            let _ = ShowWindow(widgets_hwnd, SW_HIDE);
        }
    }

    // 4. Calendar Flyout (initially hidden)
    let cal_x = bar_x + bar_w - CAL_W;
    let cal_y = flyout_y(cfg.bar.position, bar_y, bar_h, CAL_H);
    let cal_hwnd = create_glass_window(
        hinstance,
        w!("GlassBar Calendar"),
        cal_x,
        cal_y,
        CAL_W,
        CAL_H,
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        true,
        true,
    );
    unsafe {
        let _ = ShowWindow(cal_hwnd, SW_HIDE);
    }

    // 5. Quick Settings Flyout (initially hidden)
    let qs_x = bar_x + bar_w - QS_W;
    let qs_y = flyout_y(cfg.bar.position, bar_y, bar_h, QS_H);
    let qs_hwnd = create_glass_window(
        hinstance,
        w!("GlassBar Quick Settings"),
        qs_x,
        qs_y,
        QS_W,
        QS_H,
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        true,
        true,
    );
    unsafe {
        let _ = ShowWindow(qs_hwnd, SW_HIDE);
    }

    let mut monitor = SystemMonitor::new();
    let status = monitor.poll();
    let excluded = [
        bar_hwnd.0 as isize,
        island_hwnd.0 as isize,
        widgets_hwnd.0 as isize,
        cal_hwnd.0 as isize,
        qs_hwnd.0 as isize,
    ];
    let windows = enumerate_windows(&excluded);
    let bar_layout = BarLayout::compute(
        bar_w as f32,
        bar_h as f32,
        &cfg.bar.pinned_apps,
        &windows,
        status.battery.present,
    );

    let bar_surface = d2d
        .create_surface(bar_hwnd, bar_w as u32, bar_h as u32)
        .expect("bar D2D surface");
    let island_surface = d2d
        .create_surface(island_hwnd, ISLAND_IDLE_W as u32, ISLAND_IDLE_H as u32)
        .expect("island D2D surface");
    let widgets_surface = d2d
        .create_surface(widgets_hwnd, WIDGETS_W as u32, WIDGETS_H as u32)
        .expect("widgets D2D surface");
    let cal_surface = d2d
        .create_surface(cal_hwnd, CAL_W as u32, CAL_H as u32)
        .expect("calendar D2D surface");
    let qs_surface = d2d
        .create_surface(qs_hwnd, QS_W as u32, QS_H as u32)
        .expect("quick settings D2D surface");

    let shared = Arc::new(Mutex::new(SharedAsyncState::default()));
    spawn_background_worker(Arc::clone(&shared), cfg.widgets.weather.clone());

    let state = AppState {
        cfg,
        cfg_path,
        d2d,
        monitor,
        status,
        windows,
        shared,
        bar_hwnd,
        bar_surface,
        bar_layout,
        bar_hovered: None,
        _appbar: appbar,
        _native_guard: native_guard,
        tray,
        island_hwnd,
        island_surface,
        island_mode: IslandMode::Idle,
        island_w: Spring::smooth(ISLAND_IDLE_W),
        island_h: Spring::smooth(ISLAND_IDLE_H),
        island_revert_at: None,
        last_anim_tick: Instant::now(),
        widgets_hwnd,
        widgets_surface,
        cal_hwnd,
        cal_surface,
        cal_visible: false,
        qs_hwnd,
        qs_surface,
        qs_visible: false,
    };

    APP.with(|cell| {
        *cell.borrow_mut() = Some(state);
    });

    unsafe {
        // 1-second poll timer for clock, window list, CPU/RAM/battery
        let _ = SetTimer(bar_hwnd, TIMER_POLL_ID, 1000, None);
        // 60fps lightweight timer (no-op unless springs are moving)
        let _ = SetTimer(bar_hwnd, TIMER_ANIM_ID, 16, None);
        let _ = InvalidateRect(bar_hwnd, None, false);
        let _ = InvalidateRect(island_hwnd, None, false);
        let _ = InvalidateRect(widgets_hwnd, None, false);
    }

    // Standard Win32 message loop
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // Clean shutdown
    APP.with(|cell| {
        if let Some(app) = cell.borrow_mut().take() {
            unregister_default_hotkeys(app.bar_hwnd);
            drop(app);
        }
    });
    restore_native_taskbar();
    unsafe {
        CoUninitialize();
    }
}

fn flyout_y(pos: BarPosition, bar_y: i32, bar_h: i32, flyout_h: i32) -> i32 {
    match pos {
        BarPosition::Bottom => bar_y - flyout_h - 10,
        BarPosition::Top => bar_y + bar_h + 10,
    }
}

fn spawn_background_worker(
    shared: Arc<Mutex<SharedAsyncState>>,
    weather_cfg: glassbar_core::config::WeatherConfig,
) {
    std::thread::spawn(move || {
        let mut last_weather = Instant::now() - Duration::from_secs(3600);
        let refresh = Duration::from_secs((weather_cfg.refresh_minutes.max(5) as u64) * 60);
        loop {
            let media = poll_media_state();
            if let Ok(mut guard) = shared.lock() {
                guard.media = media;
            }
            if weather_cfg.enabled && last_weather.elapsed() >= refresh {
                if let Some(w) = fetch_weather(&weather_cfg) {
                    if let Ok(mut guard) = shared.lock() {
                        guard.weather = Some(w);
                    }
                    last_weather = Instant::now();
                } else {
                    // Retry in 2 minutes on failure
                    last_weather = Instant::now() - refresh + Duration::from_secs(120);
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

fn register_window_class(hinstance: HINSTANCE) {
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: w!("GlassBarWindowClass"),
        ..Default::default()
    };
    unsafe {
        RegisterClassExW(&wc);
    }
}

#[allow(clippy::too_many_arguments)]
fn create_glass_window(
    hinstance: HINSTANCE,
    title: PCWSTR,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    ex_style: windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
    rounded: bool,
    acrylic: bool,
) -> HWND {
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            w!("GlassBarWindowClass"),
            title,
            WS_POPUP | WS_VISIBLE,
            x,
            y,
            w,
            h,
            HWND::default(),
            None,
            hinstance,
            None,
        )
        .expect("CreateWindowExW failed")
    };
    apply_glass_style(hwnd, rounded, acrylic);
    hwnd
}

impl AppState {
    fn excluded_hwnds(&self) -> [isize; 5] {
        [
            self.bar_hwnd.0 as isize,
            self.island_hwnd.0 as isize,
            self.widgets_hwnd.0 as isize,
            self.cal_hwnd.0 as isize,
            self.qs_hwnd.0 as isize,
        ]
    }

    fn set_island_mode(&mut self, mode: IslandMode, auto_revert_secs: Option<u64>) {
        let (tw, th) = match &mode {
            IslandMode::Idle => (ISLAND_IDLE_W, ISLAND_IDLE_H),
            IslandMode::VolumeHud => (ISLAND_VOL_W, ISLAND_VOL_H),
            IslandMode::MediaExpanded | IslandMode::Notification { .. } => {
                (ISLAND_EXPANDED_W, ISLAND_EXPANDED_H)
            }
        };
        self.island_mode = mode;
        self.island_w.set_target(tw);
        self.island_h.set_target(th);
        self.island_revert_at = auto_revert_secs.map(|s| Instant::now() + Duration::from_secs(s));
        self.invalidate(self.island_hwnd);
    }

    fn toggle_calendar(&mut self) {
        self.cal_visible = !self.cal_visible;
        if self.cal_visible {
            self.qs_visible = false;
            unsafe {
                let _ = ShowWindow(self.qs_hwnd, SW_HIDE);
                let _ = ShowWindow(self.cal_hwnd, SW_SHOWNOACTIVATE);
            }
            self.invalidate(self.cal_hwnd);
        } else {
            unsafe {
                let _ = ShowWindow(self.cal_hwnd, SW_HIDE);
            }
        }
    }

    fn toggle_quick_settings(&mut self) {
        self.qs_visible = !self.qs_visible;
        if self.qs_visible {
            self.cal_visible = false;
            unsafe {
                let _ = ShowWindow(self.cal_hwnd, SW_HIDE);
                let _ = ShowWindow(self.qs_hwnd, SW_SHOWNOACTIVATE);
            }
            self.invalidate(self.qs_hwnd);
        } else {
            unsafe {
                let _ = ShowWindow(self.qs_hwnd, SW_HIDE);
            }
        }
    }

    fn toggle_island_visibility(&mut self) {
        self.cfg.island.enabled = !self.cfg.island.enabled;
        unsafe {
            let _ = ShowWindow(
                self.island_hwnd,
                if self.cfg.island.enabled {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_HIDE
                },
            );
        }
        self.invalidate(self.qs_hwnd);
    }

    fn toggle_widgets_visibility(&mut self) {
        self.cfg.widgets.enabled = !self.cfg.widgets.enabled;
        unsafe {
            let _ = ShowWindow(
                self.widgets_hwnd,
                if self.cfg.widgets.enabled {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_HIDE
                },
            );
        }
        self.invalidate(self.qs_hwnd);
    }

    fn invalidate(&self, hwnd: HWND) {
        unsafe {
            let _ = InvalidateRect(hwnd, None, false);
        }
    }

    fn on_poll_tick(&mut self) {
        self.status = self.monitor.poll();
        self.windows = enumerate_windows(&self.excluded_hwnds());
        self.bar_layout = BarLayout::compute(
            self.bar_layout.width,
            self.bar_layout.height,
            &self.cfg.bar.pinned_apps,
            &self.windows,
            self.status.battery.present,
        );

        if let Some(deadline) = self.island_revert_at {
            if Instant::now() >= deadline {
                self.set_island_mode(IslandMode::Idle, None);
            }
        }

        self.invalidate(self.bar_hwnd);
        if self.cfg.island.enabled {
            self.invalidate(self.island_hwnd);
        }
        if self.cfg.widgets.enabled {
            self.invalidate(self.widgets_hwnd);
        }
        if self.cal_visible {
            self.invalidate(self.cal_hwnd);
        }
        if self.qs_visible {
            self.invalidate(self.qs_hwnd);
        }
    }

    fn on_anim_tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_anim_tick).as_secs_f32();
        self.last_anim_tick = now;

        if !self.island_w.is_moving() && !self.island_h.is_moving() {
            return;
        }
        self.island_w.step(dt);
        self.island_h.step(dt);

        let w = self.island_w.value.round() as i32;
        let h = self.island_h.value.round() as i32;
        let mon = primary_monitor();
        let x = mon.screen.left + (mon.width() - w) / 2;
        let y = mon.screen.top + self.cfg.island.top_margin;
        unsafe {
            let _ = SetWindowPos(self.island_hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
        }
        self.island_surface.resize(w.max(1) as u32, h.max(1) as u32);
        self.invalidate(self.island_hwnd);
    }

    fn paint_window(&mut self, hwnd: HWND) {
        let (media, weather) = self
            .shared
            .lock()
            .map(|g| (g.media.clone(), g.weather.clone()))
            .unwrap_or_default();

        if hwnd == self.bar_hwnd {
            let lost = render_taskbar(
                &self.d2d,
                &self.bar_surface,
                &self.bar_layout,
                &self.status,
                &self.cfg,
                &self.bar_hovered,
            );
            if lost {
                if let Ok(s) = self.d2d.create_surface(
                    self.bar_hwnd,
                    self.bar_layout.width as u32,
                    self.bar_layout.height as u32,
                ) {
                    self.bar_surface = s;
                }
            }
        } else if hwnd == self.island_hwnd {
            let w = self.island_w.value.max(1.0);
            let h = self.island_h.value.max(1.0);
            let lost = render_island(
                &self.d2d,
                &self.island_surface,
                w,
                h,
                &self.island_mode,
                &media,
                &self.status,
                self.cfg.accent_rgb(),
            );
            if lost {
                if let Ok(s) = self
                    .d2d
                    .create_surface(self.island_hwnd, w as u32, h as u32)
                {
                    self.island_surface = s;
                }
            }
        } else if hwnd == self.widgets_hwnd {
            let _ = render_widgets_panel(
                &self.d2d,
                &self.widgets_surface,
                WIDGETS_W as f32,
                WIDGETS_H as f32,
                &self.status,
                weather.as_ref(),
                &self.cfg,
            );
        } else if hwnd == self.cal_hwnd {
            let _ = render_calendar_flyout(
                &self.d2d,
                &self.cal_surface,
                CAL_W as f32,
                CAL_H as f32,
                &self.status,
                self.cfg.accent_rgb(),
            );
        } else if hwnd == self.qs_hwnd {
            let _ = render_quick_settings(
                &self.d2d,
                &self.qs_surface,
                QS_W as f32,
                QS_H as f32,
                &self.status,
                &self.cfg,
                is_native_taskbar_hidden(),
            );
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.paint_window(hwnd);
                }
            });
            let _ = ValidateRect(hwnd, None);
            LRESULT(0)
        }
        WM_TIMER => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if wparam.0 == TIMER_POLL_ID {
                        app.on_poll_tick();
                    } else if wparam.0 == TIMER_ANIM_ID {
                        app.on_anim_tick();
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if hwnd == app.bar_hwnd {
                        let hit = app.bar_layout.hit_test(x, y);
                        if hit != app.bar_hovered {
                            app.bar_hovered = hit;
                            app.invalidate(app.bar_hwnd);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if hwnd == app.bar_hwnd {
                        if let Some(hit) = app.bar_layout.hit_test(x, y) {
                            match hit {
                                BarHit::StartButton => open_start_menu(),
                                BarHit::PinnedApp(idx) => {
                                    if let Some(p) = app.cfg.bar.pinned_apps.get(idx) {
                                        launch_command(&p.command, &p.args);
                                    }
                                }
                                BarHit::WindowItem(target) => activate_or_toggle_window(target),
                                BarHit::StatusPill => app.toggle_quick_settings(),
                                BarHit::ClockPill => app.toggle_calendar(),
                            }
                        }
                    } else if hwnd == app.island_hwnd {
                        match app.island_mode {
                            IslandMode::MediaExpanded => {
                                let ctrls = IslandControlsLayout::compute(
                                    app.island_w.value,
                                    app.island_h.value,
                                );
                                match ctrls.hit_test(x, y) {
                                    IslandHit::PrevTrack => {
                                        std::thread::spawn(|| {
                                            send_media_action(MediaAction::Previous);
                                        });
                                    }
                                    IslandHit::PlayPause => {
                                        std::thread::spawn(|| {
                                            send_media_action(MediaAction::TogglePlayPause);
                                        });
                                    }
                                    IslandHit::NextTrack => {
                                        std::thread::spawn(|| {
                                            send_media_action(MediaAction::Next);
                                        });
                                    }
                                    IslandHit::Body => app.set_island_mode(IslandMode::Idle, None),
                                }
                            }
                            _ => app.set_island_mode(IslandMode::MediaExpanded, None),
                        }
                    } else if hwnd == app.qs_hwnd {
                        if let Some(hit) = quick_settings_hit_test(QS_W as f32, x, y) {
                            match hit {
                                QuickSettingsHit::VolumeSlider(pct) => {
                                    let level = pct as f32 / 100.0;
                                    app.monitor.set_volume(level);
                                    app.status.volume = level;
                                    app.status.muted = false;
                                    app.invalidate(app.qs_hwnd);
                                    app.invalidate(app.bar_hwnd);
                                }
                                QuickSettingsHit::ToggleMute => {
                                    app.status.muted = app.monitor.toggle_mute();
                                    app.invalidate(app.qs_hwnd);
                                    app.invalidate(app.bar_hwnd);
                                }
                                QuickSettingsHit::ToggleIsland => app.toggle_island_visibility(),
                                QuickSettingsHit::ToggleWidgets => app.toggle_widgets_visibility(),
                                QuickSettingsHit::ToggleNativeTaskbar => {
                                    let next = !is_native_taskbar_hidden();
                                    set_native_taskbar_hidden(next);
                                    app.invalidate(app.qs_hwnd);
                                }
                                QuickSettingsHit::OpenConfig => {
                                    let path_str = app.cfg_path.to_string_lossy().to_string();
                                    launch_command("notepad.exe", &path_str);
                                }
                            }
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32 / 120.0;
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if hwnd == app.bar_hwnd {
                        let new_vol = app.monitor.adjust_volume(delta * 0.05);
                        app.status.volume = new_vol;
                        app.status.muted = false;
                        app.invalidate(app.bar_hwnd);
                        if app.cfg.island.enabled && app.cfg.island.show_volume_hud {
                            app.set_island_mode(IslandMode::VolumeHud, Some(2));
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_HOTKEY => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    match wparam.0 as i32 {
                        HOTKEY_QUICK_SETTINGS => app.toggle_quick_settings(),
                        HOTKEY_TOGGLE_ISLAND => {
                            if matches!(app.island_mode, IslandMode::Idle) {
                                app.set_island_mode(IslandMode::MediaExpanded, None);
                            } else {
                                app.set_island_mode(IslandMode::Idle, None);
                            }
                        }
                        _ => {}
                    }
                }
            });
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            let event = (lparam.0 & 0xFFFF) as u32;
            if event == WM_RBUTTONUP || event == WM_LBUTTONUP {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow().as_ref() {
                        app.tray.show_context_menu();
                    }
                });
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = wparam.0 & 0xFFFF;
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    match cmd {
                        MENU_OPEN_CONFIG => {
                            let path_str = app.cfg_path.to_string_lossy().to_string();
                            launch_command("notepad.exe", &path_str);
                        }
                        MENU_RELOAD_CONFIG => {
                            app.cfg = AppConfig::load_or_create(&app.cfg_path);
                            app.invalidate(app.bar_hwnd);
                            app.invalidate(app.widgets_hwnd);
                            app.invalidate(app.island_hwnd);
                        }
                        MENU_TOGGLE_ISLAND => app.toggle_island_visibility(),
                        MENU_TOGGLE_WIDGETS => app.toggle_widgets_visibility(),
                        MENU_TOGGLE_NATIVE => {
                            set_native_taskbar_hidden(!is_native_taskbar_hidden());
                        }
                        MENU_EXIT => {
                            let _ = DestroyWindow(app.bar_hwnd);
                        }
                        _ => {}
                    }
                }
            });
            LRESULT(0)
        }
        WM_QUERYENDSESSION | WM_ENDSESSION => {
            restore_native_taskbar();
            LRESULT(1)
        }
        WM_DESTROY => {
            let is_bar = APP.with(|cell| {
                cell.borrow()
                    .as_ref()
                    .map(|a| a.bar_hwnd == hwnd)
                    .unwrap_or(false)
            });
            if is_bar {
                restore_native_taskbar();
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
