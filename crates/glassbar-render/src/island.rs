use crate::d2d::{D2DContext, LayeredSurface, TextAlign};
use crate::vector_icons::{
    draw_media_next, draw_media_play_pause, draw_media_prev, draw_volume_icon,
};
use glassbar_core::layout::{IslandControlsLayout, RectF};
use glassbar_core::model::{
    CallState, IslandMode, IslandNotification, MediaState, SystemStatus, TimerState,
};
use std::time::Instant;

#[allow(clippy::too_many_arguments)]
pub fn render_island(
    ctx: &D2DContext,
    surface: &LayeredSurface,
    width: f32,
    height: f32,
    pos: (i32, i32),
    mode: &IslandMode,
    media: &MediaState,
    status: &SystemStatus,
    call: &CallState,
    timer: Option<&TimerState>,
    notification: Option<&IslandNotification>,
    accent: (f32, f32, f32),
) {
    let (ar, ag, ab) = accent;
    surface.begin();

    // True capsule radius — zero DWM borders, zero corners peeking out!
    let radius = (height * 0.5).min(26.0);
    let pill = RectF::new(0.0, 0.0, width, height);
    surface.fill_rounded(pill, radius, (0.045, 0.050, 0.068, 0.96));
    surface.stroke_rounded(
        RectF::new(0.5, 0.5, width - 1.0, height - 1.0),
        radius,
        0.75,
        (1.0, 1.0, 1.0, 0.09),
    );

    let now = Instant::now();

    match mode {
        IslandMode::Compact => {
            if call.active {
                // Pulsing green call dot + app name
                surface.fill_circle(16.0, height * 0.5, 4.2, (0.22, 0.94, 0.50, 1.0));
                surface.draw_text(
                    &call.app_name,
                    &ctx.font_small,
                    RectF::new(28.0, 0.0, (width - 40.0).max(20.0), height),
                    (0.95, 0.98, 1.0, 0.94),
                    TextAlign::Left,
                );
            } else if let Some(t) = timer {
                // Active timer ring + live countdown
                surface.stroke_circle(16.0, height * 0.5, 5.5, 1.5, (1.0, 1.0, 1.0, 0.18));
                surface.stroke_arc(
                    16.0,
                    height * 0.5,
                    5.5,
                    t.progress(now),
                    1.8,
                    (1.0, 0.68, 0.22, 1.0),
                );
                surface.draw_text(
                    &t.format_remaining(now),
                    &ctx.font_body,
                    RectF::new(28.0, 0.0, (width - 40.0).max(20.0), height),
                    (1.0, 0.80, 0.38, 0.98),
                    TextAlign::Left,
                );
            } else if media.active && !media.title.is_empty() {
                let dot_col = if media.playing {
                    (0.26, 0.92, 0.56, 1.0)
                } else {
                    (ar, ag, ab, 0.90)
                };
                surface.fill_circle(16.0, height * 0.5, 3.8, dot_col);
                surface.draw_text(
                    &media.title,
                    &ctx.font_small,
                    RectF::new(28.0, 0.0, (width - 40.0).max(20.0), height),
                    (0.94, 0.96, 1.0, 0.92),
                    TextAlign::Left,
                );
            } else {
                // Minimal calm dot when idle
                surface.fill_circle(width * 0.5, height * 0.5, 3.0, (ar, ag, ab, 0.55));
            }
        }
        IslandMode::VolumeHud => {
            let vol_pct = (status.volume * 100.0).round() as u32;
            draw_volume_icon(surface, 22.0, height * 0.5, status.volume, status.muted);
            let track = RectF::new(40.0, (height - 6.0) * 0.5, (width - 92.0).max(40.0), 6.0);
            surface.fill_rounded(track, 3.0, (1.0, 1.0, 1.0, 0.16));
            let fill_w = if status.muted {
                0.0
            } else {
                track.w * status.volume.clamp(0.0, 1.0)
            };
            if fill_w > 1.0 {
                surface.fill_rounded(
                    RectF::new(track.x, track.y, fill_w, track.h),
                    3.0,
                    (ar, ag, ab, 0.98),
                );
            }
            let pct_lbl = if status.muted {
                "Mute".to_string()
            } else {
                format!("{vol_pct}%")
            };
            surface.draw_text(
                &pct_lbl,
                &ctx.font_small,
                RectF::new(width - 48.0, 0.0, 38.0, height),
                (0.94, 0.97, 1.0, 0.92),
                TextAlign::Right,
            );
        }
        IslandMode::HoveredControls => {
            // Top row: Media art badge + Track Title & Artist (with smooth ellipsis) + Prev/Play/Next
            let badge = RectF::new(14.0, 12.0, 36.0, 36.0);
            surface.fill_rounded(badge, 10.0, (ar, ag, ab, 0.22));
            draw_media_play_pause(surface, badge, media.playing, (ar, ag, ab, 1.0));

            let ctrls = IslandControlsLayout::compute(width, height);
            let text_w = (ctrls.prev.x - 66.0).max(60.0);

            let title = if media.title.is_empty() {
                if call.active {
                    call.app_name.as_str()
                } else {
                    "Nothing Playing"
                }
            } else {
                media.title.as_str()
            };
            let subtitle = if !media.artist.is_empty() {
                media.artist.as_str()
            } else if call.active {
                "Ongoing Call"
            } else {
                "Hover controls · Volume & Timer"
            };

            surface.draw_text(
                title,
                &ctx.font_bold,
                RectF::new(60.0, 10.0, text_w, 20.0),
                (1.0, 1.0, 1.0, 0.98),
                TextAlign::Left,
            );
            surface.draw_text(
                subtitle,
                &ctx.font_small,
                RectF::new(60.0, 30.0, text_w, 18.0),
                (0.74, 0.80, 0.90, 0.84),
                TextAlign::Left,
            );

            // Media buttons
            for r in [ctrls.prev, ctrls.play_pause, ctrls.next] {
                surface.fill_rounded(r, 9.0, (1.0, 1.0, 1.0, 0.10));
            }
            let btn_col = (0.96, 0.98, 1.0, 0.96);
            draw_media_prev(surface, ctrls.prev, btn_col);
            draw_media_play_pause(surface, ctrls.play_pause, media.playing, btn_col);
            draw_media_next(surface, ctrls.next, btn_col);

            // Bottom row: Interactive Volume slider + Quick Timer button
            draw_volume_icon(
                surface,
                ctrls.volume_slider.x + 6.0,
                ctrls.volume_slider.y + ctrls.volume_slider.h * 0.5,
                status.volume,
                status.muted,
            );
            let track = RectF::new(
                ctrls.volume_slider.x + 22.0,
                ctrls.volume_slider.y + 5.0,
                (ctrls.volume_slider.w - 26.0).max(40.0),
                6.0,
            );
            surface.fill_rounded(track, 3.0, (1.0, 1.0, 1.0, 0.15));
            let fill_w = if status.muted {
                0.0
            } else {
                track.w * status.volume.clamp(0.0, 1.0)
            };
            if fill_w > 1.0 {
                surface.fill_rounded(
                    RectF::new(track.x, track.y, fill_w, track.h),
                    3.0,
                    (ar, ag, ab, 0.96),
                );
            }

            // Timer button ("+5m" or active countdown)
            let timer_active = timer.is_some();
            surface.fill_rounded(
                ctrls.timer_btn,
                11.0,
                if timer_active {
                    (1.0, 0.68, 0.22, 0.24)
                } else {
                    (1.0, 1.0, 1.0, 0.10)
                },
            );
            let timer_lbl = match timer {
                Some(t) => t.format_remaining(now),
                None => "+5m".to_string(),
            };
            surface.draw_text(
                &timer_lbl,
                &ctx.font_xs,
                ctrls.timer_btn,
                if timer_active {
                    (1.0, 0.82, 0.38, 1.0)
                } else {
                    (0.92, 0.95, 1.0, 0.90)
                },
                TextAlign::Center,
            );
        }
        IslandMode::Notification => {
            if let Some(n) = notification {
                surface.fill_rounded(
                    RectF::new(14.0, 16.0, 4.0, height - 32.0),
                    2.0,
                    (ar, ag, ab, 1.0),
                );
                let hdr = if n.app.is_empty() {
                    n.title.clone()
                } else {
                    format!("{} · {}", n.app, n.title)
                };
                surface.draw_text(
                    &hdr,
                    &ctx.font_bold,
                    RectF::new(28.0, 12.0, width - 44.0, 22.0),
                    (1.0, 1.0, 1.0, 0.98),
                    TextAlign::Left,
                );
                surface.draw_text(
                    &n.body,
                    &ctx.font_small,
                    RectF::new(28.0, 34.0, width - 44.0, 20.0),
                    (0.78, 0.84, 0.92, 0.88),
                    TextAlign::Left,
                );
            }
        }
    }

    surface.present(Some(pos));
}
