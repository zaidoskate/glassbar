use glassbar_core::model::{BatteryStatus, LocalDateTime, SystemStatus};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::NetworkManagement::IpHelper::GetBestInterface;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{
    GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::GetSystemTimes;

pub struct SystemMonitor {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    volume_endpoint: Option<IAudioEndpointVolume>,
}

impl SystemMonitor {
    pub fn new() -> Self {
        let mut mon = Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            volume_endpoint: init_volume_endpoint(),
        };
        let _ = mon.sample_cpu();
        mon
    }

    pub fn poll(&mut self) -> SystemStatus {
        let (volume, muted) = self.read_audio();
        let (ram_percent, ram_used_gb, ram_total_gb) = read_memory();
        SystemStatus {
            volume,
            muted,
            online: is_network_connected(),
            battery: read_battery(),
            cpu_percent: self.sample_cpu(),
            ram_percent,
            ram_used_gb,
            ram_total_gb,
            now: read_local_time(),
        }
    }

    pub fn set_volume(&mut self, level: f32) {
        let clamped = level.clamp(0.0, 1.0);
        if self.volume_endpoint.is_none() {
            self.volume_endpoint = init_volume_endpoint();
        }
        if let Some(ep) = &self.volume_endpoint {
            unsafe {
                let _ = ep.SetMasterVolumeLevelScalar(clamped, std::ptr::null());
            }
        }
    }

    pub fn adjust_volume(&mut self, delta: f32) -> f32 {
        let (cur, _) = self.read_audio();
        let next = (cur + delta).clamp(0.0, 1.0);
        self.set_volume(next);
        next
    }

    pub fn toggle_mute(&mut self) -> bool {
        if self.volume_endpoint.is_none() {
            self.volume_endpoint = init_volume_endpoint();
        }
        if let Some(ep) = &self.volume_endpoint {
            unsafe {
                let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                let _ = ep.SetMute(!muted, std::ptr::null());
                return !muted;
            }
        }
        false
    }

    fn read_audio(&mut self) -> (f32, bool) {
        if self.volume_endpoint.is_none() {
            self.volume_endpoint = init_volume_endpoint();
        }
        if let Some(ep) = &self.volume_endpoint {
            unsafe {
                let vol = ep.GetMasterVolumeLevelScalar().unwrap_or(0.5);
                let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                return (vol.clamp(0.0, 1.0), muted);
            }
        }
        (0.5, false)
    }

    fn sample_cpu(&mut self) -> f32 {
        unsafe {
            let mut idle = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return 0.0;
            }
            let i = filetime_u64(idle);
            let k = filetime_u64(kernel);
            let u = filetime_u64(user);

            let d_idle = i.saturating_sub(self.prev_idle);
            let d_kernel = k.saturating_sub(self.prev_kernel);
            let d_user = u.saturating_sub(self.prev_user);

            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;

            let total = d_kernel.saturating_add(d_user);
            if total == 0 {
                0.0
            } else {
                let busy = total.saturating_sub(d_idle);
                ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
            }
        }
    }
}

impl Default for SystemMonitor {
    fn default() -> Self {
        Self::new()
    }
}

fn filetime_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn init_volume_endpoint() -> Option<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        device
            .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
            .ok()
    }
}

fn read_battery() -> BatteryStatus {
    unsafe {
        let mut sps = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut sps).is_ok() {
            let no_battery = (sps.BatteryFlag & 128) != 0 || sps.BatteryLifePercent == 255;
            BatteryStatus {
                present: !no_battery,
                percent: sps.BatteryLifePercent.min(100),
                charging: sps.ACLineStatus == 1,
            }
        } else {
            BatteryStatus::default()
        }
    }
}

fn read_memory() -> (f32, f32, f32) {
    unsafe {
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut mem).is_ok() && mem.ullTotalPhys > 0 {
            let total_gb = mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let avail_gb = mem.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let used_gb = (total_gb - avail_gb).max(0.0);
            (mem.dwMemoryLoad as f32, used_gb as f32, total_gb as f32)
        } else {
            (0.0, 0.0, 0.0)
        }
    }
}

fn read_local_time() -> LocalDateTime {
    unsafe {
        let st = GetLocalTime();
        LocalDateTime {
            year: st.wYear as i32,
            month: st.wMonth as u32,
            day: st.wDay as u32,
            weekday: st.wDayOfWeek as u32,
            hour: st.wHour as u32,
            minute: st.wMinute as u32,
            second: st.wSecond as u32,
        }
    }
}

fn is_network_connected() -> bool {
    // Check if there is a valid route to a public IP (1.1.1.1) without sending any packet.
    unsafe {
        let mut idx = 0u32;
        GetBestInterface(0x01010101u32, &mut idx) == 0
    }
}
