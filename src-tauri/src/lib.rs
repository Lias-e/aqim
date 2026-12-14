mod audio;
mod media;
mod times;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::path::BaseDirectory;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent, Wry,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

const TRAY_ID: &str = "tray";
/// An adhan whose time passed more than this long ago (PC asleep, app started late) is skipped.
const LATE_LIMIT: chrono::Duration = chrono::Duration::seconds(120);

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    lat: Option<f64>,
    lon: Option<f64>,
    overlay: bool,
    /// Pause other media (browser, Spotify…) while the adhan plays.
    pause_media: bool,
    volume: f32,
    autostart_initialized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { lat: None, lon: None, overlay: true, pause_media: true, volume: 1.0, autostart_initialized: false }
    }
}

struct Tray {
    header: MenuItem<Wry>,
    mute_next: CheckMenuItem<Wry>,
    autostart: CheckMenuItem<Wry>,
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
}

// ---------------------------------------------------------------------------
// Prayer times
// ---------------------------------------------------------------------------

/// Cached week if still fresh, otherwise fetch (and cache) a new one.
fn calendar(state: &AppState, lat: f64, lon: f64, force: bool) -> Result<Vec<Value>, String> {
    if !force {
        if let Some(c) = state.cache.lock().unwrap().as_ref() {
            if times::cache_is_fresh(c, lat, lon) {
                return Ok(c.days.clone());
            }
        }
    }
    let days = times::fetch(lat, lon)?;
    let cache = times::Cache { lat, lon, days: days.clone() };
    times::save_cache(&state.cache_path(), &cache);
    *state.cache.lock().unwrap() = Some(cache);
    Ok(days)
}

