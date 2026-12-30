use crate::d2d::{LayeredSurface, TextAlign};
use crate::vector_icons::{
    draw_mic_icon, draw_start_icon, draw_volume_icon, draw_weather_icon, draw_wifi_icon,
};
use crate::D2DContext;
use glassbar_core::config::AppConfig;
use glassbar_core::layout::{BarHit, BarIconSlot, BarLayout, RectF};
use glassbar_core::model::{CallState, SystemStatus, WeatherData};

#[allow(clippy::too_many_arguments)]
pub fn render_taskbar<F>(
    ctx: &D2DContext,
    surface: &mut LayeredSurface,
    layout: &BarLayout,
    status: &SystemStatus,
    weather: Option<&WeatherData>,
    call: &CallState,
    cfg: &AppConfig,
    hovered: &Option<BarHit>,
    icon_loader: F,
) where
    F: Fn(Option<isize>, &str) -> Option<(u32, u32, Vec<u8>)>,
{
    let (ar, ag, ab) = cfg.accent_rgb();
    let alpha = (cfg.bar.glass_alpha as f32 / 255.0).clamp(0.45, 0.94);
    let pill_radius = (layout.apps_pill.h * 0.5).min(cfg.bar.corner_radius.max(14.0));

    surface.begin();

    // 1. Center Apps Pill (Start + Pinned icons + Open App icons — icon-only!)
    surface.draw_glass_pill(layout.apps_pill, pill_radius, alpha);

    // Start icon button
    if matches!(hovered, Some(BarHit::StartButton)) {
        surface.fill_rounded(layout.start_rect, 10.0, (1.0, 1.0, 1.0, 0.14));
    }
    draw_start_icon(surface, layout.start_rect, (ar, ag, ab, 0.96));

    // Pinned app icons
    for slot in &layout.pinned_slots {
        draw_app_slot(ctx, surface, slot, hovered, (ar, ag, ab), &icon_loader);
    }

    // Subtle divider between pinned and running apps
    if !layout.pinned_slots.is_empty() && !layout.window_slots.is_empty() {
        if let Some(last_pin) = layout.pinned_slots.last() {
            let div_x = last_pin.rect.right() + 7.5;
            surface.draw_line(
                div_x,
                layout.apps_pill.y + 11.0,
                div_x,
                layout.apps_pill.bottom() - 11.0,
                1.0,
                (1.0, 1.0, 1.0, 0.14),
            );
        }
    }

    // Open app icons (with optional download progress ring!)
    for slot in &layout.window_slots {
        draw_app_slot(ctx, surface, slot, hovered, (ar, ag, ab), &icon_loader);
    }

    // 2. Conditional Call Pill (ONLY shown when a call is active)
    if let Some(cp) = layout.call_pill {
        let is_hov = matches!(hovered, Some(BarHit::CallPill));
        surface.draw_glass_pill(cp, cp.h * 0.5, alpha);
        if is_hov {
            surface.fill_rounded(cp, cp.h * 0.5, (0.20, 0.88, 0.48, 0.18));
        }
        // Glowing green live call indicator dot
        let dot_x = cp.x + 15.0;
        let dot_y = cp.y + cp.h * 0.5;
        surface.fill_circle(dot_x, dot_y, 6.5, (0.18, 0.88, 0.45, 0.25));
        surface.fill_circle(dot_x, dot_y, 4.0, (0.22, 0.94, 0.50, 1.0));
        // Mic icon next to green dot
        draw_mic_icon(surface, cp.x + 33.0, dot_y, call.mic_muted);
    }

    // 3. Right Info Pill (Weather icon+deg | Wi-Fi | Volume | "Thu 14" | Clock)
    surface.draw_glass_pill(layout.info_pill, pill_radius, alpha);

    // Weather (icon + degrees only)
    if let Some(w) = weather {
        if layout.weather_rect.w > 0.0 {
            if matches!(hovered, Some(BarHit::WeatherItem)) {
                surface.fill_rounded(
                    inset_rect(layout.weather_rect, 3.0),
                    10.0,
                    (1.0, 1.0, 1.0, 0.10),
                );
            }
            let icon_cx = layout.weather_rect.x + 16.0;
            let icon_cy = layout.weather_rect.y + layout.weather_rect.h * 0.5;
            draw_weather_icon(surface, icon_cx, icon_cy, w.kind());
            surface.draw_text(
                &w.display_temp(),
                &ctx.font_body,
                RectF::new(
                    layout.weather_rect.x + 28.0,
                    layout.weather_rect.y,
                    layout.weather_rect.w - 30.0,
                    layout.weather_rect.h,
                ),
                (0.96, 0.98, 1.0, 0.95),
                TextAlign::Left,
            );
        }
    }

    // Wi-Fi icon
    if matches!(hovered, Some(BarHit::WifiItem)) {
        surface.fill_rounded(
            inset_rect(layout.wifi_rect, 4.0),
            10.0,
            (1.0, 1.0, 1.0, 0.12),
        );
    }
    draw_wifi_icon(
        surface,
        layout.wifi_rect.x + layout.wifi_rect.w * 0.5,
        layout.wifi_rect.y + layout.wifi_rect.h * 0.5,
        status.online,
    );

    // Volume icon
    if matches!(hovered, Some(BarHit::VolumeItem)) {
        surface.fill_rounded(
            inset_rect(layout.volume_rect, 4.0),
            10.0,
            (1.0, 1.0, 1.0, 0.12),
        );
    }
    draw_volume_icon(
        surface,
        layout.volume_rect.x + layout.volume_rect.w * 0.5,
        layout.volume_rect.y + layout.volume_rect.h * 0.5,
        status.volume,
        status.muted,
    );

    // Hairline separator before Calendar & Clock
    let sep_x = layout.clock_rect.x - 3.0;
    surface.draw_line(
        sep_x,
        layout.info_pill.y + 11.0,
        sep_x,
        layout.info_pill.bottom() - 11.0,
        1.0,
        (1.0, 1.0, 1.0, 0.13),
    );

    // Calendar ("Thu 14") + Clock
    if matches!(hovered, Some(BarHit::CalendarClockItem)) {
        surface.fill_rounded(
            inset_rect(layout.clock_rect, 3.0),
            10.0,
            (1.0, 1.0, 1.0, 0.10),
        );
    }
    let date_str = status.now.format_weekday_day();
    let time_str = status
        .now
        .format_time(cfg.bar.use_24h_clock, cfg.bar.show_seconds);
    let combined = format!("{date_str}   {time_str}");
    surface.draw_text(
        &combined,
        &ctx.font_body,
        layout.clock_rect,
        (0.97, 0.98, 1.0, 0.96),
        TextAlign::Center,
    );

    surface.present(None);
}

