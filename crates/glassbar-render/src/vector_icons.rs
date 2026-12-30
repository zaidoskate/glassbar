use crate::d2d::LayeredSurface;
use glassbar_core::layout::RectF;
use glassbar_core::model::WeatherKind;

/// Draws crisp vector weather icons (Sun, Moon, Cloud, Rain, Snow, Storm).
pub fn draw_weather_icon(surface: &LayeredSurface, cx: f32, cy: f32, kind: WeatherKind) {
    let sun_col = (1.0, 0.80, 0.28, 0.98);
    let cloud_col = (0.86, 0.91, 0.98, 0.95);
    let rain_col = (0.35, 0.78, 1.0, 0.95);

    match kind {
        WeatherKind::ClearDay => {
            surface.fill_circle(cx, cy, 5.2, sun_col);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let x1 = cx + a.cos() * 7.0;
                let y1 = cy + a.sin() * 7.0;
                let x2 = cx + a.cos() * 9.0;
                let y2 = cy + a.sin() * 9.0;
                surface.draw_line(x1, y1, x2, y2, 1.3, sun_col);
            }
        }
        WeatherKind::ClearNight => {
            surface.fill_circle(cx, cy, 6.0, (0.88, 0.92, 1.0, 0.95));
            surface.fill_circle(cx + 2.8, cy - 2.0, 4.8, (0.075, 0.082, 0.105, 1.0));
        }
        WeatherKind::PartlyCloudy => {
            surface.fill_circle(cx - 3.0, cy - 2.5, 4.2, sun_col);
            draw_cloud_shape(surface, cx + 1.5, cy + 2.0, cloud_col);
        }
        WeatherKind::Cloudy => {
            draw_cloud_shape(surface, cx, cy + 1.0, cloud_col);
        }
        WeatherKind::Rain => {
            draw_cloud_shape(surface, cx, cy - 1.5, cloud_col);
            for dx in [-4.0_f32, 0.0, 4.0] {
                surface.draw_line(cx + dx, cy + 4.5, cx + dx - 1.2, cy + 8.0, 1.4, rain_col);
            }
        }
        WeatherKind::Snow => {
            draw_cloud_shape(surface, cx, cy - 1.5, cloud_col);
            for dx in [-4.0_f32, 0.0, 4.0] {
                surface.fill_circle(cx + dx, cy + 6.5, 1.2, (0.92, 0.96, 1.0, 0.95));
            }
        }
        WeatherKind::Storm => {
            draw_cloud_shape(surface, cx, cy - 1.5, (0.72, 0.78, 0.88, 0.95));
            surface.draw_line(cx + 1.0, cy + 3.0, cx - 1.5, cy + 6.5, 1.6, sun_col);
            surface.draw_line(cx - 1.5, cy + 6.5, cx + 1.5, cy + 9.0, 1.6, sun_col);
        }
    }
}

fn draw_cloud_shape(surface: &LayeredSurface, cx: f32, cy: f32, color: (f32, f32, f32, f32)) {
    surface.fill_circle(cx - 3.5, cy + 0.5, 3.6, color);
    surface.fill_circle(cx + 0.5, cy - 1.5, 4.3, color);
    surface.fill_circle(cx + 4.2, cy + 0.8, 3.2, color);
    surface.fill_rounded(RectF::new(cx - 6.8, cy + 0.4, 13.8, 3.6), 1.8, color);
}

/// Crisp vector Wi-Fi signal icon.
pub fn draw_wifi_icon(surface: &LayeredSurface, cx: f32, cy: f32, online: bool) {
    let col = if online {
        (0.94, 0.97, 1.0, 0.92)
    } else {
        (0.95, 0.42, 0.42, 0.90)
    };
    let by = cy + 5.0;
    surface.fill_circle(cx, by, 1.5, col);
    // Concentric signal bars (clean minimalist arcs approximated by subtle top curves)
    surface.draw_line(cx - 3.5, by - 3.2, cx, by - 4.8, 1.5, col);
    surface.draw_line(cx, by - 4.8, cx + 3.5, by - 3.2, 1.5, col);

    surface.draw_line(cx - 6.2, by - 6.2, cx, by - 8.4, 1.5, col);
    surface.draw_line(cx, by - 8.4, cx + 6.2, by - 6.2, 1.5, col);

    if !online {
        surface.draw_line(cx - 6.0, cy - 5.0, cx + 6.0, cy + 6.0, 1.6, col);
    }
}

