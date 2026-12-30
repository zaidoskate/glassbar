use glassbar_core::config::WeatherConfig;
use glassbar_core::model::WeatherData;
use serde::Deserialize;
use std::ffi::c_void;
use windows::core::{w, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_FLAG_SECURE,
};

#[derive(Deserialize)]
struct OpenMeteoResponse {
    current: OpenMeteoCurrent,
}

#[derive(Deserialize)]
struct OpenMeteoCurrent {
    temperature_2m: f32,
    weather_code: i32,
    is_day: i32,
}

/// Fetches current weather from `api.open-meteo.com` using native Windows WinHTTP.
/// No external HTTP or TLS crates needed.
pub fn fetch_weather(cfg: &WeatherConfig) -> Option<WeatherData> {
    if !cfg.enabled {
        return None;
    }
    let path = format!(
        "/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,weather_code,is_day",
        cfg.latitude, cfg.longitude
    );
    let body = winhttp_get_https("api.open-meteo.com", &path)?;
    let parsed: OpenMeteoResponse = serde_json::from_slice(&body).ok()?;
    Some(WeatherData {
        city: cfg.city.clone(),
        temp_c: parsed.current.temperature_2m,
        weather_code: parsed.current.weather_code,
        is_day: parsed.current.is_day != 0,
        fahrenheit: cfg.fahrenheit,
    })
}

fn winhttp_get_https(host: &str, path: &str) -> Option<Vec<u8>> {
    let host_w: Vec<u16> = host.encode_utf16().chain(std::iter::once(0)).collect();
    let path_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let session = WinHttpOpen(
            w!("GlassBar/0.1"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return None;
        }

        let connect = WinHttpConnect(session, PCWSTR(host_w.as_ptr()), 443, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return None;
        }

        let request = WinHttpOpenRequest(
            connect,
            w!("GET"),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return None;
        }

        let mut out = Vec::new();
        let sent = WinHttpSendRequest(request, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(request, std::ptr::null_mut()).is_ok();

        if sent {
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(request, &mut avail).is_err() || avail == 0 {
                    break;
                }
                // Cap response size to 128 KB for safety
                if out.len() + avail as usize > 131_072 {
                    break;
                }
                let mut chunk = vec![0u8; avail as usize];
                let mut read: u32 = 0;
                if WinHttpReadData(
                    request,
                    chunk.as_mut_ptr().cast::<c_void>(),
                    avail,
                    &mut read,
                )
                .is_err()
                    || read == 0
                {
                    break;
                }
                out.extend_from_slice(&chunk[..read as usize]);
            }
        }

        let _ = WinHttpCloseHandle(request);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);

        if out.is_empty() {
            None
        } else {
            Some(out)
        }
    }
}
