use crate::d2d::{D2DContext, LayeredSurface, TextAlign};
use glassbar_core::config::AppConfig;
use glassbar_core::layout::RectF;
use glassbar_core::model::{month_calendar_meta, CallState, SystemStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickSettingsHit {
    VolumeSlider(u8),
    ToggleMute,
    ToggleIsland,
    ToggleWidgets,
    ToggleNativeTaskbar,
    OpenConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallFlyoutHit {
    ToggleMic,
    OpenCallApp,
    CallVolumeSlider(u8),
}

pub fn render_calendar_flyout(
    ctx: &D2DContext,
    surface: &LayeredSurface,
    width: f32,
    height: f32,
    status: &SystemStatus,
    accent: (f32, f32, f32),
) {
    let (ar, ag, ab) = accent;
    surface.begin();

    surface.draw_glass_pill(RectF::new(0.0, 0.0, width, height), 20.0, 0.92);

    let header = format!("{} {}", status.now.month_name(), status.now.year);
    surface.draw_text(
        &header,
        &ctx.font_title,
        RectF::new(18.0, 14.0, width - 36.0, 28.0),
        (1.0, 1.0, 1.0, 0.98),
        TextAlign::Left,
    );

    let days_hdr = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
    let cell_w = (width - 28.0) / 7.0;
    let cell_h = 30.0_f32;
    for (i, d) in days_hdr.iter().enumerate() {
        surface.draw_text(
            d,
            &ctx.font_small,
            RectF::new(14.0 + i as f32 * cell_w, 48.0, cell_w, 20.0),
            (0.72, 0.78, 0.86, 0.80),
            TextAlign::Center,
        );
    }

    let (first_dow, total_days) = month_calendar_meta(status.now.year, status.now.month);
    for day in 1..=total_days {
        let slot = first_dow + (day - 1);
        let col = slot % 7;
        let row = slot / 7;
        let rect = RectF::new(
            14.0 + col as f32 * cell_w,
            72.0 + row as f32 * cell_h,
            cell_w,
            cell_h,
        );
        let is_today = day == status.now.day;
        if is_today {
            surface.fill_rounded(
                RectF::new(rect.x + 3.0, rect.y + 2.0, rect.w - 6.0, rect.h - 4.0),
                10.0,
                (ar, ag, ab, 0.95),
            );
        }
        surface.draw_text(
            &day.to_string(),
            &ctx.font_body,
            rect,
            if is_today {
                (0.04, 0.06, 0.09, 1.0)
            } else {
                (0.92, 0.95, 1.0, 0.90)
            },
            TextAlign::Center,
        );
    }

    surface.present(None);
}

pub fn quick_settings_hit_test(width: f32, x: f32, y: f32) -> Option<QuickSettingsHit> {
    let slider = RectF::new(16.0, 62.0, width - 32.0, 26.0);
    if slider.contains(x, y) {
        let ratio = ((x - slider.x) / slider.w).clamp(0.0, 1.0);
        return Some(QuickSettingsHit::VolumeSlider((ratio * 100.0).round() as u8));
    }

    let half_w = (width - 40.0) * 0.5;
    let b_mute = RectF::new(16.0, 102.0, half_w, 36.0);
    let b_island = RectF::new(24.0 + half_w, 102.0, half_w, 36.0);
    let b_widgets = RectF::new(16.0, 146.0, half_w, 36.0);
    let b_native = RectF::new(24.0 + half_w, 146.0, half_w, 36.0);
    let b_cfg = RectF::new(16.0, 192.0, width - 32.0, 32.0);

    if b_mute.contains(x, y) {
        Some(QuickSettingsHit::ToggleMute)
    } else if b_island.contains(x, y) {
        Some(QuickSettingsHit::ToggleIsland)
    } else if b_widgets.contains(x, y) {
        Some(QuickSettingsHit::ToggleWidgets)
    } else if b_native.contains(x, y) {
        Some(QuickSettingsHit::ToggleNativeTaskbar)
    } else if b_cfg.contains(x, y) {
        Some(QuickSettingsHit::OpenConfig)
    } else {
        None
    }
}

pub fn render_quick_settings(
    ctx: &D2DContext,
    surface: &LayeredSurface,
    width: f32,
    height: f32,
    status: &SystemStatus,
    cfg: &AppConfig,
    native_hidden: bool,
) {
    let (ar, ag, ab) = cfg.accent_rgb();
    surface.begin();

    surface.draw_glass_pill(RectF::new(0.0, 0.0, width, height), 20.0, 0.94);

    surface.draw_text(
        "Quick Settings",
        &ctx.font_title,
        RectF::new(18.0, 14.0, width - 36.0, 26.0),
        (1.0, 1.0, 1.0, 0.98),
        TextAlign::Left,
    );

    let vol_lbl = if status.muted {
        "Volume: Muted".to_string()
    } else {
        format!("Volume: {}%", (status.volume * 100.0).round() as u32)
    };
    surface.draw_text(
        &vol_lbl,
        &ctx.font_small,
        RectF::new(18.0, 44.0, width - 36.0, 18.0),
        (0.80, 0.85, 0.92, 0.88),
        TextAlign::Left,
    );

    let track = RectF::new(18.0, 68.0, width - 36.0, 10.0);
    surface.fill_rounded(track, 5.0, (1.0, 1.0, 1.0, 0.16));
    let fill_w = if status.muted {
        0.0
    } else {
        track.w * status.volume.clamp(0.0, 1.0)
    };
    if fill_w > 1.0 {
        surface.fill_rounded(
            RectF::new(track.x, track.y, fill_w, track.h),
            5.0,
            (ar, ag, ab, 0.96),
        );
    }

    let half_w = (width - 40.0) * 0.5;
    draw_toggle_btn(
        ctx,
        surface,
        RectF::new(16.0, 102.0, half_w, 36.0),
        if status.muted { "Unmute" } else { "Mute" },
        status.muted,
        (ar, ag, ab),
    );
    draw_toggle_btn(
        ctx,
        surface,
        RectF::new(24.0 + half_w, 102.0, half_w, 36.0),
        "Island",
        cfg.island.enabled,
        (ar, ag, ab),
    );
    draw_toggle_btn(
        ctx,
        surface,
        RectF::new(16.0, 146.0, half_w, 36.0),
        "Widgets",
        cfg.widgets.enabled,
        (ar, ag, ab),
    );
    draw_toggle_btn(
        ctx,
        surface,
        RectF::new(24.0 + half_w, 146.0, half_w, 36.0),
        "Hide Native",
        native_hidden,
        (ar, ag, ab),
    );

    let cfg_btn = RectF::new(16.0, 192.0, width - 32.0, 32.0);
    surface.fill_rounded(cfg_btn, 10.0, (1.0, 1.0, 1.0, 0.10));
    surface.draw_text(
        "Open config.toml",
        &ctx.font_body,
        cfg_btn,
        (0.95, 0.97, 1.0, 0.95),
        TextAlign::Center,
    );

    surface.present(None);
}

pub fn call_flyout_hit_test(width: f32, x: f32, y: f32) -> Option<CallFlyoutHit> {
    let half_w = (width - 40.0) * 0.5;
    let mic_btn = RectF::new(16.0, 52.0, half_w, 36.0);
    let open_btn = RectF::new(24.0 + half_w, 52.0, half_w, 36.0);
    let slider = RectF::new(16.0, 114.0, width - 32.0, 26.0);

    if mic_btn.contains(x, y) {
        Some(CallFlyoutHit::ToggleMic)
    } else if open_btn.contains(x, y) {
        Some(CallFlyoutHit::OpenCallApp)
    } else if slider.contains(x, y) {
        let ratio = ((x - slider.x) / slider.w).clamp(0.0, 1.0);
        Some(CallFlyoutHit::CallVolumeSlider(
            (ratio * 100.0).round() as u8
        ))
    } else {
        None
    }
}

pub fn render_call_flyout(
    ctx: &D2DContext,
    surface: &LayeredSurface,
    width: f32,
    height: f32,
    call: &CallState,
    accent: (f32, f32, f32),
) {
    let (ar, ag, ab) = accent;
    surface.begin();

    surface.draw_glass_pill(RectF::new(0.0, 0.0, width, height), 20.0, 0.94);

    // Green live call dot + App name
    surface.fill_circle(24.0, 28.0, 5.0, (0.22, 0.94, 0.50, 1.0));
    let title = if call.app_name.is_empty() {
        "Active Call"
    } else {
        call.app_name.as_str()
    };
    surface.draw_text(
        title,
        &ctx.font_title,
        RectF::new(38.0, 14.0, width - 54.0, 28.0),
        (1.0, 1.0, 1.0, 0.98),
        TextAlign::Left,
    );

    let half_w = (width - 40.0) * 0.5;
    draw_toggle_btn(
        ctx,
        surface,
        RectF::new(16.0, 52.0, half_w, 36.0),
        if call.mic_muted { "Mic Off" } else { "Mic On" },
        !call.mic_muted,
        (0.22, 0.92, 0.52),
    );
    draw_toggle_btn(
        ctx,
        surface,
        RectF::new(24.0 + half_w, 52.0, half_w, 36.0),
        "Open App",
        false,
        (ar, ag, ab),
    );

    let vol_lbl = format!(
        "Call Volume: {}%",
        (call.call_volume * 100.0).round() as u32
    );
    surface.draw_text(
        &vol_lbl,
        &ctx.font_small,
        RectF::new(18.0, 98.0, width - 36.0, 16.0),
        (0.80, 0.85, 0.92, 0.88),
        TextAlign::Left,
    );

    let track = RectF::new(18.0, 120.0, width - 36.0, 10.0);
    surface.fill_rounded(track, 5.0, (1.0, 1.0, 1.0, 0.16));
    let fill_w = (track.w * call.call_volume.clamp(0.0, 1.0)).max(2.0);
    surface.fill_rounded(
        RectF::new(track.x, track.y, fill_w, track.h),
        5.0,
        (0.22, 0.92, 0.52, 0.96),
    );

    surface.present(None);
}

fn draw_toggle_btn(
    ctx: &D2DContext,
    surface: &LayeredSurface,
    rect: RectF,
    label: &str,
    active: bool,
    accent: (f32, f32, f32),
) {
    let bg = if active {
        (accent.0, accent.1, accent.2, 0.28)
    } else {
        (1.0, 1.0, 1.0, 0.08)
    };
    surface.fill_rounded(rect, 10.0, bg);
    surface.draw_text(
        label,
        &ctx.font_body,
        rect,
        (1.0, 1.0, 1.0, 0.95),
        TextAlign::Center,
    );
}
