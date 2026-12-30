use crate::d2d::{D2DContext, LayeredSurface, TextAlign};
use crate::vector_icons::draw_weather_icon;
use glassbar_core::config::AppConfig;
use glassbar_core::layout::RectF;
use glassbar_core::model::{SystemStatus, WeatherData};

/// Renders borderless floating glass desktop widgets (Clock, Weather, System Monitor).
pub fn render_widgets_panel(
    ctx: &D2DContext,
    surface: &LayeredSurface,
    width: f32,
    height: f32,
    status: &SystemStatus,
    weather: Option<&WeatherData>,
    cfg: &AppConfig,
) {
    let (ar, ag, ab) = cfg.accent_rgb();
    surface.begin();

    let mut y = 0.0_f32;
    let gap = 12.0_f32;

    if cfg.widgets.show_clock_widget {
        let card = RectF::new(0.0, y, width, 102.0);
        surface.draw_glass_pill(card, 20.0, 0.74);
        let time_str = status.now.format_time(cfg.bar.use_24h_clock, false);
        let date_line = format!(
            "{}, {} {}",
            status.now.weekday_name(),
            status.now.month_name(),
            status.now.day
        );
        surface.draw_text(
            &time_str,
            &ctx.font_hero,
            RectF::new(18.0, y + 14.0, width - 36.0, 48.0),
            (1.0, 1.0, 1.0, 0.98),
            TextAlign::Left,
        );
        surface.draw_text(
            &date_line,
            &ctx.font_body,
            RectF::new(20.0, y + 66.0, width - 40.0, 22.0),
            (ar, ag, ab, 0.94),
            TextAlign::Left,
        );
        y += card.h + gap;
    }

    if cfg.widgets.show_weather_widget {
        let card = RectF::new(0.0, y, width, 92.0);
        surface.draw_glass_pill(card, 20.0, 0.74);
        if let Some(w) = weather {
            surface.draw_text(
                &w.city,
                &ctx.font_small,
                RectF::new(18.0, y + 10.0, width - 36.0, 18.0),
                (0.76, 0.82, 0.90, 0.85),
                TextAlign::Left,
            );
            draw_weather_icon(surface, 32.0, y + 54.0, w.kind());
            surface.draw_text(
                &w.display_temp_unit(),
                &ctx.font_hero,
                RectF::new(50.0, y + 28.0, 112.0, 48.0),
                (1.0, 1.0, 1.0, 0.98),
                TextAlign::Left,
            );
            surface.draw_text(
                w.condition_label(),
                &ctx.font_body,
                RectF::new(152.0, y + 40.0, width - 170.0, 26.0),
                (ar, ag, ab, 0.95),
                TextAlign::Right,
            );
        } else {
            surface.draw_text(
                &cfg.widgets.weather.city,
                &ctx.font_body,
                RectF::new(18.0, y + 18.0, width - 36.0, 22.0),
                (0.92, 0.95, 1.0, 0.92),
                TextAlign::Left,
            );
            surface.draw_text(
                "Loading weather…",
                &ctx.font_small,
                RectF::new(18.0, y + 46.0, width - 36.0, 20.0),
                (0.72, 0.78, 0.86, 0.78),
                TextAlign::Left,
            );
        }
        y += card.h + gap;
    }

    if cfg.widgets.show_system_widget && y + 108.0 <= height + 2.0 {
        let card = RectF::new(0.0, y, width, 108.0);
        surface.draw_glass_pill(card, 20.0, 0.74);
        surface.draw_text(
            "SYSTEM",
            &ctx.font_xs,
            RectF::new(18.0, y + 10.0, width - 36.0, 16.0),
            (0.72, 0.78, 0.86, 0.80),
            TextAlign::Left,
        );

        draw_meter_row(
            ctx,
            surface,
            RectF::new(18.0, y + 32.0, width - 36.0, 28.0),
            "CPU",
            &format!("{:.0}%", status.cpu_percent),
            status.cpu_percent / 100.0,
            (ar, ag, ab, 0.95),
        );
        draw_meter_row(
            ctx,
            surface,
            RectF::new(18.0, y + 68.0, width - 36.0, 28.0),
            "RAM",
            &format!("{:.1}/{:.0} GB", status.ram_used_gb, status.ram_total_gb),
            status.ram_percent / 100.0,
            (0.32, 0.90, 0.62, 0.95),
        );
    }

    surface.present(None);
}

fn draw_meter_row(
    ctx: &D2DContext,
    surface: &LayeredSurface,
    r: RectF,
    label: &str,
    value_text: &str,
    ratio: f32,
    color: (f32, f32, f32, f32),
) {
    surface.draw_text(
        label,
        &ctx.font_body,
        RectF::new(r.x, r.y, 60.0, 16.0),
        (0.95, 0.97, 1.0, 0.95),
        TextAlign::Left,
    );
    surface.draw_text(
        value_text,
        &ctx.font_small,
        RectF::new(r.x + 60.0, r.y, r.w - 60.0, 16.0),
        (0.80, 0.85, 0.92, 0.88),
        TextAlign::Right,
    );
    let track = RectF::new(r.x, r.y + 20.0, r.w, 6.0);
    surface.fill_rounded(track, 3.0, (1.0, 1.0, 1.0, 0.14));
    let fill_w = (track.w * ratio.clamp(0.0, 1.0)).max(2.0);
    surface.fill_rounded(RectF::new(track.x, track.y, fill_w, track.h), 3.0, color);
}
