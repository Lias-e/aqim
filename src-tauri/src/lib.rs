mod audio;
mod i18n;
mod media;
mod shell;
mod times;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::path::BaseDirectory;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent, Wry,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;

const TRAY_ID: &str = "tray";
/// An alert whose time passed more than this long ago (PC asleep, app started late) is skipped.
const LATE_LIMIT: chrono::Duration = chrono::Duration::seconds(120);
/// Audio formats rodio decodes out of the box.
const AUDIO_EXTS: [&str; 4] = ["mp3", "wav", "ogg", "flac"];

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// What happens at a prayer time.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
enum Mode {
    /// Full adhan: audio, minaret, alert card.
    Adhan,
    /// A Windows notification with its sound.
    Notify,
    /// A Windows notification without sound.
    Silent,
    /// Nothing.
    Off,
}

fn default_mode(key: &str) -> Mode {
    if key == "Sunrise" {
        Mode::Off
    } else {
        Mode::Adhan
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    lat: Option<f64>,
    lon: Option<f64>,
    /// Name of the chosen city; None when the location came from the device.
    city: Option<String>,
    /// aladhan calculation method; None = the nearest authority (aladhan's choice).
    method: Option<u8>,
    lang: String,
    /// Per prayer (aladhan key) alert mode; missing = default_mode().
    modes: HashMap<String, Mode>,
    /// Original file name of the user's adhan, copied into the app data folder.
    adhan_name: Option<String>,
    overlay: bool,
    /// Pause other media (browser, Spotify…) while the adhan plays.
    pause_media: bool,
    volume: f32,
    autostart_initialized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lat: None,
            lon: None,
            city: None,
            method: None,
            lang: "ar".into(),
            modes: HashMap::new(),
            adhan_name: None,
            overlay: true,
            pause_media: true,
            volume: 1.0,
            autostart_initialized: false,
        }
    }
}

impl Settings {
    fn mode(&self, key: &str) -> Mode {
        self.modes.get(key).copied().unwrap_or_else(|| default_mode(key))
    }
    fn lang(&self) -> &'static str {
        i18n::lang_or_default(&self.lang)
    }
}

struct Tray {
    header: MenuItem<Wry>,
    show: MenuItem<Wry>,
    settings: MenuItem<Wry>,
    test: MenuItem<Wry>,
    stop: MenuItem<Wry>,
    mute_next: CheckMenuItem<Wry>,
    overlay: CheckMenuItem<Wry>,
    pause_media: CheckMenuItem<Wry>,
    autostart: CheckMenuItem<Wry>,
    quit: MenuItem<Wry>,
}

struct AppState {
    dir: PathBuf,
    settings: Mutex<Settings>,
    cache: Mutex<Option<times::Cache>>,
    fired: Mutex<HashSet<String>>,
    audio: audio::Audio,
    media: media::Media,
    tray: Mutex<Option<Tray>>,
    main_hidden_at: Mutex<Option<Instant>>,
    /// Set when the location or method changes so the scheduler refetches now.
    refetch: Mutex<bool>,
}

impl AppState {
    fn settings_path(&self) -> PathBuf {
        self.dir.join("settings.json")
    }
    fn cache_path(&self) -> PathBuf {
        self.dir.join("times.json")
    }
    fn save_settings(&self) {
        let s = self.settings.lock().unwrap().clone();
        let _ = std::fs::create_dir_all(&self.dir);
        if let Ok(text) = serde_json::to_string_pretty(&s) {
            let _ = std::fs::write(self.settings_path(), text);
        }
    }
    fn custom_adhan_path(&self) -> Option<PathBuf> {
        let s = self.settings.lock().unwrap();
        s.adhan_name.as_ref()?;
        AUDIO_EXTS
            .iter()
            .map(|ext| self.dir.join(format!("adhan-custom.{ext}")))
            .find(|p| p.exists())
    }
}

fn clock_on_left() -> bool {
    static LEFT: OnceLock<bool> = OnceLock::new();
    *LEFT.get_or_init(shell::clock_on_left)
}

// ---------------------------------------------------------------------------
// Prayer times
// ---------------------------------------------------------------------------

