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
    CallPill,
    WeatherItem,
    WifiItem,
    VolumeItem,
    CalendarClockItem,
}

#[derive(Debug, Clone)]
pub struct BarIconSlot {
    pub rect: RectF,
    pub hit: BarHit,
    pub exe_path: String,
    pub hwnd: Option<isize>,
    pub monogram: String,
    pub is_active: bool,
    pub is_minimized: bool,
    pub download_progress: Option<f32>,
}

/// Multi-pill floating taskbar layout:
/// - Center pill: Start icon + Pinned/Open App icons (icon-only, with download rings)
/// - Conditional Call pill: green dot pill shown ONLY when a call is ongoing
/// - Right Info pill: Weather (icon + deg) · Wi-Fi · Volume · Calendar ("Thu 14") · Clock
#[derive(Debug, Clone)]
pub struct BarLayout {
    pub width: f32,
    pub height: f32,
    pub apps_pill: RectF,
    pub start_rect: RectF,
    pub pinned_slots: Vec<BarIconSlot>,
    pub window_slots: Vec<BarIconSlot>,
    pub call_pill: Option<RectF>,
    pub info_pill: RectF,
    pub weather_rect: RectF,
    pub wifi_rect: RectF,
    pub volume_rect: RectF,
    pub clock_rect: RectF,
}

