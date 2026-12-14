# Aqim → Tauri desktop tray app: plan

Goal: Aqim runs in the background from login, lives in the system tray, plays the adhan at each prayer, and shows a popup some minutes before each prayer and when the adhan starts. The current `src/` web UI becomes the tray popup window.

## Guiding decision: the scheduler lives in Rust

A hidden webview gets throttled (timers slow down, audio can be blocked without a user gesture), and it may not exist at all while the window is closed. So **everything time-critical runs in the Rust core**: loading/caching prayer times, scheduling, notifications, and audio. The webview is only a view: it asks Rust for state and listens for events.

```
┌──────────── Rust core (always running) ────────────┐
│ times.rs      fetch week from aladhan, cache to disk │
│ scheduler.rs  tokio loop → emits PreAlert / Adhan    │
│ audio.rs      rodio playback, stop/volume            │
│ tray.rs       icon, tooltip countdown, menu          │
│ settings.rs   tauri-plugin-store                     │
└───────┬──────────────────────────────▲───────────────┘
        │ events (emit)                │ commands (invoke)
┌───────▼──────────────────────────────┴───────────────┐
│ main window (src/, hidden by default, shown on tray) │
│ alert window (small, always-on-top, "stop adhan")    │
└──────────────────────────────────────────────────────┘
```

## Phase 0: scaffold (half a day)

1. Add `package.json` with `@tauri-apps/cli@^2` and `@tauri-apps/api@^2`. Run `npx tauri init` with `frontendDist: "../src"` and no dev server (the UI is plain static files; a bundler is optional and can come later).
2. `src-tauri/Cargo.toml`: `tauri = { version = "2", features = ["tray-icon", "image-png"] }`, plus `tokio`, `serde`, `chrono`, `chrono-tz`, `reqwest` (json, rustls), `rodio`.
3. Plugins: `tauri-plugin-notification`, `tauri-plugin-autostart`, `tauri-plugin-single-instance`, `tauri-plugin-store`, `tauri-plugin-positioner` (with `tray-icon` feature).
4. App identity: identifier `com.aqim.app`, product name `Aqim` / `أقم`, icons via `npx tauri icon`.
5. Capabilities (`src-tauri/capabilities/default.json`): `core:default`, `notification:default`, `autostart:default`, `store:default`, plus our own commands. Keep it minimal.

## Phase 1: tray-resident shell

- **Main window** in `tauri.conf.json`: `visible: false`, `decorations: false`, `resizable: false`, `skipTaskbar: true`, `alwaysOnTop: true`, 380×600, `transparent` optional.
- **Tray** (`TrayIconBuilder`): left-click toggles the window, positioned above the tray icon with `positioner` (`Position::TrayBottomCenter` on Windows). Hide it again on focus loss (`WindowEvent::Focused(false)`).
- **Tray menu** (right-click): disabled header item "العشاء · 19:00" (updated live), Show, Mute next adhan, Mute today, Start with Windows (check item), Settings, Quit.
- **Tooltip**: "أقم: العشاء بعد 23 د", refreshed every minute.
- **Close = hide**: on `CloseRequested`, `api.prevent_close()` + `window.hide()`. Only "Quit" exits.
- **Single instance**: a second launch just shows the existing window.
- **Autostart**: enabled on first run (with a setting to turn it off); launch with `--hidden` so it starts in the tray.

## Phase 2: prayer times in Rust

- `times.rs`: port the fetch from `scripts.js` to `reqwest`: `GET api.aladhan.com/v1/calendar/from/{d}/to/{d+6}?latitude&longitude&method&shafaq=general&calendarMethod=UAQ`.
- Parse each timing **in the location's timezone** (`meta.timezone` with `chrono-tz`), store as UTC instants. The web version assumes the PC timezone matches the location; Rust should not.
- Cache the week as JSON in `app_data_dir()`; refetch when fewer than 2 days remain, on location change, and at startup if the cache is stale. Works offline for a week.
- Optional later: compute times offline with the `salah` crate and use the API only as a fallback.
- Commands: `get_state() -> { next, prev, today: [..], hijri, location }`, `set_location(lat, lon, label)`, `refresh()`.

**Location.** `navigator.geolocation` in WebView2 depends on Windows location services and is unreliable. Offer, in order:
1. City search (aladhan `timingsByCity` or a geocoder) as the main path.
2. "Use my location" via the webview geolocation when it works.
3. Manual lat/lon in settings.

## Phase 3: scheduler, adhan, popups

`scheduler.rs`: one tokio task.

```text
loop:
  now = Utc::now()
  for each upcoming event in the next 24h:
      if pre_alert_at(event) crossed since last tick and not fired → fire PreAlert
      if event.at crossed since last tick and not fired        → fire Adhan
  update tray tooltip / menu header once per minute
  sleep 1s
```

