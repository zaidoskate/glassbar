use glassbar_core::model::MediaState;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};

/// Reads the current Windows System Media Transport Controls (SMTC) session.
pub fn poll_media_state() -> MediaState {
    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return MediaState::default();
    };
    let Ok(manager) = op.get() else {
        return MediaState::default();
    };
    let Ok(session) = manager.GetCurrentSession() else {
        return MediaState::default();
    };

    let playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .map(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let (title, artist) = session
        .TryGetMediaPropertiesAsync()
        .ok()
        .and_then(|p| p.get().ok())
        .map(|props| {
            let t = props.Title().map(|s| s.to_string()).unwrap_or_default();
            let a = props.Artist().map(|s| s.to_string()).unwrap_or_default();
            (t, a)
        })
        .unwrap_or_default();

    let active = !title.is_empty() || playing;
    MediaState {
        active,
        playing,
        title,
        artist,
    }
}

#[derive(Debug, Clone, Copy)]
pub enum MediaAction {
    TogglePlayPause,
    Next,
    Previous,
}

pub fn send_media_action(action: MediaAction) {
    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return;
    };
    let Ok(manager) = op.get() else {
        return;
    };
    let Ok(session) = manager.GetCurrentSession() else {
        return;
    };
    match action {
        MediaAction::TogglePlayPause => {
            if let Ok(req) = session.TryTogglePlayPauseAsync() {
                let _ = req.get();
            }
        }
        MediaAction::Next => {
            if let Ok(req) = session.TrySkipNextAsync() {
                let _ = req.get();
            }
        }
        MediaAction::Previous => {
            if let Ok(req) = session.TrySkipPreviousAsync() {
                let _ = req.get();
            }
        }
    }
}
