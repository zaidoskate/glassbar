#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tray;

use glassbar_core::config::{AppConfig, BarPosition};
use glassbar_core::layout::{BarHit, BarLayout, IslandControlsLayout, IslandHit};
use glassbar_core::model::{
    CallState, IslandMode, IslandNotification, MediaState, NotificationQueue, SystemStatus,
    TimerState, WeatherData, WindowItem,
};
use glassbar_core::motion::Spring;
use glassbar_render::flyouts::{
    call_flyout_hit_test, quick_settings_hit_test, render_calendar_flyout, render_call_flyout,
    render_quick_settings, CallFlyoutHit, QuickSettingsHit,
};
use glassbar_render::island::render_island;
use glassbar_render::taskbar::render_taskbar;
use glassbar_render::widgets::render_widgets_panel;
use glassbar_render::{D2DContext, LayeredSurface};
use glassbar_win32::appbar::AppBarGuard;
use glassbar_win32::calls::CallManager;
use glassbar_win32::dpi::{enable_per_monitor_dpi, primary_monitor};
use glassbar_win32::glass::disable_dwm_frame;
use glassbar_win32::hotkey::{
    register_default_hotkeys, unregister_default_hotkeys, HOTKEY_QUICK_SETTINGS,
    HOTKEY_TOGGLE_ISLAND,
};
use glassbar_win32::icons::extract_app_icon;
use glassbar_win32::media::{poll_media_state, send_media_action, MediaAction};
use glassbar_win32::status::SystemMonitor;
use glassbar_win32::taskbar::{
    install_restore_panic_hook, is_native_taskbar_hidden, restore_native_taskbar,
    set_native_taskbar_hidden, NativeTaskbarGuard,
};
use glassbar_win32::weather::fetch_weather;
use glassbar_win32::windows_list::{
    activate_or_toggle_window, enumerate_windows, focus_window, launch_command, open_start_menu,
    open_wifi_settings,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tray::{
    TrayIcon, MENU_EXIT, MENU_OPEN_CONFIG, MENU_RELOAD_CONFIG, MENU_START_TIMER, MENU_TEST_NOTIFS,
    MENU_TOGGLE_ISLAND, MENU_TOGGLE_NATIVE, MENU_TOGGLE_WIDGETS, WM_TRAY_ICON,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, LoadCursorW,
    PostQuitMessage, RegisterClassExW, SetTimer, SetWindowPos, ShowWindow, TranslateMessage,
    CS_HREDRAW, CS_VREDRAW, HWND_BOTTOM, HWND_TOPMOST, IDC_ARROW, MSG, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, WM_COMMAND, WM_DESTROY, WM_ENDSESSION, WM_HOTKEY,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WS_VISIBLE,
};

const TIMER_POLL_ID: usize = 1;
const TIMER_ANIM_ID: usize = 2;

const ISLAND_IDLE_W: f32 = 88.0;
const ISLAND_IDLE_H: f32 = 26.0;
const ISLAND_ACTIVE_W: f32 = 178.0;
const ISLAND_ACTIVE_H: f32 = 34.0;
const ISLAND_VOL_W: f32 = 248.0;
const ISLAND_VOL_H: f32 = 42.0;
const ISLAND_NOTIF_W: f32 = 344.0;
const ISLAND_NOTIF_H: f32 = 66.0;
const ISLAND_HOVER_W: f32 = 388.0;
const ISLAND_HOVER_H: f32 = 90.0;

const WIDGETS_W: i32 = 264;
const WIDGETS_H: i32 = 336;
const CAL_W: i32 = 280;
const CAL_H: i32 = 276;
const QS_W: i32 = 280;
const QS_H: i32 = 240;
const CALL_W: i32 = 260;
const CALL_H: i32 = 152;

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
    calls: CallManager,
    status: SystemStatus,
    call: CallState,
    windows: Vec<WindowItem>,
    shared: Arc<Mutex<SharedAsyncState>>,
    last_media_title: String,

    bar_hwnd: HWND,
    bar_surface: LayeredSurface,
    bar_layout: BarLayout,
    bar_hovered: Option<BarHit>,
    bar_tracking_mouse: bool,
    _appbar: AppBarGuard,
    _native_guard: NativeTaskbarGuard,
    tray: TrayIcon,

    island_hwnd: HWND,
    island_surface: LayeredSurface,
    island_mode: IslandMode,
    island_hovered: bool,
    island_w: Spring,
    island_h: Spring,
    island_vol_until: Option<Instant>,
    notifs: NotificationQueue,
    timer: Option<TimerState>,
    last_anim_tick: Instant,

    widgets_hwnd: HWND,
    widgets_surface: LayeredSurface,

    cal_hwnd: HWND,
    cal_surface: LayeredSurface,
    cal_visible: bool,

    qs_hwnd: HWND,
    qs_surface: LayeredSurface,
    qs_visible: bool,

    call_hwnd: HWND,
    call_surface: LayeredSurface,
    call_visible: bool,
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

    // 1. Floating multi-pill Taskbar (per-pixel alpha, zero DWM borders)
    let bar_x = mon.screen.left;
    let bar_w = mon.width().max(640);
    let bar_h = cfg.bar.height.max(46);
    let bar_y = match cfg.bar.position {
        BarPosition::Bottom => mon.screen.bottom - bar_h - cfg.bar.margin,
        BarPosition::Top => mon.screen.top + cfg.bar.margin,
    };

    let bar_hwnd = create_layered_window(
        hinstance,
        w!("GlassBar"),
        bar_x,
        bar_y,
        bar_w,
        bar_h,
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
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

    // 2. Dynamic Island (top-center, borderless per-pixel alpha capsule)
    let island_x = mon.screen.left + (mon.width() - ISLAND_IDLE_W as i32) / 2;
    let island_y = mon.screen.top + cfg.island.top_margin;
    let island_hwnd = create_layered_window(
        hinstance,
        w!("GlassBar Island"),
        island_x,
        island_y,
        ISLAND_IDLE_W as i32,
        ISLAND_IDLE_H as i32,
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
    );
    if !cfg.island.enabled {
        unsafe {
            let _ = ShowWindow(island_hwnd, SW_HIDE);
        }
    }

    // 3. Desktop Widgets (desktop-layer borderless glass cards)
    let widgets_x = mon.screen.right - WIDGETS_W - cfg.widgets.right_margin;
    let widgets_y = mon.screen.top + cfg.widgets.top_margin;
    let widgets_hwnd = create_layered_window(
        hinstance,
        w!("GlassBar Widgets"),
        widgets_x,
        widgets_y,
        WIDGETS_W,
        WIDGETS_H,
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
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

    // 4. Calendar Flyout
    let cal_x = bar_x + bar_w - CAL_W - 10;
    let cal_y = flyout_y(cfg.bar.position, bar_y, bar_h, CAL_H);
    let cal_hwnd = create_layered_window(
        hinstance,
        w!("GlassBar Calendar"),
        cal_x,
        cal_y,
        CAL_W,
        CAL_H,
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
    );
    unsafe {
        let _ = ShowWindow(cal_hwnd, SW_HIDE);
    }

    // 5. Quick Settings Flyout
    let qs_x = bar_x + bar_w - QS_W - 10;
    let qs_y = flyout_y(cfg.bar.position, bar_y, bar_h, QS_H);
    let qs_hwnd = create_layered_window(
        hinstance,
        w!("GlassBar Quick Settings"),
        qs_x,
        qs_y,
        QS_W,
        QS_H,
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
    );
    unsafe {
        let _ = ShowWindow(qs_hwnd, SW_HIDE);
    }

    // 6. Call Control Flyout (shown on clicking the green Call Pill)
    let call_x = bar_x + bar_w - CALL_W - 220;
    let call_y = flyout_y(cfg.bar.position, bar_y, bar_h, CALL_H);
    let call_hwnd = create_layered_window(
        hinstance,
        w!("GlassBar Call Controls"),
        call_x,
        call_y,
        CALL_W,
        CALL_H,
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
    );
    unsafe {
        let _ = ShowWindow(call_hwnd, SW_HIDE);
    }

    let mut monitor = SystemMonitor::new();
    let mut calls = CallManager::new();
    let status = monitor.poll();
    let excluded = [
        bar_hwnd.0 as isize,
        island_hwnd.0 as isize,
        widgets_hwnd.0 as isize,
        cal_hwnd.0 as isize,
        qs_hwnd.0 as isize,
        call_hwnd.0 as isize,
    ];
    let windows = enumerate_windows(&excluded);
    let call = calls.poll(&windows, status.volume);
    let bar_layout = BarLayout::compute(
        bar_w as f32,
        bar_h as f32,
        &cfg.bar.pinned_apps,
        &windows,
        call.active,
        false,
    );

    let bar_surface = d2d
        .create_layered_surface(bar_hwnd, bar_w as u32, bar_h as u32)
        .expect("bar surface");
    let island_surface = d2d
        .create_layered_surface(island_hwnd, ISLAND_IDLE_W as u32, ISLAND_IDLE_H as u32)
        .expect("island surface");
    let widgets_surface = d2d
        .create_layered_surface(widgets_hwnd, WIDGETS_W as u32, WIDGETS_H as u32)
        .expect("widgets surface");
    let cal_surface = d2d
        .create_layered_surface(cal_hwnd, CAL_W as u32, CAL_H as u32)
        .expect("calendar surface");
    let qs_surface = d2d
        .create_layered_surface(qs_hwnd, QS_W as u32, QS_H as u32)
        .expect("qs surface");
    let call_surface = d2d
        .create_layered_surface(call_hwnd, CALL_W as u32, CALL_H as u32)
        .expect("call surface");

    let shared = Arc::new(Mutex::new(SharedAsyncState::default()));
    spawn_background_worker(Arc::clone(&shared), cfg.widgets.weather.clone());

    let mut state = AppState {
        cfg,
        cfg_path,
        d2d,
        monitor,
        calls,
        status,
        call,
        windows,
        shared,
        last_media_title: String::new(),
        bar_hwnd,
        bar_surface,
        bar_layout,
        bar_hovered: None,
        bar_tracking_mouse: false,
        _appbar: appbar,
        _native_guard: native_guard,
        tray,
        island_hwnd,
        island_surface,
        island_mode: IslandMode::Compact,
        island_hovered: false,
        island_w: Spring::smooth(ISLAND_IDLE_W),
        island_h: Spring::smooth(ISLAND_IDLE_H),
        island_vol_until: None,
        notifs: NotificationQueue::default(),
        timer: None,
        last_anim_tick: Instant::now(),
        widgets_hwnd,
        widgets_surface,
        cal_hwnd,
        cal_surface,
        cal_visible: false,
        qs_hwnd,
        qs_surface,
        qs_visible: false,
        call_hwnd,
        call_surface,
        call_visible: false,
    };

    state.render_all();

    APP.with(|cell| {
        *cell.borrow_mut() = Some(state);
    });

    unsafe {
        let _ = SetTimer(bar_hwnd, TIMER_POLL_ID, 1000, None);
        let _ = SetTimer(bar_hwnd, TIMER_ANIM_ID, 16, None);
    }

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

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
        lpszClassName: w!("GlassBarLayeredClass"),
        ..Default::default()
    };
    unsafe {
        RegisterClassExW(&wc);
    }
}

fn create_layered_window(
    hinstance: HINSTANCE,
    title: PCWSTR,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    ex_style: windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
) -> HWND {
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            w!("GlassBarLayeredClass"),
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
    disable_dwm_frame(hwnd);
    hwnd
}

fn request_mouse_leave(hwnd: HWND) {
    let mut tme = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    unsafe {
        let _ = TrackMouseEvent(&mut tme);
    }
}

impl AppState {
    fn excluded_hwnds(&self) -> [isize; 6] {
        [
            self.bar_hwnd.0 as isize,
            self.island_hwnd.0 as isize,
            self.widgets_hwnd.0 as isize,
            self.cal_hwnd.0 as isize,
            self.qs_hwnd.0 as isize,
            self.call_hwnd.0 as isize,
        ]
    }

    fn snapshot_async(&self) -> (MediaState, Option<WeatherData>) {
        self.shared
            .lock()
            .map(|g| (g.media.clone(), g.weather.clone()))
            .unwrap_or_default()
    }

    /// Recomputes the desired Island mode & target spring dimensions based on
    /// priority: Hover > Queued Notification > Volume HUD > Active Compact > Idle Compact.
    fn update_island_targets(&mut self, media: &MediaState) {
        let now = Instant::now();
        let active_notif = self.notifs.tick(now).is_some();
        let vol_active = self.island_vol_until.is_some_and(|t| now < t);
        if !vol_active {
            self.island_vol_until = None;
        }

        let (mode, tw, th) = if self.island_hovered {
            (IslandMode::HoveredControls, ISLAND_HOVER_W, ISLAND_HOVER_H)
        } else if active_notif {
            (IslandMode::Notification, ISLAND_NOTIF_W, ISLAND_NOTIF_H)
        } else if vol_active {
            (IslandMode::VolumeHud, ISLAND_VOL_W, ISLAND_VOL_H)
        } else if self.call.active
            || self.timer.is_some()
            || (media.active && !media.title.is_empty())
        {
            (IslandMode::Compact, ISLAND_ACTIVE_W, ISLAND_ACTIVE_H)
        } else {
            (IslandMode::Compact, ISLAND_IDLE_W, ISLAND_IDLE_H)
        };

        self.island_mode = mode;
        self.island_w.set_target(tw);
        self.island_h.set_target(th);
    }

    fn hide_all_flyouts(&mut self) {
        self.cal_visible = false;
        self.qs_visible = false;
        self.call_visible = false;
        unsafe {
            let _ = ShowWindow(self.cal_hwnd, SW_HIDE);
            let _ = ShowWindow(self.qs_hwnd, SW_HIDE);
            let _ = ShowWindow(self.call_hwnd, SW_HIDE);
        }
    }

    fn toggle_calendar(&mut self) {
        let next = !self.cal_visible;
        self.hide_all_flyouts();
        self.cal_visible = next;
        if next {
            unsafe {
                let _ = ShowWindow(self.cal_hwnd, SW_SHOWNOACTIVATE);
            }
            self.render_cal();
        }
    }

    fn toggle_quick_settings(&mut self) {
        let next = !self.qs_visible;
        self.hide_all_flyouts();
        self.qs_visible = next;
        if next {
            unsafe {
                let _ = ShowWindow(self.qs_hwnd, SW_SHOWNOACTIVATE);
            }
            self.render_qs();
        }
    }

    fn toggle_call_flyout(&mut self) {
        let next = !self.call_visible;
        self.hide_all_flyouts();
        self.call_visible = next;
        if next {
            unsafe {
                let _ = ShowWindow(self.call_hwnd, SW_SHOWNOACTIVATE);
            }
            self.render_call();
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
        if self.qs_visible {
            self.render_qs();
        }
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
        if self.qs_visible {
            self.render_qs();
        }
    }

    fn toggle_quick_timer(&mut self) {
        if self.timer.is_some() {
            self.timer = None;
            self.notifs.push(IslandNotification {
                app: "Timer".into(),
                title: "Timer cancelled".into(),
                body: "Countdown cleared".into(),
                duration_ms: 1800,
            });
        } else {
            self.timer = Some(TimerState::start("Focus Timer", 300));
            self.notifs.push(IslandNotification {
                app: "Timer".into(),
                title: "5:00 Timer Started".into(),
                body: "Counting down in Dynamic Island".into(),
                duration_ms: 2200,
            });
        }
    }

    fn on_poll_tick(&mut self) {
        let now = Instant::now();
        self.status = self.monitor.poll();
        self.windows = enumerate_windows(&self.excluded_hwnds());

        let prev_call_active = self.call.active;
        self.call = self.calls.poll(&self.windows, self.status.volume);
        if self.call.active && !prev_call_active {
            self.notifs.push(IslandNotification {
                app: self.call.app_name.clone(),
                title: "Call Active".into(),
                body: "Click the green pill to manage mic & volume".into(),
                duration_ms: 3000,
            });
        } else if !self.call.active && self.call_visible {
            self.call_visible = false;
            unsafe {
                let _ = ShowWindow(self.call_hwnd, SW_HIDE);
            }
        }

        // Check timer completion
        if let Some(ref t) = self.timer {
            if t.remaining(now).is_zero() {
                let label = t.label.clone();
                self.timer = None;
                self.notifs.push(IslandNotification {
                    app: "Timer".into(),
                    title: format!("{label} Finished"),
                    body: "Time is up!".into(),
                    duration_ms: 4000,
                });
            }
        }

        let (media, weather) = self.snapshot_async();

        // Announce new track in notification queue when media song changes
        if media.playing && !media.title.is_empty() && media.title != self.last_media_title {
            self.last_media_title = media.title.clone();
            if !self.island_hovered {
                self.notifs.push(IslandNotification {
                    app: "Now Playing".into(),
                    title: media.title.clone(),
                    body: if media.artist.is_empty() {
                        "Media".into()
                    } else {
                        media.artist.clone()
                    },
                    duration_ms: 2600,
                });
            }
        }

        self.bar_layout = BarLayout::compute(
            self.bar_layout.width,
            self.bar_layout.height,
            &self.cfg.bar.pinned_apps,
            &self.windows,
            self.call.active,
            weather.is_some(),
        );

        self.update_island_targets(&media);
        self.render_all();
    }

    fn on_anim_tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_anim_tick).as_secs_f32();
        self.last_anim_tick = now;

        let (media, _) = self.snapshot_async();
        self.update_island_targets(&media);

        if !self.island_w.is_moving() && !self.island_h.is_moving() {
            return;
        }
        self.island_w.step(dt);
        self.island_h.step(dt);

        if self.cfg.island.enabled {
            self.render_island_now(&media);
        }
    }

    fn render_all(&mut self) {
        let (media, weather) = self.snapshot_async();
        self.render_bar(weather.as_ref());
        if self.cfg.island.enabled {
            self.render_island_now(&media);
        }
        if self.cfg.widgets.enabled {
            self.render_widgets(weather.as_ref());
        }
        if self.cal_visible {
            self.render_cal();
        }
        if self.qs_visible {
            self.render_qs();
        }
        if self.call_visible {
            self.render_call();
        }
    }

    fn render_bar(&mut self, weather: Option<&WeatherData>) {
        render_taskbar(
            &self.d2d,
            &mut self.bar_surface,
            &self.bar_layout,
            &self.status,
            weather,
            &self.call,
            &self.cfg,
            &self.bar_hovered,
            |hwnd, path| extract_app_icon(hwnd, path).map(|i| (i.width, i.height, i.bgra)),
        );
    }

    fn render_island_now(&mut self, media: &MediaState) {
        let w = self.island_w.value.round().max(1.0) as u32;
        let h = self.island_h.value.round().max(1.0) as u32;
        self.island_surface.resize(w, h);
        let mon = primary_monitor();
        let x = mon.screen.left + (mon.width() - w as i32) / 2;
        let y = mon.screen.top + self.cfg.island.top_margin;
        render_island(
            &self.d2d,
            &self.island_surface,
            w as f32,
            h as f32,
            (x, y),
            &self.island_mode,
            media,
            &self.status,
            &self.call,
            self.timer.as_ref(),
            self.notifs.current(),
            self.cfg.accent_rgb(),
        );
    }

    fn render_widgets(&self, weather: Option<&WeatherData>) {
        render_widgets_panel(
            &self.d2d,
            &self.widgets_surface,
            WIDGETS_W as f32,
            WIDGETS_H as f32,
            &self.status,
            weather,
            &self.cfg,
        );
    }

    fn render_cal(&self) {
        render_calendar_flyout(
            &self.d2d,
            &self.cal_surface,
            CAL_W as f32,
            CAL_H as f32,
            &self.status,
            self.cfg.accent_rgb(),
        );
    }

    fn render_qs(&self) {
        render_quick_settings(
            &self.d2d,
            &self.qs_surface,
            QS_W as f32,
            QS_H as f32,
            &self.status,
            &self.cfg,
            is_native_taskbar_hidden(),
        );
    }

    fn render_call(&self) {
        render_call_flyout(
            &self.d2d,
            &self.call_surface,
            CALL_W as f32,
            CALL_H as f32,
            &self.call,
            self.cfg.accent_rgb(),
        );
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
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
                        if !app.bar_tracking_mouse {
                            app.bar_tracking_mouse = true;
                            request_mouse_leave(hwnd);
                        }
                        let hit = app.bar_layout.hit_test(x, y);
                        if hit != app.bar_hovered {
                            app.bar_hovered = hit;
                            let (_, w) = app.snapshot_async();
                            app.render_bar(w.as_ref());
                        }
                    } else if hwnd == app.island_hwnd && !app.island_hovered {
                        app.island_hovered = true;
                        request_mouse_leave(hwnd);
                        let (m, _) = app.snapshot_async();
                        app.update_island_targets(&m);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if hwnd == app.bar_hwnd {
                        app.bar_tracking_mouse = false;
                        if app.bar_hovered.is_some() {
                            app.bar_hovered = None;
                            let (_, w) = app.snapshot_async();
                            app.render_bar(w.as_ref());
                        }
                    } else if hwnd == app.island_hwnd && app.island_hovered {
                        app.island_hovered = false;
                        let (m, _) = app.snapshot_async();
                        app.update_island_targets(&m);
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
                                BarHit::CallPill => app.toggle_call_flyout(),
                                BarHit::WeatherItem => app.toggle_widgets_visibility(),
                                BarHit::WifiItem => open_wifi_settings(),
                                BarHit::VolumeItem => app.toggle_quick_settings(),
                                BarHit::CalendarClockItem => app.toggle_calendar(),
                            }
                        }
                    } else if hwnd == app.island_hwnd {
                        let ctrls =
                            IslandControlsLayout::compute(app.island_w.value, app.island_h.value);
                        match ctrls.hit_test(x, y) {
                            IslandHit::PrevTrack => {
                                std::thread::spawn(|| send_media_action(MediaAction::Previous));
                            }
                            IslandHit::PlayPause => {
                                std::thread::spawn(|| {
                                    send_media_action(MediaAction::TogglePlayPause)
                                });
                            }
                            IslandHit::NextTrack => {
                                std::thread::spawn(|| send_media_action(MediaAction::Next));
                            }
                            IslandHit::VolumeSlider(pct) => {
                                let level = pct as f32 / 100.0;
                                app.monitor.set_volume(level);
                                app.status.volume = level;
                                app.status.muted = false;
                                let (m, w) = app.snapshot_async();
                                app.render_island_now(&m);
                                app.render_bar(w.as_ref());
                            }
                            IslandHit::TimerToggle => {
                                app.toggle_quick_timer();
                                let (m, _) = app.snapshot_async();
                                app.update_island_targets(&m);
                                app.render_island_now(&m);
                            }
                            IslandHit::Body => {}
                        }
                    } else if hwnd == app.qs_hwnd {
                        if let Some(hit) = quick_settings_hit_test(QS_W as f32, x, y) {
                            match hit {
                                QuickSettingsHit::VolumeSlider(pct) => {
                                    let level = pct as f32 / 100.0;
                                    app.monitor.set_volume(level);
                                    app.status.volume = level;
                                    app.status.muted = false;
                                    app.render_qs();
                                    let (_, w) = app.snapshot_async();
                                    app.render_bar(w.as_ref());
                                }
                                QuickSettingsHit::ToggleMute => {
                                    app.status.muted = app.monitor.toggle_mute();
                                    app.render_qs();
                                    let (_, w) = app.snapshot_async();
                                    app.render_bar(w.as_ref());
                                }
                                QuickSettingsHit::ToggleIsland => app.toggle_island_visibility(),
                                QuickSettingsHit::ToggleWidgets => app.toggle_widgets_visibility(),
                                QuickSettingsHit::ToggleNativeTaskbar => {
                                    let next = !is_native_taskbar_hidden();
                                    set_native_taskbar_hidden(next);
                                    app.render_qs();
                                }
                                QuickSettingsHit::OpenConfig => {
                                    let path_str = app.cfg_path.to_string_lossy().to_string();
                                    launch_command("notepad.exe", &path_str);
                                }
                            }
                        }
                    } else if hwnd == app.call_hwnd {
                        if let Some(hit) = call_flyout_hit_test(CALL_W as f32, x, y) {
                            match hit {
                                CallFlyoutHit::ToggleMic => {
                                    app.call.mic_muted = app.calls.toggle_mic_mute();
                                    app.render_call();
                                    let (_, w) = app.snapshot_async();
                                    app.render_bar(w.as_ref());
                                }
                                CallFlyoutHit::OpenCallApp => {
                                    if let Some(h) = app.call.hwnd {
                                        focus_window(h);
                                    }
                                }
                                CallFlyoutHit::CallVolumeSlider(pct) => {
                                    let level = pct as f32 / 100.0;
                                    app.monitor.set_volume(level);
                                    app.status.volume = level;
                                    app.call.call_volume = level;
                                    app.render_call();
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
                    if hwnd == app.bar_hwnd || hwnd == app.island_hwnd {
                        let new_vol = app.monitor.adjust_volume(delta * 0.05);
                        app.status.volume = new_vol;
                        app.status.muted = false;
                        if app.cfg.island.enabled && app.cfg.island.show_volume_hud {
                            app.island_vol_until = Some(Instant::now() + Duration::from_secs(2));
                        }
                        let (m, w) = app.snapshot_async();
                        app.update_island_targets(&m);
                        app.render_bar(w.as_ref());
                        if app.cfg.island.enabled {
                            app.render_island_now(&m);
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
                            app.island_hovered = !app.island_hovered;
                            let (m, _) = app.snapshot_async();
                            app.update_island_targets(&m);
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
                            app.render_all();
                        }
                        MENU_START_TIMER => {
                            app.toggle_quick_timer();
                            let (m, _) = app.snapshot_async();
                            app.update_island_targets(&m);
                        }
                        MENU_TEST_NOTIFS => {
                            app.notifs.push(IslandNotification {
                                app: "Messages".into(),
                                title: "First Notification".into(),
                                body: "Enters smoothly, then makes room for the next".into(),
                                duration_ms: 2600,
                            });
                            app.notifs.push(IslandNotification {
                                app: "Calendar".into(),
                                title: "Second Notification".into(),
                                body: "Queued right behind — taking turns one by one".into(),
                                duration_ms: 2600,
                            });
                            let (m, _) = app.snapshot_async();
                            app.update_island_targets(&m);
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