/// Cached week if still fresh, otherwise fetch (and cache) a new one.
fn calendar(state: &AppState, force: bool) -> Result<Vec<Value>, String> {
    let (lat, lon, method) = {
        let s = state.settings.lock().unwrap();
        match (s.lat, s.lon) {
            (Some(lat), Some(lon)) => (lat, lon, s.method),
            _ => return Err("no location".into()),
        }
    };
    if !force {
        if let Some(c) = state.cache.lock().unwrap().as_ref() {
            if times::cache_is_fresh(c, lat, lon, method) {
                return Ok(c.days.clone());
            }
        }
    }
    let days = times::fetch(lat, lon, method)?;
    let cache = times::Cache { lat, lon, method, days: days.clone() };
    times::save_cache(&state.cache_path(), &cache);
    *state.cache.lock().unwrap() = Some(cache);
    Ok(days)
}

#[tauri::command]
async fn get_calendar(app: AppHandle, force: bool) -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(move || calendar(&app.state::<AppState>(), force))
        .await
        .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

fn settings_json(app: &AppHandle) -> Value {
    let state = app.state::<AppState>();
    let s = state.settings.lock().unwrap().clone();
    let modes: HashMap<&str, Mode> = times::PRAYERS.iter().map(|(k, _)| (*k, s.mode(k))).collect();
    json!({
        "lat": s.lat,
        "lon": s.lon,
        "city": s.city,
        "method": s.method,
        "lang": s.lang(),
        "modes": modes,
        "adhan_name": s.adhan_name,
        "overlay": s.overlay,
        "pause_media": s.pause_media,
        "volume": s.volume,
        "autostart": app.autolaunch().is_enabled().unwrap_or(false),
    })
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Value {
    settings_json(&app)
}

/// Merge `patch` into the settings. Unknown keys are ignored, so are values of the wrong type.
#[tauri::command]
fn set_settings(app: AppHandle, patch: serde_json::Map<String, Value>) -> Value {
    let state = app.state::<AppState>();
    let editable = ["lat", "lon", "city", "method", "lang", "modes", "overlay", "pause_media", "volume"];
    let (before, after) = {
        let mut s = state.settings.lock().unwrap();
        let before = s.clone();
        let mut v = serde_json::to_value(&*s).unwrap_or_default();
        for (k, val) in patch.iter().filter(|(k, _)| editable.contains(&k.as_str())) {
            if k == "modes" {
                // Merge per prayer instead of replacing the whole map.
                if let (Some(dst), Some(src)) = (v["modes"].as_object_mut(), val.as_object()) {
                    for (pk, pv) in src {
                        dst.insert(pk.clone(), pv.clone());
                    }
                }
            } else {
                v[k] = val.clone();
            }
        }
        if let Ok(mut new) = serde_json::from_value::<Settings>(v) {
            new.volume = new.volume.clamp(0.0, 1.0);
            *s = new;
        }
        (before, s.clone())
    };
    if let Some(on) = patch.get("autostart").and_then(Value::as_bool) {
        let al = app.autolaunch();
        let _ = if on { al.enable() } else { al.disable() };
    }
    state.save_settings();

    if before.lat != after.lat || before.lon != after.lon || before.method != after.method {
        *state.refetch.lock().unwrap() = true;
    }
    if (after.volume - before.volume).abs() > f32::EPSILON {
        state.audio.set_volume(after.volume);
    }
    sync_tray(&app);
    let v = settings_json(&app);
    let _ = app.emit("settings://changed", v.clone());
    v
}

/// Let the user choose an audio file; it is checked, then copied into the app data folder.
/// Returns the new settings, or None when the dialog was cancelled.
#[tauri::command]
async fn pick_adhan_file(app: AppHandle) -> Result<Option<Value>, String> {
    let lang = app.state::<AppState>().settings.lock().unwrap().lang();
    let title = match lang {
        "en" => "Choose an adhan audio file",
        "fr" => "Choisir un fichier audio pour l'adhan",
        _ => "اختر ملف صوت للأذان",
    };
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(picked) = handle
            .dialog()
            .file()
            .set_title(title)
            .add_filter("Audio", &AUDIO_EXTS)
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let src = picked.into_path().map_err(|e| e.to_string())?;
        audio::check(&src).map_err(|_| "unsupported".to_string())?;
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .filter(|e| AUDIO_EXTS.contains(&e.as_str()))
            .ok_or("unsupported")?;

        let state = handle.state::<AppState>();
        state.audio.stop();
        std::fs::create_dir_all(&state.dir).map_err(|e| e.to_string())?;
        for old in AUDIO_EXTS {
            let _ = std::fs::remove_file(state.dir.join(format!("adhan-custom.{old}")));
        }
        std::fs::copy(&src, state.dir.join(format!("adhan-custom.{ext}"))).map_err(|e| e.to_string())?;
        state.settings.lock().unwrap().adhan_name =
            src.file_name().map(|n| n.to_string_lossy().into_owned());
        state.save_settings();
        let v = settings_json(&handle);
        let _ = handle.emit("settings://changed", v.clone());
        Ok(Some(v))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn reset_adhan_file(app: AppHandle) -> Value {
    let state = app.state::<AppState>();
    state.audio.stop();
    for ext in AUDIO_EXTS {
        let _ = std::fs::remove_file(state.dir.join(format!("adhan-custom.{ext}")));
    }
    state.settings.lock().unwrap().adhan_name = None;
    state.save_settings();
    let v = settings_json(&app);
    let _ = app.emit("settings://changed", v.clone());
    v
}

/// Play the adhan sound alone (settings page), without minaret or card.
/// Returns false when there is no sound to play.
#[tauri::command]
fn preview_adhan(app: AppHandle) -> bool {
    let Some(file) = adhan_file(&app) else { return false };
    let state = app.state::<AppState>();
    let volume = state.settings.lock().unwrap().volume;
    let handle = app.clone();
    state.audio.play(Some(file), volume, move || {
        let _ = handle.emit_to("main", "adhan://preview-ended", ());
    });
    true
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

struct WorkArea {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f64,
}

fn work_area(app: &AppHandle) -> Option<WorkArea> {
    let m = app.primary_monitor().ok().flatten()?;
    let wa = m.work_area();
    Some(WorkArea {
        x: wa.position.x,
        y: wa.position.y,
        w: wa.size.width as i32,
        h: wa.size.height as i32,
        scale: m.scale_factor(),
    })
}

fn place(win: &WebviewWindow, x: i32, y: i32, w: i32, h: i32) {
    let _ = win.set_size(PhysicalSize::new(w.max(1) as u32, h.max(1) as u32));
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

/// Minaret window stands on the taskbar on the clock's side (right, or left on
/// a right-to-left Windows). The alert card sits next to it, towards the middle.
fn layout_adhan_windows(app: &AppHandle) {
    let Some(wa) = work_area(app) else { return };
    let px = |v: f64| (v * wa.scale).round() as i32;
    let left = clock_on_left();

    let oh = (wa.h as f64 * 0.7) as i32;
    let ow = (oh as f64 * 0.45) as i32;
    let ox = if left { wa.x + px(8.0) } else { wa.x + wa.w - ow - px(8.0) };
    let oy = wa.y + wa.h - oh;
    if let Some(w) = app.get_webview_window("overlay") {
        place(&w, ox, oy, ow, oh);
    }

    let (aw, ah) = (px(320.0), px(104.0));
    let ax = if left { ox + ow } else { ox - aw };
    if let Some(w) = app.get_webview_window("alert") {
        place(&w, ax, wa.y + wa.h - ah - px(16.0), aw, ah);
    }
}

fn position_main(app: &AppHandle, win: &WebviewWindow) {
    let Some(wa) = work_area(app) else { return };
    let px = |v: f64| (v * wa.scale).round() as i32;
    let (w, h) = (px(380.0), px(660.0).min(wa.h - px(24.0)));
    let x = if clock_on_left() { wa.x + px(12.0) } else { wa.x + wa.w - w - px(12.0) };
    place(win, x, wa.y + wa.h - h - px(12.0), w, h);
}

fn show_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        position_main(app, &win);
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn toggle_main(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else { return };
    // Clicking the tray icon first blurs (and hides) the popup; don't reopen it right away.
    let just_hidden = app
        .state::<AppState>()
        .main_hidden_at
        .lock()
        .unwrap()
        .is_some_and(|t| t.elapsed() < Duration::from_millis(300));
    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
    } else if !just_hidden {
        show_main(app);
    }
}

fn build_overlay_windows(app: &AppHandle) -> tauri::Result<()> {
    let overlay = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("Aqim")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focusable(false)
        .focused(false)
        .visible(false)
        .build()?;
    overlay.set_ignore_cursor_events(true)?;

    WebviewWindowBuilder::new(app, "alert", WebviewUrl::App("alert.html".into()))
        .title("Aqim")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focusable(false)
        .focused(false)
        .visible(false)
        .build()?;

    layout_adhan_windows(app);
    Ok(())
}

// ---------------------------------------------------------------------------
// Adhan and notifications
// ---------------------------------------------------------------------------

fn adhan_file(app: &AppHandle) -> Option<PathBuf> {
    let state = app.state::<AppState>();
    if let Some(custom) = state.custom_adhan_path() {
        return Some(custom);
    }
    // Older versions: a file dropped by hand into the app data folder.
    let legacy = state.dir.join("adhan.mp3");
    if legacy.exists() {
        return Some(legacy);
    }
    let bundled = app.path().resolve("resources/adhan.mp3", BaseDirectory::Resource).ok()?;
    bundled.exists().then_some(bundled)
}

fn start_adhan(app: &AppHandle, key: &str, time: &str) {
    let state = app.state::<AppState>();
    let (overlay_on, pause_media, volume, lang) = {
        let s = state.settings.lock().unwrap();
        (s.overlay, s.pause_media, s.volume, s.lang())
    };
    if pause_media {
        let handle = app.clone();
        std::thread::spawn(move || handle.state::<AppState>().media.pause_playing());
    }

    layout_adhan_windows(app);
    let name = i18n::prayer(lang, key);

    if let Some(w) = app.get_webview_window("alert") {
        let _ = w.show();
        let card = json!({
            "prayer": name,
            "time": time,
            "label": i18n::t(lang, "adhan_time"),
            "stop": i18n::t(lang, "stop_short"),
            "lang": lang,
            "dir": if i18n::is_rtl(lang) { "rtl" } else { "ltr" },
        });
        let _ = app.emit_to("alert", "alert://show", card);
    }
    if overlay_on {
        if let Some(w) = app.get_webview_window("overlay") {
            let _ = w.show();
            let _ = w.set_ignore_cursor_events(true);
            let _ = app.emit_to("overlay", "overlay://start", json!({ "prayer": key, "durationMs": 0 }));
        }
    }

    let handle = app.clone();
    state.audio.play(adhan_file(app), volume, move || end_adhan(&handle));
}

/// Audio finished or was stopped: let the minaret fold away, drop the alert card.
fn end_adhan(app: &AppHandle) {
    let _ = app.emit_to("overlay", "overlay://end", ());
    let handle = app.clone();
    std::thread::spawn(move || handle.state::<AppState>().media.resume_paused());
    if let Some(w) = app.get_webview_window("alert") {
        let _ = w.hide();
    }
}

fn notify(app: &AppHandle, key: &str, time: &str, with_sound: bool) {
    let lang = app.state::<AppState>().settings.lock().unwrap().lang();
    let name = i18n::prayer(lang, key);
    let title = if key == "Sunrise" { name.to_string() } else { format!("{} {}", i18n::t(lang, "time_for"), name) };
    let mut b = app.notification().builder().title(title).body(time);
    if with_sound {
        b = b.sound("Default");
    }
    if let Err(e) = b.show() {
        eprintln!("notification: {e}");
    }
}

#[tauri::command]
fn stop_adhan(app: AppHandle) {
    app.state::<AppState>().audio.stop();
}

/// Sent by the overlay page once its exit animation is over.
#[tauri::command]
fn overlay_done(app: AppHandle) {
    if let Some(w) = app.get_webview_window("overlay") {
        let _ = w.hide();
    }
}

fn next_prayer(state: &AppState) -> Option<times::Event> {
    let now = chrono::Utc::now();
    let cache = state.cache.lock().unwrap();
    times::events(&cache.as_ref()?.days).into_iter().find(|e| e.adhan && e.at > now)
}

#[tauri::command]
fn test_adhan(app: AppHandle) {
    let state = app.state::<AppState>();
    let (key, time) = next_prayer(&state).map(|e| (e.key, e.time)).unwrap_or(("Isha", "--:--".into()));
    start_adhan(&app, key, &time);
}

// ---------------------------------------------------------------------------
// Scheduler
// ---------------------------------------------------------------------------

fn scheduler(app: AppHandle) {
    let mut last_fetch_try: Option<Instant> = None;
    let mut last_tray = String::new();

    loop {
        std::thread::sleep(Duration::from_secs(1));
        let state = app.state::<AppState>();
        let (coords, method, lang) = {
            let s = state.settings.lock().unwrap();
            (s.lat.zip(s.lon), s.method, s.lang())
        };
        let Some((lat, lon)) = coords else { continue };

        // Keep a week ahead; retry at most every 10 minutes when offline.
        let fresh = state.cache.lock().unwrap().as_ref().is_some_and(|c| times::cache_is_fresh(c, lat, lon, method));
        let asked = std::mem::take(&mut *state.refetch.lock().unwrap());
        if !fresh && (asked || last_fetch_try.is_none_or(|t| t.elapsed() > Duration::from_secs(600))) {
            last_fetch_try = Some(Instant::now());
            match calendar(&state, true) {
                Ok(_) => {
                    let _ = app.emit_to("main", "times://updated", ());
                }
                Err(e) => eprintln!("prayer times: {e}"),
            }
        }

        let events = match state.cache.lock().unwrap().as_ref() {
            Some(c) => times::events(&c.days),
            None => continue,
        };
        let now = chrono::Utc::now();

        for e in events.iter().filter(|e| e.at <= now) {
            if !state.fired.lock().unwrap().insert(e.id()) {
                continue;
            }
            if now - e.at > LATE_LIMIT {
                continue; // missed while asleep / before launch: stay quiet
            }
            let mode = state.settings.lock().unwrap().mode(e.key);
            if mode == Mode::Off {
                continue;
            }
            if e.adhan {
                let muted = state
                    .tray
                    .lock()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|t| t.mute_next.is_checked().unwrap_or(false));
                if muted {
                    if let Some(t) = state.tray.lock().unwrap().as_ref() {
                        let _ = t.mute_next.set_checked(false);
                    }
                    continue;
                }
            }
            let (handle, key, time) = (app.clone(), e.key, e.time.clone());
            match mode {
                Mode::Adhan if e.adhan => {
                    let _ = app.run_on_main_thread(move || start_adhan(&handle, key, &time));
                }
                Mode::Silent => notify(&app, key, &time, false),
                _ => notify(&app, key, &time, true),
            }
        }

        // Tray header + tooltip: "العشاء 19:00 · بعد 1:23"
        if let Some(next) = events.iter().find(|e| e.adhan && e.at > now) {
            let mins = (next.at - now).num_minutes() + 1;
            let text = format!(
                "{} {} · {} {}:{:02}",
                i18n::prayer(lang, next.key),
                next.time,
                i18n::t(lang, "in"),
                mins / 60,
                mins % 60
            );
            if text != last_tray {
                last_tray = text.clone();
                if let Some(t) = state.tray.lock().unwrap().as_ref() {
                    let _ = t.header.set_text(&text);
                }
                if let Some(tray) = app.tray_by_id(TRAY_ID) {
                    let _ = tray.set_tooltip(Some(format!("{} · {text}", i18n::t(lang, "app"))));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tray
// ---------------------------------------------------------------------------

/// Bring the tray menu in line with the settings (language, check marks).
fn sync_tray(app: &AppHandle) {
    let state = app.state::<AppState>();
    let s = state.settings.lock().unwrap().clone();
    let lang = s.lang();
    if let Some(t) = state.tray.lock().unwrap().as_ref() {
        let _ = t.show.set_text(i18n::t(lang, "show"));
        let _ = t.settings.set_text(i18n::t(lang, "settings"));
        let _ = t.test.set_text(i18n::t(lang, "test"));
        let _ = t.stop.set_text(i18n::t(lang, "stop"));
        let _ = t.mute_next.set_text(i18n::t(lang, "mute_next"));
        let _ = t.overlay.set_text(i18n::t(lang, "overlay"));
        let _ = t.pause_media.set_text(i18n::t(lang, "pause_media"));
        let _ = t.autostart.set_text(i18n::t(lang, "autostart"));
        let _ = t.quit.set_text(i18n::t(lang, "quit"));
        let _ = t.overlay.set_checked(s.overlay);
        let _ = t.pause_media.set_checked(s.pause_media);
        let _ = t.autostart.set_checked(app.autolaunch().is_enabled().unwrap_or(false));
    };
}

fn toggle_setting(app: &AppHandle, f: impl FnOnce(&mut Settings)) {
    let state = app.state::<AppState>();
    f(&mut state.settings.lock().unwrap());
    state.save_settings();
    let _ = app.emit("settings://changed", settings_json(app));
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let s = app.state::<AppState>().settings.lock().unwrap().clone();
    let lang = s.lang();
    let tr = |k| i18n::t(lang, k);
    let header = MenuItem::with_id(app, "header", tr("app"), false, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", tr("show"), true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", tr("settings"), true, None::<&str>)?;
    let test = MenuItem::with_id(app, "test", tr("test"), true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", tr("stop"), true, None::<&str>)?;
    let mute_next = CheckMenuItem::with_id(app, "mute_next", tr("mute_next"), true, false, None::<&str>)?;
    let overlay = CheckMenuItem::with_id(app, "overlay", tr("overlay"), true, s.overlay, None::<&str>)?;
    let pause_media = CheckMenuItem::with_id(app, "pause_media", tr("pause_media"), true, s.pause_media, None::<&str>)?;
    let autostart_on = app.autolaunch().is_enabled().unwrap_or(false);
    let autostart = CheckMenuItem::with_id(app, "autostart", tr("autostart"), true, autostart_on, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", tr("quit"), true, None::<&str>)?;
    let sep = || PredefinedMenuItem::separator(app);

    let menu = Menu::with_items(
        app,
        &[
            &header, &sep()?, &show, &settings, &test, &stop, &sep()?, &mute_next, &overlay, &pause_media, &autostart,
            &sep()?, &quit,
        ],
    )?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().cloned().expect("app icon"))
        .tooltip(tr("app"))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let state = app.state::<AppState>();
            match event.id.as_ref() {
                "show" => show_main(app),
                "settings" => {
                    show_main(app);
                    let _ = app.emit_to("main", "ui://settings", ());
                }
                "test" => test_adhan(app.clone()),
                "stop" => state.audio.stop(),
                "overlay" => toggle_setting(app, |s| s.overlay = !s.overlay),
                "pause_media" => toggle_setting(app, |s| s.pause_media = !s.pause_media),
                "autostart" => {
                    let al = app.autolaunch();
                    let _ = if al.is_enabled().unwrap_or(false) { al.disable() } else { al.enable() };
                    if let Some(t) = state.tray.lock().unwrap().as_ref() {
                        let _ = t.autostart.set_checked(al.is_enabled().unwrap_or(false));
                    }
                    let _ = app.emit("settings://changed", settings_json(app));
                }
                "quit" => {
                    state.audio.stop();
                    state.media.resume_paused();
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                toggle_main(tray.app_handle());
            }
        })
        .build(app)?;

    *app.state::<AppState>().tray.lock().unwrap() =
        Some(Tray { header, show, settings, test, stop, mute_next, overlay, pause_media, autostart, quit });
    Ok(())
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_calendar,
            get_settings,
            set_settings,
            pick_adhan_file,
            reset_adhan_file,
            preview_adhan,
            stop_adhan,
            overlay_done,
            test_adhan
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let dir = app.path().app_data_dir()?;
            let settings: Settings = std::fs::read_to_string(dir.join("settings.json"))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default();
            let cache = times::load_cache(&dir.join("times.json"));
            let has_location = settings.lat.is_some();

            app.manage(AppState {
                dir,
                settings: Mutex::new(settings),
                cache: Mutex::new(cache),
                fired: Mutex::new(HashSet::new()),
                audio: audio::Audio::default(),
                media: media::Media::default(),
                tray: Mutex::new(None),
                main_hidden_at: Mutex::new(None),
                refetch: Mutex::new(false),
            });

            // Start with Windows by default, once, in installed (release) builds only.
            if !cfg!(debug_assertions) {
                let state = app.state::<AppState>();
                let first = !state.settings.lock().unwrap().autostart_initialized;
                if first {
                    let _ = app.autolaunch().enable();
                    state.settings.lock().unwrap().autostart_initialized = true;
                    state.save_settings();
                }
            }

            build_tray(&handle)?;
            build_overlay_windows(&handle)?;

            // Main window is a tray popup: hide on blur / close instead of quitting.
            if let Some(main) = app.get_webview_window("main") {
                let h = handle.clone();
                main.on_window_event(move |event| match event {
                    WindowEvent::Focused(false) | WindowEvent::CloseRequested { .. } => {
                        if let WindowEvent::CloseRequested { api, .. } = event {
                            api.prevent_close();
                        }
                        if let Some(w) = h.get_webview_window("main") {
                            let _ = w.hide();
                        }
                        *h.state::<AppState>().main_hidden_at.lock().unwrap() = Some(Instant::now());
                    }
                    _ => {}
                });
                // First run: no location yet, so open the window to ask for it.
                if !has_location {
                    show_main(&handle);
                }
            }

            // Dev aid: AQIM_TEST_ADHAN=5 fires a test adhan 5 s after launch.
            if let Some(secs) = std::env::var("AQIM_TEST_ADHAN").ok().and_then(|v| v.parse().ok()) {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(secs));
                    let h2 = h.clone();
                    let _ = h.run_on_main_thread(move || test_adhan(h2));
                });
            }

            std::thread::spawn(move || scheduler(handle));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Aqim")
        .run(|_app, event| {
            // Closing every window must not quit a tray app.
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}
