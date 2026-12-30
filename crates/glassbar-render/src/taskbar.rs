use crate::d2d::{D2DContext, RenderSurface, TextAlign};
use glassbar_core::config::AppConfig;
use glassbar_core::layout::{BarHit, BarLayout, RectF};
use glassbar_core::model::SystemStatus;

pub fn render_taskbar(
    ctx: &D2DContext,
    surface: &RenderSurface,
    layout: &BarLayout,
    status: &SystemStatus,
    cfg: &AppConfig,
    hovered: &Option<BarHit>,
) -> bool {
    let (ar, ag, ab) = cfg.accent_rgb();
    let alpha = (cfg.bar.glass_alpha as f32 / 255.0).clamp(0.35, 0.96);

    surface.begin();
    surface.clear_transparent();

    // Main floating glass bar background
    let bar_rect = RectF::new(0.0, 0.0, layout.width, layout.height);
    surface.draw_glass_card(bar_rect, cfg.bar.corner_radius, alpha);

    // Start button (4-pane geometric logo)
    let start_hovered = matches!(hovered, Some(BarHit::StartButton));
    let start_bg = if start_hovered {
        (ar, ag, ab, 0.28)
    } else {
        (1.0, 1.0, 1.0, 0.08)
    };
    surface.fill_rounded(layout.start_rect, 9.0, start_bg);
    draw_start_glyph(surface, layout.start_rect, (ar, ag, ab, 0.95));

    // Pinned app pills
    for item in &layout.pinned_rects {
        let is_hov = hovered.as_ref() == Some(&item.hit);
        let bg = if is_hov {
            (1.0, 1.0, 1.0, 0.16)
        } else {
            (1.0, 1.0, 1.0, 0.06)
        };
        surface.fill_rounded(item.rect, 9.0, bg);
        surface.draw_text(
            &item.label,
            &ctx.font_body,
            item.rect,
            (0.92, 0.95, 1.0, 0.92),
            TextAlign::Center,
        );
    }

    // Running window pills
    for item in &layout.window_rects {
        let is_hov = hovered.as_ref() == Some(&item.hit);
        let bg = if item.is_active {
            (ar, ag, ab, 0.22)
        } else if is_hov {
            (1.0, 1.0, 1.0, 0.14)
        } else if item.is_minimized {
            (1.0, 1.0, 1.0, 0.03)
        } else {
            (1.0, 1.0, 1.0, 0.07)
        };
        surface.fill_rounded(item.rect, 9.0, bg);

        // Compact monogram badge on the left if pill is wide enough
        if item.rect.w >= 72.0 {
            let badge = RectF::new(
                item.rect.x + 6.0,
                item.rect.y + 5.0,
                22.0,
                item.rect.h - 10.0,
            );
            surface.fill_rounded(
                badge,
                6.0,
                (ar, ag, ab, if item.is_active { 0.45 } else { 0.20 }),
            );
            surface.draw_text(
                &item.monogram,
                &ctx.font_small,
                badge,
                (1.0, 1.0, 1.0, 0.95),
                TextAlign::Center,
            );
            let label_rect = RectF::new(
                badge.right() + 6.0,
                item.rect.y,
                (item.rect.w - 38.0).max(10.0),
                item.rect.h,
            );
            surface.draw_text(
                &item.label,
                &ctx.font_body,
                label_rect,
                (0.95, 0.97, 1.0, if item.is_minimized { 0.55 } else { 0.95 }),
                TextAlign::Left,
            );
        } else {
            surface.draw_text(
                &item.monogram,
                &ctx.font_body,
                item.rect,
                (0.95, 0.97, 1.0, if item.is_minimized { 0.55 } else { 0.95 }),
                TextAlign::Center,
            );
        }

        // Active / running bottom indicator bar
        let ind_w = if item.is_active { 18.0 } else { 6.0 };
        let ind_rect = RectF::new(
            item.rect.x + (item.rect.w - ind_w) * 0.5,
            item.rect.bottom() - 3.5,
            ind_w,
            2.5,
        );
        let ind_col = if item.is_active {
            (ar, ag, ab, 1.0)
        } else {
            (1.0, 1.0, 1.0, 0.45)
        };
        surface.fill_rounded(ind_rect, 1.5, ind_col);
    }

    // Status pill (Volume, Network, Battery)
    let status_hov = matches!(hovered, Some(BarHit::StatusPill));
    surface.fill_rounded(
        layout.status_rect,
        9.0,
        if status_hov {
            (1.0, 1.0, 1.0, 0.15)
        } else {
            (1.0, 1.0, 1.0, 0.06)
        },
    );
    let vol_text = if status.muted {
        "MUTE".to_string()
    } else {
        format!("VOL {:02}%", (status.volume * 100.0).round() as u32)
    };
    let net_text = if status.online { "NET" } else { "OFF" };
    let status_str = if status.battery.present {
        let chg = if status.battery.charging { "+" } else { "" };
        format!(
            "{vol_text} · {net_text} · {}{}%",
            chg, status.battery.percent
        )
    } else {
        format!("{vol_text} · {net_text}")
    };
    surface.draw_text(
        &status_str,
        &ctx.font_small,
        layout.status_rect,
        (0.92, 0.95, 1.0, 0.90),
        TextAlign::Center,
    );

    // Clock & Date pill
    let clock_hov = matches!(hovered, Some(BarHit::ClockPill));
    surface.fill_rounded(
        layout.clock_rect,
        9.0,
        if clock_hov {
            (1.0, 1.0, 1.0, 0.16)
        } else {
            (1.0, 1.0, 1.0, 0.06)
        },
    );
    let time_str = status
        .now
        .format_time(cfg.bar.use_24h_clock, cfg.bar.show_seconds);
    let date_str = status.now.format_short_date();
    let top_half = RectF::new(
        layout.clock_rect.x,
        layout.clock_rect.y + 1.0,
        layout.clock_rect.w,
        layout.clock_rect.h * 0.54,
    );
    let bot_half = RectF::new(
        layout.clock_rect.x,
        layout.clock_rect.y + layout.clock_rect.h * 0.50,
        layout.clock_rect.w,
        layout.clock_rect.h * 0.46,
    );
    surface.draw_text(
        &time_str,
        &ctx.font_bold,
        top_half,
        (1.0, 1.0, 1.0, 0.98),
        TextAlign::Center,
    );
    surface.draw_text(
        &date_str,
        &ctx.font_small,
        bot_half,
        (0.76, 0.82, 0.90, 0.82),
        TextAlign::Center,
    );

    surface.end()
}

fn draw_start_glyph(surface: &RenderSurface, r: RectF, color: (f32, f32, f32, f32)) {
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    let s = 5.5;
    let g = 1.5;
    surface.fill_rounded(RectF::new(cx - s - g, cy - s - g, s, s), 1.5, color);
    surface.fill_rounded(RectF::new(cx + g, cy - s - g, s, s), 1.5, color);
    surface.fill_rounded(RectF::new(cx - s - g, cy + g, s, s), 1.5, color);
    surface.fill_rounded(RectF::new(cx + g, cy + g, s, s), 1.5, color);
}