#[tauri::command]
async fn get_calendar(app: AppHandle, lat: f64, lon: f64, force: bool) -> Result<Vec<Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        {
            let mut s = state.settings.lock().unwrap();
            s.lat = Some(lat);
            s.lon = Some(lon);
        }
        state.save_settings();
        calendar(&state, lat, lon, force)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_location(state: tauri::State<AppState>) -> Option<Value> {
    let s = state.settings.lock().unwrap();
    Some(json!({ "lat": s.lat?, "lon": s.lon? }))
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

/// Minaret window: bottom-right, standing on the taskbar. Alert card sits to its left.
fn layout_adhan_windows(app: &AppHandle) {
    let Some(wa) = work_area(app) else { return };
    let px = |v: f64| (v * wa.scale).round() as i32;

    let oh = (wa.h as f64 * 0.7) as i32;
    let ow = (oh as f64 * 0.45) as i32;
    let ox = wa.x + wa.w - ow - px(8.0);
    let oy = wa.y + wa.h - oh;
    if let Some(w) = app.get_webview_window("overlay") {
        place(&w, ox, oy, ow, oh);
    }

    let (aw, ah) = (px(320.0), px(104.0));
    if let Some(w) = app.get_webview_window("alert") {
        place(&w, ox - aw, wa.y + wa.h - ah - px(16.0), aw, ah);
    }
}

fn position_main(app: &AppHandle, win: &WebviewWindow) {
    let Some(wa) = work_area(app) else { return };
    let px = |v: f64| (v * wa.scale).round() as i32;
    let (w, h) = (px(380.0), px(620.0).min(wa.h - px(24.0)));
    place(win, wa.x + wa.w - w - px(12.0), wa.y + wa.h - h - px(12.0), w, h);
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
// Adhan
// ---------------------------------------------------------------------------

fn adhan_file(app: &AppHandle) -> Option<PathBuf> {
    let state = app.state::<AppState>();
    let custom = state.dir.join("adhan.mp3");
    if custom.exists() {
        return Some(custom);
    }
    let bundled = app.path().resolve("resources/adhan.mp3", BaseDirectory::Resource).ok()?;
    bundled.exists().then_some(bundled)
}

fn start_adhan(app: &AppHandle, name: &str, time: &str) {
    let state = app.state::<AppState>();
    let (overlay_on, pause_media, volume) = {
        let s = state.settings.lock().unwrap();
        (s.overlay, s.pause_media, s.volume)
    };
    if pause_media {
        let handle = app.clone();
        std::thread::spawn(move || handle.state::<AppState>().media.pause_playing());
    }

    layout_adhan_windows(app);
    let payload = json!({ "prayer": name, "time": time, "durationMs": 0 });

    if let Some(w) = app.get_webview_window("alert") {
        let _ = w.show();
        let _ = app.emit_to("alert", "alert://show", payload.clone());
    }
    if overlay_on {
        if let Some(w) = app.get_webview_window("overlay") {
            let _ = w.show();
            let _ = w.set_ignore_cursor_events(true);
            let _ = app.emit_to("overlay", "overlay://start", payload);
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
    let (name, time) = next_prayer(&state)
        .map(|e| (e.name, e.time))
        .unwrap_or(("العشاء", "--:--".into()));
    start_adhan(&app, name, &time);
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
        let coords = {
            let s = state.settings.lock().unwrap();
            s.lat.zip(s.lon)
        };
        let Some((lat, lon)) = coords else { continue };

        // Keep a week ahead; retry at most every 10 minutes when offline.
        let fresh = state.cache.lock().unwrap().as_ref().is_some_and(|c| times::cache_is_fresh(c, lat, lon));
        if !fresh && last_fetch_try.is_none_or(|t| t.elapsed() > Duration::from_secs(600)) {
            last_fetch_try = Some(Instant::now());
            match calendar(&state, lat, lon, true) {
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

        for e in events.iter().filter(|e| e.adhan && e.at <= now) {
            let id = e.id();
            if !state.fired.lock().unwrap().insert(id) {
                continue;
            }
            if now - e.at > LATE_LIMIT {
                continue; // missed while asleep / before launch: stay quiet
            }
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
            let (handle, name, time) = (app.clone(), e.name, e.time.clone());
            let _ = app.run_on_main_thread(move || start_adhan(&handle, name, &time));
        }

        // Tray header + tooltip: "العشاء 19:00 · بعد 1:23"
        if let Some(next) = events.iter().find(|e| e.adhan && e.at > now) {
            let mins = (next.at - now).num_minutes() + 1;
            let text = format!("{} {} · بعد {}:{:02}", next.name, next.time, mins / 60, mins % 60);
            if text != last_tray {
                last_tray = text.clone();
                if let Some(t) = state.tray.lock().unwrap().as_ref() {
                    let _ = t.header.set_text(&text);
                }
                if let Some(tray) = app.tray_by_id(TRAY_ID) {
                    let _ = tray.set_tooltip(Some(format!("أقم · {text}")));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tray
// ---------------------------------------------------------------------------

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let header = MenuItem::with_id(app, "header", "أقم", false, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "عرض الأوقات", true, None::<&str>)?;
    let test = MenuItem::with_id(app, "test", "تجربة الأذان", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "إيقاف الأذان", true, None::<&str>)?;
    let mute_next = CheckMenuItem::with_id(app, "mute_next", "كتم الأذان القادم", true, false, None::<&str>)?;
    let overlay_on = app.state::<AppState>().settings.lock().unwrap().overlay;
    let overlay = CheckMenuItem::with_id(app, "overlay", "إظهار المئذنة", true, overlay_on, None::<&str>)?;
    let pause_on = app.state::<AppState>().settings.lock().unwrap().pause_media;
    let pause_media =
        CheckMenuItem::with_id(app, "pause_media", "إيقاف الوسائط أثناء الأذان", true, pause_on, None::<&str>)?;
    let autostart_on = app.autolaunch().is_enabled().unwrap_or(false);
    let autostart = CheckMenuItem::with_id(app, "autostart", "التشغيل مع ويندوز", true, autostart_on, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "خروج", true, None::<&str>)?;
    let sep = || PredefinedMenuItem::separator(app);

    let menu = Menu::with_items(
        app,
        &[&header, &sep()?, &show, &test, &stop, &sep()?, &mute_next, &overlay, &pause_media, &autostart, &sep()?, &quit],
    )?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().cloned().expect("app icon"))
        .tooltip("أقم")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let state = app.state::<AppState>();
            match event.id.as_ref() {
                "show" => show_main(app),
                "test" => test_adhan(app.clone()),
                "stop" => state.audio.stop(),
                "overlay" => {
                    {
                        let mut s = state.settings.lock().unwrap();
                        s.overlay = !s.overlay;
                    }
                    state.save_settings();
                }
                "pause_media" => {
                    {
                        let mut s = state.settings.lock().unwrap();
                        s.pause_media = !s.pause_media;
                    }
                    state.save_settings();
                }
                "autostart" => {
                    let al = app.autolaunch();
                    let _ = if al.is_enabled().unwrap_or(false) { al.disable() } else { al.enable() };
                    if let Some(t) = state.tray.lock().unwrap().as_ref() {
                        let _ = t.autostart.set_checked(al.is_enabled().unwrap_or(false));
                    }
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

    *app.state::<AppState>().tray.lock().unwrap() = Some(Tray { header, mute_next, autostart });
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
        .invoke_handler(tauri::generate_handler![
            get_calendar,
            get_location,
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