/// Crisp vector speaker + volume wave icon.
pub fn draw_volume_icon(surface: &LayeredSurface, cx: f32, cy: f32, volume: f32, muted: bool) {
    let col = if muted {
        (0.95, 0.45, 0.45, 0.92)
    } else {
        (0.94, 0.97, 1.0, 0.92)
    };
    // Speaker body
    surface.fill_rounded(RectF::new(cx - 6.5, cy - 2.6, 3.6, 5.2), 1.0, col);
    surface.draw_line(cx - 3.0, cy - 2.5, cx + 0.5, cy - 5.5, 1.8, col);
    surface.draw_line(cx + 0.5, cy - 5.5, cx + 0.5, cy + 5.5, 1.8, col);
    surface.draw_line(cx + 0.5, cy + 5.5, cx - 3.0, cy + 2.5, 1.8, col);

    if muted || volume <= 0.01 {
        surface.draw_line(cx + 3.0, cy - 3.0, cx + 7.2, cy + 3.0, 1.5, col);
        surface.draw_line(cx + 7.2, cy - 3.0, cx + 3.0, cy + 3.0, 1.5, col);
    } else {
        surface.draw_line(cx + 3.5, cy - 2.5, cx + 4.3, cy, 1.4, col);
        surface.draw_line(cx + 4.3, cy, cx + 3.5, cy + 2.5, 1.4, col);
        if volume > 0.45 {
            surface.draw_line(cx + 6.0, cy - 4.5, cx + 7.2, cy, 1.4, col);
            surface.draw_line(cx + 7.2, cy, cx + 6.0, cy + 4.5, 1.4, col);
        }
    }
}

/// Minimalist 4-tile Windows Start icon.
pub fn draw_start_icon(surface: &LayeredSurface, r: RectF, color: (f32, f32, f32, f32)) {
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    let s = 5.4;
    let g = 1.6;
    surface.fill_rounded(RectF::new(cx - s - g, cy - s - g, s, s), 1.6, color);
    surface.fill_rounded(RectF::new(cx + g, cy - s - g, s, s), 1.6, color);
    surface.fill_rounded(RectF::new(cx - s - g, cy + g, s, s), 1.6, color);
    surface.fill_rounded(RectF::new(cx + g, cy + g, s, s), 1.6, color);
}

/// Crisp vector media transport icons (Prev, Play/Pause, Next).
pub fn draw_media_prev(surface: &LayeredSurface, r: RectF, col: (f32, f32, f32, f32)) {
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    surface.fill_rounded(RectF::new(cx - 5.2, cy - 4.5, 2.0, 9.0), 0.8, col);
    surface.draw_line(cx + 4.0, cy - 4.5, cx - 2.0, cy, 2.0, col);
    surface.draw_line(cx - 2.0, cy, cx + 4.0, cy + 4.5, 2.0, col);
}

pub fn draw_media_next(surface: &LayeredSurface, r: RectF, col: (f32, f32, f32, f32)) {
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    surface.fill_rounded(RectF::new(cx + 3.2, cy - 4.5, 2.0, 9.0), 0.8, col);
    surface.draw_line(cx - 4.0, cy - 4.5, cx + 2.0, cy, 2.0, col);
    surface.draw_line(cx + 2.0, cy, cx - 4.0, cy + 4.5, 2.0, col);
}

pub fn draw_media_play_pause(
    surface: &LayeredSurface,
    r: RectF,
    playing: bool,
    col: (f32, f32, f32, f32),
) {
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    if playing {
        surface.fill_rounded(RectF::new(cx - 4.2, cy - 5.0, 2.8, 10.0), 1.2, col);
        surface.fill_rounded(RectF::new(cx + 1.4, cy - 5.0, 2.8, 10.0), 1.2, col);
    } else {
        surface.draw_line(cx - 3.0, cy - 5.0, cx + 4.8, cy, 2.2, col);
        surface.draw_line(cx + 4.8, cy, cx - 3.0, cy + 5.0, 2.2, col);
        surface.draw_line(cx - 3.0, cy - 5.0, cx - 3.0, cy + 5.0, 2.2, col);
    }
}

/// Crisp vector microphone icon for Call Pill & Call Flyout.
pub fn draw_mic_icon(surface: &LayeredSurface, cx: f32, cy: f32, muted: bool) {
    let col = if muted {
        (0.96, 0.40, 0.40, 0.95)
    } else {
        (0.94, 0.97, 1.0, 0.95)
    };
    surface.fill_rounded(RectF::new(cx - 2.6, cy - 6.0, 5.2, 8.0), 2.6, col);
    surface.draw_line(cx, cy + 2.5, cx, cy + 6.0, 1.5, col);
    surface.draw_line(cx - 3.2, cy + 6.0, cx + 3.2, cy + 6.0, 1.5, col);
    if muted {
        surface.draw_line(cx - 5.5, cy - 5.5, cx + 5.5, cy + 5.5, 1.6, col);
    }
}
