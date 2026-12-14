//! Pause other media (browser tabs, Spotify, players…) while the adhan plays,
//! through Windows' system media controls, and resume only what we paused.

use std::sync::Mutex;

#[derive(Default)]
pub struct Media {
    /// App ids of the sessions we paused for the current adhan.
    paused: Mutex<Vec<String>>,
}

impl Media {
    /// Pause every session that is playing right now. Blocking: call off the UI thread.
    pub fn pause_playing(&self) {
        let ids = imp::pause_playing().unwrap_or_else(|e| {
            eprintln!("media pause: {e}");
            Vec::new()
        });
        self.paused.lock().unwrap().extend(ids);
    }

    /// Resume the sessions paused by `pause_playing` (if still paused). Blocking.
    pub fn resume_paused(&self) {
        let ids = std::mem::take(&mut *self.paused.lock().unwrap());
        if ids.is_empty() {
            return;
        }
        if let Err(e) = imp::resume(&ids) {
            eprintln!("media resume: {e}");
        }
    }
}

#[cfg(windows)]
mod imp {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };

    fn sessions() -> windows::core::Result<Vec<Session>> {
        let manager = Manager::RequestAsync()?.join()?;
        Ok(manager.GetSessions()?.into_iter().collect())
    }

    fn status(s: &Session) -> Option<Status> {
        s.GetPlaybackInfo().ok()?.PlaybackStatus().ok()
    }

    pub fn pause_playing() -> windows::core::Result<Vec<String>> {
        let mut paused = Vec::new();
        for s in sessions()? {
            if cfg!(debug_assertions) {
                eprintln!("media session {:?}: {:?}", s.SourceAppUserModelId(), status(&s));
            }
            if status(&s) == Some(Status::Playing) && s.TryPauseAsync()?.join().unwrap_or(false) {
                paused.push(s.SourceAppUserModelId()?.to_string());
            }
        }
        Ok(paused)
    }

    pub fn resume(ids: &[String]) -> windows::core::Result<()> {
        for s in sessions()? {
            let id = s.SourceAppUserModelId()?.to_string();
            if ids.contains(&id) && status(&s) == Some(Status::Paused) {
                let _ = s.TryPlayAsync()?.join();
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn pause_playing() -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    pub fn resume(_: &[String]) -> Result<(), String> {
        Ok(())
    }
}
