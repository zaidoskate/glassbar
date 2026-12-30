use glassbar_core::model::{CallState, WindowItem};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, AudioSessionStateActive, IAudioSessionManager2, IMMDeviceEnumerator,
    MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

const CALL_PROCESS_NAMES: &[(&str, &str)] = &[
    ("discord.exe", "Discord"),
    ("zoom.exe", "Zoom"),
    ("ms-teams.exe", "Teams"),
    ("teams.exe", "Teams"),
    ("skype.exe", "Skype"),
    ("slack.exe", "Slack"),
    ("whatsapp.exe", "WhatsApp"),
];

pub struct CallManager {
    mic_endpoint: Option<IAudioEndpointVolume>,
}

impl CallManager {
    pub fn new() -> Self {
        Self {
            mic_endpoint: init_mic_endpoint(),
        }
    }

    /// Detects whether an ongoing voice/video call is active (via active WASAPI
    /// microphone capture session or a call window title) and reads mic mute state.
    pub fn poll(&mut self, windows: &[WindowItem], master_vol: f32) -> CallState {
        let mic_active = has_active_mic_session();
        let mic_muted = self.is_mic_muted();

        // Find matching call window if open
        let mut matched: Option<(String, isize)> = None;
        for w in windows {
            let proc_lower = w.process_name.to_ascii_lowercase();
            let title_lower = w.title.to_ascii_lowercase();

            if let Some((_, display)) = CALL_PROCESS_NAMES.iter().find(|(p, _)| *p == proc_lower) {
                matched = Some(((*display).to_string(), w.hwnd));
                break;
            }
            if title_lower.contains("google meet")
                || title_lower.contains("zoom meeting")
                || title_lower.contains("microsoft teams")
                || title_lower.contains("huddle")
            {
                matched = Some(("Call".to_string(), w.hwnd));
                break;
            }
        }

        // Only show the Call Pill when the microphone is actually active in a session
        // (or a live Meet/Zoom Meeting window is open)
        let explicit_meeting = windows.iter().any(|w| {
            let t = w.title.to_ascii_lowercase();
            t.contains("zoom meeting") || t.contains("meet - ") || t.contains("google meet")
        });

        if mic_active || explicit_meeting {
            let (app_name, hwnd) = match matched {
                Some((n, h)) => (n, Some(h)),
                None => ("Active Call".to_string(), None),
            };
            CallState {
                active: true,
                app_name,
                hwnd,
                mic_muted,
                call_volume: master_vol,
            }
        } else {
            CallState::default()
        }
    }

    pub fn is_mic_muted(&mut self) -> bool {
        if self.mic_endpoint.is_none() {
            self.mic_endpoint = init_mic_endpoint();
        }
        if let Some(ep) = &self.mic_endpoint {
            unsafe {
                return ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            }
        }
        false
    }

    pub fn toggle_mic_mute(&mut self) -> bool {
        if self.mic_endpoint.is_none() {
            self.mic_endpoint = init_mic_endpoint();
        }
        if let Some(ep) = &self.mic_endpoint {
            unsafe {
                let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                let _ = ep.SetMute(!muted, std::ptr::null());
                return !muted;
            }
        }
        false
    }
}

impl Default for CallManager {
    fn default() -> Self {
        Self::new()
    }
}

fn init_mic_endpoint() -> Option<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eCapture, eConsole)
            .ok()?;
        device
            .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
            .ok()
    }
}

fn has_active_mic_session() -> bool {
    unsafe {
        let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return false;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) else {
            return false;
        };
        let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return false;
        };
        let Ok(sessions) = mgr.GetSessionEnumerator() else {
            return false;
        };
        let count = sessions.GetCount().unwrap_or(0);
        for i in 0..count {
            if let Ok(ctrl) = sessions.GetSession(i) {
                if let Ok(state) = ctrl.GetState() {
                    if state == AudioSessionStateActive {
                        return true;
                    }
                }
            }
        }
        false
    }
}
