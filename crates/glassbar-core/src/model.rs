#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowItem {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
    pub is_active: bool,
    pub is_minimized: bool,
}

impl WindowItem {
    /// Short display label for the taskbar pill.
    pub fn short_label(&self) -> String {
        let raw = if !self.process_name.is_empty() {
            self.process_name
                .trim_end_matches(".exe")
                .trim_end_matches(".EXE")
        } else {
            self.title.as_str()
        };
        let mut chars = raw.chars();
        match chars.next() {
            None => "App".to_string(),
            Some(first) => {
                let mut out = first.to_uppercase().to_string();
                out.extend(chars.take(11));
                out
            }
        }
    }

    /// 1-2 character monogram for compact icon badges.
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

    pub fn format_short_date(&self) -> String {
        let m = match self.month {
            1 => "Jan",
            2 => "Feb",
            3 => "Mar",
            4 => "Apr",
            5 => "May",
            6 => "Jun",
            7 => "Jul",
            8 => "Aug",
            9 => "Sep",
            10 => "Oct",
            11 => "Nov",
            12 => "Dec",
            _ => "???",
        };
        format!("{m} {:02}", self.day)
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
            format!("{:.0}°F", f)
        } else {
            format!("{:.0}°C", self.temp_c)
        }
    }

    pub fn condition_label(&self) -> &'static str {
        match self.weather_code {
            0 => {
                if self.is_day {
                    "Clear"
                } else {
                    "Clear Night"
                }
            }
            1..=3 => "Partly Cloudy",
            45 | 48 => "Foggy",
            51..=57 => "Drizzle",
            61..=67 => "Rain",
            71..=77 => "Snow",
            80..=82 => "Showers",
            85 | 86 => "Snow Showers",
            95..=99 => "Thunderstorm",
            _ => "Cloudy",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum IslandMode {
    #[default]
    Idle,
    VolumeHud,
    MediaExpanded,
    Notification {
        title: String,
        body: String,
    },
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
    // Sakamoto's algorithm: 0 = Sunday .. 6 = Saturday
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
        // Jan 1, 2026 is Thursday (4), 31 days
        assert_eq!(month_calendar_meta(2026, 1), (4, 31));
        // Feb 2024 is leap year (29 days), Feb 1 2024 is Thursday (4)
        assert_eq!(month_calendar_meta(2024, 2), (4, 29));
        // Feb 2026 is non-leap year (28 days)
        assert_eq!(month_calendar_meta(2026, 2).1, 28);
    }

    #[test]
    fn time_formatting() {
        let dt = LocalDateTime {
            hour: 0,
            minute: 5,
            second: 9,
            ..Default::default()
        };
        assert_eq!(dt.format_time(false, false), "12:05 AM");
        assert_eq!(dt.format_time(true, true), "00:05:09");
    }
}
