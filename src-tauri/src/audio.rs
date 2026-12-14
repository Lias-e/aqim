//! Adhan playback on its own thread (rodio's output stream is not Send).

use rodio::{Decoder, OutputStream, Sink};
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How long the overlay stays up when there is no adhan file to play.
const SILENT_DURATION: Duration = Duration::from_secs(20);

#[derive(Clone, Default)]
pub struct Audio {
    sink: Arc<Mutex<Option<Arc<Sink>>>>,
    stop: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
}

impl Audio {
    /// Plays `file` (or waits SILENT_DURATION if None / unplayable), then calls
    /// `on_end` unless a newer play() superseded this one.
    pub fn play(&self, file: Option<PathBuf>, volume: f32, on_end: impl FnOnce() + Send + 'static) {
        self.stop_sink();
        self.stop.store(false, Ordering::SeqCst);
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let me = self.clone();

        thread::spawn(move || {
            let played = file.as_ref().map(|f| me.play_file(f, volume));
            match played {
                Some(Ok(())) => {}
                other => {
                    if let Some(Err(e)) = other {
                        eprintln!("adhan audio: {e}");
                    }
                    let until = Instant::now() + SILENT_DURATION;
                    while Instant::now() < until && !me.stop.load(Ordering::SeqCst) {
                        thread::sleep(Duration::from_millis(100));
                    }
                }
            }
            if me.generation.load(Ordering::SeqCst) == gen {
                *me.sink.lock().unwrap() = None;
                on_end();
            }
        });
    }

    fn play_file(&self, file: &PathBuf, volume: f32) -> Result<(), String> {
        let (_stream, handle) = OutputStream::try_default().map_err(|e| e.to_string())?;
        let sink = Arc::new(Sink::try_new(&handle).map_err(|e| e.to_string())?);
        let src = Decoder::new(BufReader::new(File::open(file).map_err(|e| e.to_string())?))
            .map_err(|e| e.to_string())?;
        sink.set_volume(volume);
        sink.append(src);
        *self.sink.lock().unwrap() = Some(sink.clone());
        // Keep `_stream` alive until the sink drains or is stopped.
        while !sink.empty() && !self.stop.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(100));
        }
        sink.stop();
        Ok(())
    }

    fn stop_sink(&self) {
        if let Some(s) = self.sink.lock().unwrap().as_ref() {
            s.stop();
        }
    }

    /// Change the volume of what is playing now (settings slider).
    pub fn set_volume(&self, volume: f32) {
        if let Some(s) = self.sink.lock().unwrap().as_ref() {
            s.set_volume(volume);
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.stop_sink();
    }
}

/// Whether rodio can decode `file` (used to reject unsupported files up front).
pub fn check(file: &std::path::Path) -> Result<(), String> {
    let f = File::open(file).map_err(|e| e.to_string())?;
    Decoder::new(BufReader::new(f)).map(|_| ()).map_err(|e| e.to_string())
}