impl BarLayout {
    pub fn compute(
        width: f32,
        height: f32,
        pinned: &[PinnedAppConfig],
        windows: &[WindowItem],
        call_active: bool,
        has_weather: bool,
    ) -> Self {
        let pill_h = (height - 4.0).max(36.0);
        let pill_y = (height - pill_h) * 0.5;
        let inner_pad = 7.0_f32;
        let slot_size = (pill_h - 8.0).clamp(28.0, 38.0);
        let slot_y = pill_y + (pill_h - slot_size) * 0.5;
        let slot_gap = 5.0_f32;

        // 1. Right Info Pill: [Weather?] [WiFi] [Vol] [Thu 14 | 5:18 PM]
        let weather_w = if has_weather { 64.0 } else { 0.0 };
        let wifi_w = 30.0_f32;
        let vol_w = 30.0_f32;
        let clock_w = 126.0_f32;
        let info_w = inner_pad * 2.0 + weather_w + wifi_w + vol_w + clock_w + 10.0;
        let info_x = (width - info_w - 8.0).max(0.0);
        let info_pill = RectF::new(info_x, pill_y, info_w, pill_h);

        let mut ix = info_x + inner_pad;
        let weather_rect = RectF::new(ix, pill_y, weather_w, pill_h);
        ix += weather_w;
        let wifi_rect = RectF::new(ix, pill_y, wifi_w, pill_h);
        ix += wifi_w + 2.0;
        let volume_rect = RectF::new(ix, pill_y, vol_w, pill_h);
        ix += vol_w + 6.0;
        let clock_rect = RectF::new(ix, pill_y, clock_w, pill_h);

        // 2. Conditional Call Pill (just to the left of Info Pill when a call is ongoing)
        let call_pill = if call_active {
            let cw = 48.0_f32;
            Some(RectF::new(info_pill.x - cw - 10.0, pill_y, cw, pill_h))
        } else {
            None
        };

        // 3. Center Apps Pill (Start + Pinned icons + Running App icons)
        let divider_w = if !pinned.is_empty() && !windows.is_empty() {
            10.0
        } else {
            0.0
        };
        let total_slots = 1 + pinned.len() + windows.len();
        let max_apps_w = (info_pill.x - 90.0).max(160.0);
        let ideal_apps_w = inner_pad * 2.0
            + total_slots as f32 * slot_size
            + total_slots.saturating_sub(1) as f32 * slot_gap
            + divider_w;
        let apps_w = ideal_apps_w.min(max_apps_w);
        let apps_x = ((width - apps_w) * 0.5).clamp(8.0, (info_pill.x - apps_w - 12.0).max(8.0));
        let apps_pill = RectF::new(apps_x, pill_y, apps_w, pill_h);

        let mut ax = apps_x + inner_pad;
        let start_rect = RectF::new(ax, slot_y, slot_size, slot_size);
        ax += slot_size + slot_gap;

        let mut pinned_slots = Vec::with_capacity(pinned.len());
        for (idx, p) in pinned.iter().enumerate() {
            if ax + slot_size > apps_pill.right() - inner_pad {
                break;
            }
            pinned_slots.push(BarIconSlot {
                rect: RectF::new(ax, slot_y, slot_size, slot_size),
                hit: BarHit::PinnedApp(idx),
                exe_path: p.command.clone(),
                hwnd: None,
                monogram: p.label.chars().take(2).collect::<String>().to_uppercase(),
                is_active: false,
                is_minimized: false,
                download_progress: None,
            });
            ax += slot_size + slot_gap;
        }

        if divider_w > 0.0 {
            ax += divider_w;
        }

        let mut window_slots = Vec::with_capacity(windows.len());
        for win in windows {
            if ax + slot_size > apps_pill.right() - inner_pad {
                break;
            }
            window_slots.push(BarIconSlot {
                rect: RectF::new(ax, slot_y, slot_size, slot_size),
                hit: BarHit::WindowItem(win.hwnd),
                exe_path: win.exe_path.clone(),
                hwnd: Some(win.hwnd),
                monogram: win.monogram(),
                is_active: win.is_active,
                is_minimized: win.is_minimized,
                download_progress: win.download_progress,
            });
            ax += slot_size + slot_gap;
        }

        Self {
            width,
            height,
            apps_pill,
            start_rect,
            pinned_slots,
            window_slots,
            call_pill,
            info_pill,
            weather_rect,
            wifi_rect,
            volume_rect,
            clock_rect,
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<BarHit> {
        if let Some(cp) = self.call_pill {
            if cp.contains(x, y) {
                return Some(BarHit::CallPill);
            }
        }
        if self.weather_rect.w > 0.0 && self.weather_rect.contains(x, y) {
            return Some(BarHit::WeatherItem);
        }
        if self.wifi_rect.contains(x, y) {
            return Some(BarHit::WifiItem);
        }
        if self.volume_rect.contains(x, y) {
            return Some(BarHit::VolumeItem);
        }
        if self.clock_rect.contains(x, y) {
            return Some(BarHit::CalendarClockItem);
        }
        if self.start_rect.contains(x, y) {
            return Some(BarHit::StartButton);
        }
        for p in &self.pinned_slots {
            if p.rect.contains(x, y) {
                return Some(p.hit.clone());
            }
        }
        for w in &self.window_slots {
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
    VolumeSlider(u8),
    TimerToggle,
    Body,
}

#[derive(Debug, Clone, Copy)]
pub struct IslandControlsLayout {
    pub prev: RectF,
    pub play_pause: RectF,
    pub next: RectF,
    pub volume_slider: RectF,
    pub timer_btn: RectF,
}

impl IslandControlsLayout {
    pub fn compute(width: f32, height: f32) -> Self {
        let btn = 30.0_f32;
        let gap = 7.0_f32;
        let y_top = 14.0_f32;
        let total = btn * 3.0 + gap * 2.0;
        let x0 = width - total - 16.0;
        let slider_y = height - 26.0;
        Self {
            prev: RectF::new(x0, y_top, btn, btn),
            play_pause: RectF::new(x0 + btn + gap, y_top, btn, btn),
            next: RectF::new(x0 + (btn + gap) * 2.0, y_top, btn, btn),
            volume_slider: RectF::new(18.0, slider_y, (width - 102.0).max(80.0), 16.0),
            timer_btn: RectF::new(width - 74.0, slider_y - 3.0, 58.0, 22.0),
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> IslandHit {
        if self.prev.contains(x, y) {
            IslandHit::PrevTrack
        } else if self.play_pause.contains(x, y) {
            IslandHit::PlayPause
        } else if self.next.contains(x, y) {
            IslandHit::NextTrack
        } else if self.timer_btn.contains(x, y) {
            IslandHit::TimerToggle
        } else if self.volume_slider.contains(x, y) {
            let ratio = ((x - self.volume_slider.x) / self.volume_slider.w).clamp(0.0, 1.0);
            IslandHit::VolumeSlider((ratio * 100.0).round() as u8)
        } else {
            IslandHit::Body
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_pill_bar_layout_hit_tests() {
        let pinned = vec![PinnedAppConfig {
            label: "Files".into(),
            command: "explorer.exe".into(),
            args: String::new(),
        }];
        let wins = vec![WindowItem {
            hwnd: 42,
            title: "Code".into(),
            process_name: "Code.exe".into(),
            exe_path: r"C:\Code.exe".into(),
            is_active: true,
            is_minimized: false,
            download_progress: Some(0.45),
        }];
        let layout = BarLayout::compute(1920.0, 50.0, &pinned, &wins, true, true);
        assert!(layout.call_pill.is_some());
        let cp = layout.call_pill.unwrap();
        assert_eq!(
            layout.hit_test(cp.x + 10.0, cp.y + 10.0),
            Some(BarHit::CallPill)
        );
        assert_eq!(
            layout.hit_test(layout.start_rect.x + 10.0, layout.start_rect.y + 10.0),
            Some(BarHit::StartButton)
        );
        assert_eq!(
            layout.hit_test(
                layout.window_slots[0].rect.x + 10.0,
                layout.window_slots[0].rect.y + 10.0
            ),
            Some(BarHit::WindowItem(42))
        );
        assert_eq!(
            layout.hit_test(layout.clock_rect.x + 10.0, layout.clock_rect.y + 10.0),
            Some(BarHit::CalendarClockItem)
        );
    }
}
