use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub struct WindowItem {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
    pub exe_path: String,
    pub is_active: bool,
    pub is_minimized: bool,
    /// Optional download progress in `0.0..=1.0` (renders a radial ring around the icon).
    pub download_progress: Option<f32>,
}

impl WindowItem {
    /// 1-2 character fallback monogram when an app icon cannot be extracted.
    pub fn monogram(&self) -> String {
        let src = if !self.process_name.is_empty() {
            self.process_name.as_str()
        } else {
            self.title.as_str()
        };
        let mut chars = src.chars().filter(|c| c.is_alphanumeric());
        let first = chars.next().unwrap_or('A').to_ascii_uppercase();
        let second = chars.next().map(|c| c.to_ascii_lowercase());
        match second {
            Some(s) => format!("{first}{s}"),
            None => first.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CallState {
    pub active: bool,
    pub app_name: String,
    pub hwnd: Option<isize>,
    pub mic_muted: bool,
    pub call_volume: f32, // 0.0..=1.0
}

impl Default for CallState {
    fn default() -> Self {
        Self {
            active: false,
            app_name: String::new(),
            hwnd: None,
            mic_muted: false,
            call_volume: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatteryStatus {
    pub present: bool,
    pub percent: u8,
    pub charging: bool,
}

impl Default for BatteryStatus {
    fn default() -> Self {
        Self {
            present: false,
            percent: 100,
            charging: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalDateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub weekday: u32, // 0 = Sunday .. 6 = Saturday
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Default for LocalDateTime {
    fn default() -> Self {
        Self {
            year: 2026,
            month: 1,
            day: 1,
            weekday: 4,
            hour: 12,
            minute: 0,
            second: 0,
        }
    }
}

impl LocalDateTime {
    pub fn format_time(&self, use_24h: bool, show_seconds: bool) -> String {
        if use_24h {
            if show_seconds {
                format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
            } else {
                format!("{:02}:{:02}", self.hour, self.minute)
            }
        } else {
            let suffix = if self.hour >= 12 { "PM" } else { "AM" };
            let h12 = match self.hour % 12 {
                0 => 12,
                h => h,
            };
            if show_seconds {
                format!("{h12}:{:02}:{:02} {suffix}", self.minute, self.second)
            } else {
                format!("{h12}:{:02} {suffix}", self.minute)
            }
        }
    }

    /// Formats date as "Thu 14" per taskbar info pill design.
    pub fn format_weekday_day(&self) -> String {
        let wd = match self.weekday {
            0 => "Sun",
            1 => "Mon",
            2 => "Tue",
            3 => "Wed",
            4 => "Thu",
            5 => "Fri",
            6 => "Sat",
            _ => "Day",
        };
        format!("{wd} {}", self.day)
    }

    pub fn weekday_name(&self) -> &'static str {
        match self.weekday {
            0 => "Sunday",
            1 => "Monday",
            2 => "Tuesday",
            3 => "Wednesday",
            4 => "Thursday",
            5 => "Friday",
            6 => "Saturday",
            _ => "",
        }
    }

    pub fn month_name(&self) -> &'static str {
        match self.month {
            1 => "January",
            2 => "February",
            3 => "March",
            4 => "April",
            5 => "May",
            6 => "June",
            7 => "July",
            8 => "August",
            9 => "September",
            10 => "October",
            11 => "November",
            12 => "December",
            _ => "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemStatus {
    pub volume: f32, // 0.0..=1.0
    pub muted: bool,
    pub online: bool,
    pub battery: BatteryStatus,
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub now: LocalDateTime,
}

impl Default for SystemStatus {
    fn default() -> Self {
        Self {
            volume: 0.5,
            muted: false,
            online: true,
            battery: BatteryStatus::default(),
            cpu_percent: 0.0,
            ram_percent: 0.0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            now: LocalDateTime::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaState {
    pub active: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherKind {
    ClearDay,
    ClearNight,
    PartlyCloudy,
    Cloudy,
    Rain,
    Snow,
    Storm,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeatherData {
    pub city: String,
    pub temp_c: f32,
    pub weather_code: i32,
    pub is_day: bool,
    pub fahrenheit: bool,
}

impl WeatherData {
    pub fn display_temp(&self) -> String {
        if self.fahrenheit {
            let f = self.temp_c * 9.0 / 5.0 + 32.0;
            format!("{:.0}°", f)
        } else {
            format!("{:.0}°", self.temp_c)
        }
    }

    pub fn display_temp_unit(&self) -> String {
        if self.fahrenheit {
            let f = self.temp_c * 9.0 / 5.0 + 32.0;
            format!("{:.0}°F", f)
        } else {
            format!("{:.0}°C", self.temp_c)
        }
    }

    pub fn kind(&self) -> WeatherKind {
        match self.weather_code {
            0 => {
                if self.is_day {
                    WeatherKind::ClearDay
                } else {
                    WeatherKind::ClearNight
                }
            }
            1..=2 => WeatherKind::PartlyCloudy,
            3 | 45 | 48 => WeatherKind::Cloudy,
            51..=67 | 80..=82 => WeatherKind::Rain,
            71..=77 | 85 | 86 => WeatherKind::Snow,
            95..=99 => WeatherKind::Storm,
            _ => WeatherKind::Cloudy,
        }
    }

    pub fn condition_label(&self) -> &'static str {
        match self.kind() {
            WeatherKind::ClearDay => "Clear",
            WeatherKind::ClearNight => "Clear Night",
            WeatherKind::PartlyCloudy => "Partly Cloudy",
            WeatherKind::Cloudy => "Cloudy",
            WeatherKind::Rain => "Rain",
            WeatherKind::Snow => "Snow",
            WeatherKind::Storm => "Storm",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IslandNotification {
    pub app: String,
    pub title: String,
    pub body: String,
    pub duration_ms: u64,
}

/// FIFO queue so Dynamic Island notifications take turns one after another.
#[derive(Debug, Default)]
pub struct NotificationQueue {
    queue: VecDeque<IslandNotification>,
    current: Option<(IslandNotification, Instant)>,
}

impl NotificationQueue {
    pub fn push(&mut self, notif: IslandNotification) {
        self.queue.push_back(notif);
    }

    /// Advances the queue; returns the currently active notification if any.
    pub fn tick(&mut self, now: Instant) -> Option<&IslandNotification> {
        if let Some((ref cur, started)) = self.current {
            if now.duration_since(started) >= Duration::from_millis(cur.duration_ms.max(1200)) {
                self.current = None;
            }
        }
        if self.current.is_none() {
            if let Some(next) = self.queue.pop_front() {
                self.current = Some((next, now));
            }
        }
        self.current.as_ref().map(|(n, _)| n)
    }

    pub fn current(&self) -> Option<&IslandNotification> {
        self.current.as_ref().map(|(n, _)| n)
    }

    pub fn is_empty(&self) -> bool {
        self.current.is_none() && self.queue.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct TimerState {
    pub label: String,
    pub ends_at: Instant,
    pub total: Duration,
}

impl TimerState {
    pub fn start(label: impl Into<String>, secs: u64) -> Self {
        let total = Duration::from_secs(secs);
        Self {
            label: label.into(),
            ends_at: Instant::now() + total,
            total,
        }
    }

    pub fn remaining(&self, now: Instant) -> Duration {
        self.ends_at.saturating_duration_since(now)
    }

    pub fn progress(&self, now: Instant) -> f32 {
        if self.total.as_secs_f32() <= 0.0 {
            return 1.0;
        }
        let rem = self.remaining(now).as_secs_f32();
        (1.0 - rem / self.total.as_secs_f32()).clamp(0.0, 1.0)
    }

    pub fn format_remaining(&self, now: Instant) -> String {
        let secs = self.remaining(now).as_secs();
        let m = secs / 60;
        let s = secs % 60;
        format!("{m:02}:{s:02}")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum IslandMode {
    #[default]
    Compact,
    VolumeHud,
    HoveredControls,
    Notification,
}

/// Computes calendar cells for a given year/month: `(first_weekday_0_sun, days_in_month)`.
pub fn month_calendar_meta(year: i32, month: u32) -> (u32, u32) {
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    };
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let m_idx = (month.clamp(1, 12) - 1) as usize;
    let dow = ((y + y / 4 - y / 100 + y / 400 + t[m_idx] + 1).rem_euclid(7)) as u32;
    (dow, days)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_meta_known_dates() {
        assert_eq!(month_calendar_meta(2026, 1), (4, 31));
        assert_eq!(month_calendar_meta(2024, 2), (4, 29));
        assert_eq!(month_calendar_meta(2026, 2).1, 28);
    }

    #[test]
    fn time_and_weekday_formatting() {
        let dt = LocalDateTime {
            weekday: 4,
            day: 14,
            hour: 0,
            minute: 5,
            second: 9,
            ..Default::default()
        };
        assert_eq!(dt.format_time(false, false), "12:05 AM");
        assert_eq!(dt.format_time(true, true), "00:05:09");
        assert_eq!(dt.format_weekday_day(), "Thu 14");
    }

    #[test]
    fn notification_queue_takes_turns() {
        let mut q = NotificationQueue::default();
        let t0 = Instant::now();
        q.push(IslandNotification {
            app: "Mail".into(),
            title: "First".into(),
            body: "Hello".into(),
            duration_ms: 2000,
        });
        q.push(IslandNotification {
            app: "Chat".into(),
            title: "Second".into(),
            body: "World".into(),
            duration_ms: 2000,
        });
        assert_eq!(q.tick(t0).unwrap().title, "First");
        assert_eq!(
            q.tick(t0 + Duration::from_millis(2500)).unwrap().title,
            "Second"
        );
        assert!(q.tick(t0 + Duration::from_millis(5000)).is_none());
    }
}
