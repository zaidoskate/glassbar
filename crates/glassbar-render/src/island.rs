use crate::d2d::{D2DContext, RenderSurface, TextAlign};
use glassbar_core::layout::{IslandControlsLayout, RectF};
use glassbar_core::model::{IslandMode, MediaState, SystemStatus};

#[allow(clippy::too_many_arguments)]
pub fn render_island(
    ctx: &D2DContext,
    surface: &RenderSurface,
    width: f32,
    height: f32,
    mode: &IslandMode,
    media: &MediaState,
    status: &SystemStatus,
    accent: (f32, f32, f32),
) -> bool {
    let (ar, ag, ab) = accent;
    surface.begin();
    surface.clear_transparent();

    let radius = (height * 0.48).min(24.0);
    let pill = RectF::new(0.0, 0.0, width, height);
    // Deep obsidian glass pill for Dynamic Island
    surface.fill_rounded(pill, radius, (0.04, 0.05, 0.07, 0.94));
    surface.stroke_rounded(
        RectF::new(0.5, 0.5, width - 1.0, height - 1.0),
        radius,
        1.0,
        (1.0, 1.0, 1.0, 0.16),
    );

    match mode {
        IslandMode::Idle => {
            // Compact pill: accent indicator dot + media title or subtle status
            let dot = RectF::new(14.0, (height - 8.0) * 0.5, 8.0, 8.0);
            let dot_col = if media.playing {
                (0.25, 0.90, 0.55, 1.0)
            } else {
                (ar, ag, ab, 0.85)
            };
            surface.fill_rounded(dot, 4.0, dot_col);

            let label = if media.active && !media.title.is_empty() {
                media.title.as_str()
            } else {
                "GlassBar"
            };
            surface.draw_text(
                label,
                &ctx.font_small,
                RectF::new(28.0, 0.0, (width - 42.0).max(20.0), height),
                (0.92, 0.95, 1.0, 0.90),
                TextAlign::Left,
            );
        }
        IslandMode::VolumeHud => {
            let vol_pct = (status.volume * 100.0).round() as u32;
            let label = if status.muted {
                "Muted".to_string()
            } else {
                format!("Volume  {vol_pct}%")
            };
            surface.draw_text(
                &label,
                &ctx.font_body,
                RectF::new(16.0, 6.0, width - 32.0, 20.0),
                (1.0, 1.0, 1.0, 0.95),
                TextAlign::Left,
            );
            let track = RectF::new(16.0, height - 16.0, width - 32.0, 6.0);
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
        }
        IslandMode::MediaExpanded => {
            // Left accent equalizer badge
            let badge = RectF::new(14.0, 14.0, 42.0, height - 28.0);
            surface.fill_rounded(badge, 10.0, (ar, ag, ab, 0.24));
            surface.draw_text(
                if media.playing { "♫" } else { "❚❚" },
                &ctx.font_title,
                badge,
                (ar, ag, ab, 1.0),
                TextAlign::Center,
            );

            let title = if media.title.is_empty() {
                "No Media Playing"
            } else {
                media.title.as_str()
            };
            let artist = if media.artist.is_empty() {
                "System Media"
            } else {
                media.artist.as_str()
            };
            surface.draw_text(
                title,
                &ctx.font_bold,
                RectF::new(66.0, 12.0, (width - 190.0).max(60.0), 22.0),
                (1.0, 1.0, 1.0, 0.98),
                TextAlign::Left,
            );
            surface.draw_text(
                artist,
                &ctx.font_small,
                RectF::new(66.0, 34.0, (width - 190.0).max(60.0), 18.0),
                (0.76, 0.82, 0.90, 0.82),
                TextAlign::Left,
            );

            let ctrls = IslandControlsLayout::compute(width, height);
            for (r, sym) in [
                (ctrls.prev, "◄◄"),
                (ctrls.play_pause, if media.playing { "❚❚" } else { "▶" }),
                (ctrls.next, "►►"),
            ] {
                surface.fill_rounded(r, 8.0, (1.0, 1.0, 1.0, 0.12));
                surface.draw_text(
                    sym,
                    &ctx.font_small,
                    r,
                    (1.0, 1.0, 1.0, 0.95),
                    TextAlign::Center,
                );
            }
        }
        IslandMode::Notification { title, body } => {
            surface.fill_rounded(
                RectF::new(12.0, 14.0, 4.0, height - 28.0),
                2.0,
                (ar, ag, ab, 1.0),
            );
            surface.draw_text(
                title,
                &ctx.font_bold,
                RectF::new(26.0, 10.0, width - 40.0, 22.0),
                (1.0, 1.0, 1.0, 0.98),
                TextAlign::Left,
            );
            surface.draw_text(
                body,
                &ctx.font_small,
                RectF::new(26.0, 32.0, width - 40.0, 20.0),
                (0.80, 0.85, 0.92, 0.88),
                TextAlign::Left,
            );
        }
    }

    surface.end()
}