fn draw_app_slot<F>(
    ctx: &D2DContext,
    surface: &mut LayeredSurface,
    slot: &BarIconSlot,
    hovered: &Option<BarHit>,
    accent: (f32, f32, f32),
    icon_loader: &F,
) where
    F: Fn(Option<isize>, &str) -> Option<(u32, u32, Vec<u8>)>,
{
    let (ar, ag, ab) = accent;
    let is_hov = hovered.as_ref() == Some(&slot.hit);
    let r = slot.rect;

    if slot.is_active {
        surface.fill_rounded(r, 10.0, (1.0, 1.0, 1.0, 0.14));
    } else if is_hov {
        surface.fill_rounded(r, 10.0, (1.0, 1.0, 1.0, 0.10));
    }

    // Real app icon (centered, 22x22)
    let icon_size = (r.w - 11.0).clamp(18.0, 24.0);
    let icon_rect = RectF::new(
        r.x + (r.w - icon_size) * 0.5,
        r.y + (r.h - icon_size) * 0.5 - 1.0,
        icon_size,
        icon_size,
    );
    let opacity = if slot.is_minimized { 0.55 } else { 1.0 };
    let key = if !slot.exe_path.is_empty() {
        slot.exe_path.clone()
    } else if let Some(h) = slot.hwnd {
        format!("hwnd:{h}")
    } else {
        slot.monogram.clone()
    };

    let drew_icon = surface.draw_cached_icon(
        &key,
        || icon_loader(slot.hwnd, &slot.exe_path),
        icon_rect,
        opacity,
    );

    if !drew_icon {
        // Clean monogram fallback if Windows couldn't provide an icon
        surface.fill_rounded(icon_rect, 6.0, (ar, ag, ab, 0.28));
        surface.draw_text(
            &slot.monogram,
            &ctx.font_xs,
            icon_rect,
            (1.0, 1.0, 1.0, opacity),
            TextAlign::Center,
        );
    }

    // Download progress ring around the icon when downloading!
    if let Some(progress) = slot.download_progress {
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5 - 1.0;
        let ring_r = icon_size * 0.5 + 3.2;
        surface.stroke_circle(cx, cy, ring_r, 2.0, (1.0, 1.0, 1.0, 0.16));
        surface.stroke_arc(cx, cy, ring_r, progress, 2.2, (0.25, 0.90, 0.58, 0.98));
    }

    // Active / running indicator pill at bottom of icon slot
    if slot.hwnd.is_some() {
        let ind_w = if slot.is_active { 12.0 } else { 4.0 };
        let ind_rect = RectF::new(r.x + (r.w - ind_w) * 0.5, r.bottom() - 2.5, ind_w, 2.4);
        let ind_col = if slot.is_active {
            (ar, ag, ab, 1.0)
        } else {
            (1.0, 1.0, 1.0, 0.45)
        };
        surface.fill_rounded(ind_rect, 1.2, ind_col);
    }
}

fn inset_rect(r: RectF, pad: f32) -> RectF {
    RectF::new(
        r.x + pad,
        r.y + pad,
        (r.w - pad * 2.0).max(2.0),
        (r.h - pad * 2.0).max(2.0),
    )
}
