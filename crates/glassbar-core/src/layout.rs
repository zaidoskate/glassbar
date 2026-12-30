use crate::config::PinnedAppConfig;
use crate::model::WindowItem;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BarHit {
    StartButton,
    PinnedApp(usize),
    WindowItem(isize),
    StatusPill,
    ClockPill,
}

#[derive(Debug, Clone)]
pub struct BarItemRect {
    pub rect: RectF,
    pub hit: BarHit,
    pub label: String,
    pub monogram: String,
    pub is_active: bool,
    pub is_minimized: bool,
}

#[derive(Debug, Clone)]
pub struct BarLayout {
    pub width: f32,
    pub height: f32,
    pub start_rect: RectF,
    pub pinned_rects: Vec<BarItemRect>,
    pub window_rects: Vec<BarItemRect>,
    pub status_rect: RectF,
    pub clock_rect: RectF,
}

impl BarLayout {
    pub fn compute(
        width: f32,
        height: f32,
        pinned: &[PinnedAppConfig],
        windows: &[WindowItem],
        has_battery: bool,
    ) -> Self {
        let pad_x = 10.0_f32;
        let pad_y = 6.0_f32;
        let item_h = (height - pad_y * 2.0).max(24.0);
        let gap = 6.0_f32;

        // Left: Start pill + pinned apps
        let start_w = 38.0_f32;
        let start_rect = RectF::new(pad_x, pad_y, start_w, item_h);

        let mut cursor_x = start_rect.right() + gap + 4.0;
        let mut pinned_rects = Vec::with_capacity(pinned.len());
        for (idx, app) in pinned.iter().enumerate() {
            let w = 62.0_f32;
            let rect = RectF::new(cursor_x, pad_y, w, item_h);
            let monogram = app.label.chars().take(2).collect::<String>().to_uppercase();
            pinned_rects.push(BarItemRect {
                rect,
                hit: BarHit::PinnedApp(idx),
                label: app.label.clone(),
                monogram,
                is_active: false,
                is_minimized: false,
            });
            cursor_x += w + gap;
        }

        // Right: Clock pill + Status pill (volume, network, optional battery)
        let clock_w = 108.0_f32;
        let clock_rect = RectF::new(width - pad_x - clock_w, pad_y, clock_w, item_h);

        let status_w = if has_battery { 126.0_f32 } else { 88.0_f32 };
        let status_rect = RectF::new(clock_rect.x - gap - status_w, pad_y, status_w, item_h);

        // Center: Running window pills, centered in remaining space
        let left_bound = cursor_x + 8.0;
        let right_bound = status_rect.x - 10.0;
        let avail_w = (right_bound - left_bound).max(0.0);

        let mut window_rects = Vec::new();
        if !windows.is_empty() && avail_w >= 48.0 {
            let max_item_w = 128.0_f32;
            let count = windows.len();
            let raw_w = (avail_w - gap * (count.saturating_sub(1) as f32)) / (count as f32);
            let item_w = raw_w.clamp(44.0, max_item_w);
            let max_visible = ((avail_w + gap) / (item_w + gap)).floor() as usize;
            let visible = count.min(max_visible.max(1));
            let total_w = visible as f32 * item_w + (visible.saturating_sub(1) as f32) * gap;
            let mut wx = left_bound + (avail_w - total_w) * 0.5;

            for win in windows.iter().take(visible) {
                window_rects.push(BarItemRect {
                    rect: RectF::new(wx, pad_y, item_w, item_h),
                    hit: BarHit::WindowItem(win.hwnd),
                    label: win.short_label(),
                    monogram: win.monogram(),
                    is_active: win.is_active,
                    is_minimized: win.is_minimized,
                });
                wx += item_w + gap;
            }
        }

        Self {
            width,
            height,
            start_rect,
            pinned_rects,
            window_rects,
            status_rect,
            clock_rect,
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<BarHit> {
        if self.start_rect.contains(x, y) {
            return Some(BarHit::StartButton);
        }
        if self.clock_rect.contains(x, y) {
            return Some(BarHit::ClockPill);
        }
        if self.status_rect.contains(x, y) {
            return Some(BarHit::StatusPill);
        }
        for p in &self.pinned_rects {
            if p.rect.contains(x, y) {
                return Some(p.hit.clone());
            }
        }
        for w in &self.window_rects {
            if w.rect.contains(x, y) {
                return Some(w.hit.clone());
            }
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandHit {
    PrevTrack,
    PlayPause,
    NextTrack,
    Body,
}

#[derive(Debug, Clone, Copy)]
pub struct IslandControlsLayout {
    pub prev: RectF,
    pub play_pause: RectF,
    pub next: RectF,
}

impl IslandControlsLayout {
    pub fn compute(width: f32, height: f32) -> Self {
        let btn = 28.0_f32;
        let gap = 8.0_f32;
        let y = height - btn - 10.0;
        let total = btn * 3.0 + gap * 2.0;
        let x0 = width - total - 14.0;
        Self {
            prev: RectF::new(x0, y, btn, btn),
            play_pause: RectF::new(x0 + btn + gap, y, btn, btn),
            next: RectF::new(x0 + (btn + gap) * 2.0, y, btn, btn),
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> IslandHit {
        if self.prev.contains(x, y) {
            IslandHit::PrevTrack
        } else if self.play_pause.contains(x, y) {
            IslandHit::PlayPause
        } else if self.next.contains(x, y) {
            IslandHit::NextTrack
        } else {
            IslandHit::Body
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_layout_hit_tests_correctly() {
        let pinned = vec![PinnedAppConfig {
            label: "Files".into(),
            command: "explorer.exe".into(),
            args: String::new(),
        }];
        let wins = vec![WindowItem {
            hwnd: 42,
            title: "Code".into(),
            process_name: "Code.exe".into(),
            is_active: true,
            is_minimized: false,
        }];
        let layout = BarLayout::compute(1920.0, 46.0, &pinned, &wins, true);
        assert_eq!(layout.hit_test(20.0, 20.0), Some(BarHit::StartButton));
        assert_eq!(layout.hit_test(1890.0, 20.0), Some(BarHit::ClockPill));
        assert_eq!(
            layout.hit_test(layout.window_rects[0].rect.x + 10.0, 20.0),
            Some(BarHit::WindowItem(42))
        );
    }
}