- Use **short ticks compared to wall clock**, not one long `sleep_until(next)`: long sleeps drift or misfire across sleep/hibernate and clock changes. Keep a `fired: HashSet<(day, prayer, kind)>` so nothing fires twice, and skip events more than ~2 min in the past on wake (no adhan blasting after the laptop wakes up an hour late).
- **PreAlert** (default 15 min before; configurable per prayer, can be 0/off): native toast via `tauri-plugin-notification`: "العشاء بعد 15 دقيقة · 19:00".
- **Adhan**:
  - `audio.rs` plays the adhan with `rodio` from bundled resources (`resources/adhan/*.mp3`, plus a shorter one for Fajr if you want it). Volume from settings. Respect "mute next/today".
  - Show the **alert window**: a small undecorated always-on-top window (bottom corner, ~340×120) with the prayer name, time, and a **Stop** button (`invoke('stop_adhan')`). Auto-close when the audio ends. A native toast cannot control audio, which is why this is its own window.
  - Also emit `prayer://adhan` so the main window can refresh its list.
- Sunrise is never an adhan; it can get an optional "Fajr time ends" pre-alert.

## Phase 3b: minaret overlay

**Status: implemented** in `src-tauri/src/lib.rs` (MVP of phases 0–3 + this overlay). Run with `npm run dev`; `AQIM_TEST_ADHAN=5` fires a test adhan 5 s after launch.

When the adhan starts, one minaret (no background) grows from the taskbar in 3 tiers (base, shaft, top), each sliding up out of the one below, breathes while the adhan plays, and folds back down (top first) when it ends. Page: `src/overlay.html` + `src/overlay/`. Each adhan shows a random minaret variant from `src/overlay/minarets/<name>/` (never the same one twice in a row), generated from `art/` by `tools/split_minaret.py`:

```
python tools/split_minaret.py art/moroccan.webp --name moroccan --cuts 322 529
python tools/split_minaret.py art/mamluk.png   --name mamluk   --cuts 395 670
```

The cuts are the image rows where each balcony/parapet starts. Open the page in a browser for the demo controls (incl. a variant picker).

While the adhan plays, other media is paused through Windows' system media controls (browsers, Spotify, most players) and only what was paused is resumed afterwards (`media.rs`, tray toggle "إيقاف الوسائط أثناء الأذان").

- `overlay.rs`: on `Adhan`, create window `overlay` (`overlay.html`) at runtime: `transparent`, no decorations, no shadow, always on top, skip taskbar, not focusable (never steals focus), full width × ~60% of the primary monitor **work area**, anchored to its bottom; then `set_ignore_cursor_events(true)` so it is click-through.
- Events to the page: `overlay://start { prayer, durationMs }`, `overlay://end` (audio finished or Stop pressed), optional `overlay://cursor { x }` (x in −1..1 from `cursor_position()` ~20×/s, since a click-through window gets no mouse events).
- The page calls `overlay_done` after the exit animation → close the window.
- Needs `app.withGlobalTauri: true` (the page uses `window.__TAURI__`), and the capability must allow the `overlay` window + `overlay_done`.
- Settings: "Show minaret animation" on/off. Skip it when a fullscreen app is in the foreground.

## Phase 4: frontend changes

- Split `scripts.js`: keep rendering; replace `fetch`/`localStorage` with `invoke('get_state')` and `listen('prayer://update')` when `window.__TAURI__` exists, and keep the current web path otherwise, so the page still works in a browser.
- Countdown can stay in JS (it is only visual); refresh state on `visibilitychange`/window show.
- **Settings** view (done): language (ar / en / fr, strings in `src/i18n.js` and `src-tauri/src/i18n.rs`), theme (auto / light / dark), location (city search via Open-Meteo geocoding, or device location), calculation method (auto or an aladhan method id), adhan sound (any mp3/wav/ogg/flac from the PC, copied to the app data folder as `adhan-custom.<ext>`), volume, minaret, media pausing, start with Windows. Settings live in Rust (`get_settings` / `set_settings`, `settings://changed`); in a browser they live in localStorage.
- **Per-prayer alerts** (done): a bell on each row cycles full adhan → notification → silent notification (sunrise: off → notification → silent). Notifications use tauri-plugin-notification.
- The minaret, the adhan card and the tray popup sit on the taskbar clock's side: bottom-left when the Windows display language is right-to-left (`src-tauri/src/shell.rs`).
- Still open: pre-alert minutes before a prayer.
- New `alert.html` for the adhan popup window, same styles.

## Phase 5: packaging

- `npx tauri build` → NSIS installer (lighter than MSI and supports per-user install). Set `bundle.resources` for the adhan audio.
- Windows notifications need the installed app (AppUserModelID); toasts may not show from `tauri dev`. Test notifications from an installed build.
- Later: `tauri-plugin-updater` with signed releases on GitHub.

## Test checklist

- Starts hidden in tray at login; no taskbar entry; second launch only shows the window.
- Clicking the tray opens the popup above the icon; clicking elsewhere hides it; X hides it.
- Set the system clock (or a debug command `debug_fire(kind, prayer)`) to check: pre-alert toast at T−15, adhan + alert window at T, Stop silences it.
- Sleep the PC across a prayer: on wake, no late adhan; next one still fires.
- Offline for a day: times still come from the cache.
- Location in a different timezone than the PC: times are still right.
- Mute today / mute next work and reset correctly.

## Order of work

1. Phase 0 + 1 (tray shell running the current UI) → checkpoint.
2. Phase 2 (Rust times + cache) and Phase 4 frontend hookup.
3. Phase 3 (scheduler, toasts, adhan, alert window) → main feature done.
4. Settings UI, then Phase 5 packaging.
