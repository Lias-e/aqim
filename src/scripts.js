import { LANGS, METHODS, t, langInfo, prayerName, methodName, formatGregorian, formatHijri } from './i18n.js';

// -------------------------------------------------
// Config
// -------------------------------------------------

const PRAYERS = [
    { key: 'Fajr' },
    { key: 'Sunrise', marker: true }, // shown, but not a prayer to count down to
    { key: 'Dhuhr' },
    { key: 'Asr' },
    { key: 'Maghrib' },
    { key: 'Isha' },
];

/** Bell button cycles: prayers have an adhan, sunrise does not. */
const MODE_CYCLE = {
    prayer: ['adhan', 'notify', 'silent'],
    marker: ['off', 'notify', 'silent'],
};

const DAYS_TO_FETCH = 7;
const STORAGE_SETTINGS = 'aqim:settings'; // browser only; the desktop app keeps settings in Rust
const STORAGE_COORDS = 'aqim:coords'; // older browser versions
const STORAGE_DATA = 'aqim:data';

// Desktop app (Tauri): prayer times are fetched and cached by the Rust core,
// which also schedules the adhan. In a browser the page fetches them itself.
const tauri = window.__TAURI__;
const invoke = (cmd, args) => tauri.core.invoke(cmd, args);

const DEFAULTS = {
    lat: null,
    lon: null,
    city: null,
    method: null,
    lang: 'ar',
    modes: { Fajr: 'adhan', Sunrise: 'off', Dhuhr: 'adhan', Asr: 'adhan', Maghrib: 'adhan', Isha: 'adhan' },
    adhan_name: null,
    volume: 1,
    overlay: true,
    pause_media: true,
    autostart: false,
};

// -------------------------------------------------
// DOM
// -------------------------------------------------

const $ = (id) => document.getElementById(id);
const els = {
    metaDate: $('metaDate'),
    metaHijri: $('metaHijri'),
    openLocation: $('openLocation'),
    openSettings: $('openSettings'),
    mainView: $('mainView'),
    locationView: $('locationView'),
    settingsView: $('settingsView'),
    onboard: $('onboard'),
    locate: $('locate'),
    chooseCity: $('chooseCity'),
    error: $('error'),
    next: $('next'),
    nextName: $('nextName'),
    nextTime: $('nextTime'),
    countdown: $('countdown'),
    watchArc: $('watchArc'),
    watchHand: $('watchHand'),
    watchTicks: $('watchTicks'),
    hint: $('hint'),
    list: $('list'),
    foot: $('foot'),
    citySearch: $('citySearch'),
    cityResults: $('cityResults'),
    cityStatus: $('cityStatus'),
    gpsFromPanel: $('gpsFromPanel'),
    locationError: $('locationError'),
    langSeg: $('langSeg'),
    setCity: $('setCity'),
    setCityChange: $('setCityChange'),
    methodSelect: $('methodSelect'),
    soundName: $('soundName'),
    soundPick: $('soundPick'),
    soundPlay: $('soundPlay'),
    soundReset: $('soundReset'),
    soundError: $('soundError'),
    volume: $('volume'),
    optOverlay: $('optOverlay'),
    optPause: $('optPause'),
    optAutostart: $('optAutostart'),
    desktopOnly: $('desktopOnly'),
};

// -------------------------------------------------
// Settings store (Rust in the desktop app, localStorage in a browser)
// -------------------------------------------------

function readJSON(key) {
    try {
        return JSON.parse(localStorage.getItem(key));
    } catch {
        return null;
    }
}

const store = tauri
    ? {
          get: () => invoke('get_settings'),
          set: (patch) => invoke('set_settings', { patch }),
      }
    : {
          async get() {
              const legacy = readJSON(STORAGE_COORDS) || {};
              const saved = readJSON(STORAGE_SETTINGS) || {};
              return { ...DEFAULTS, lat: legacy.lat ?? null, lon: legacy.lon ?? null, ...saved, modes: { ...DEFAULTS.modes, ...saved.modes } };
          },
          async set(patch) {
              const next = { ...settings, ...patch, modes: { ...settings.modes, ...patch.modes } };
              localStorage.setItem(STORAGE_SETTINGS, JSON.stringify(next));
              return next;
          },
      };

let settings = { ...DEFAULTS };
const L = () => settings.lang;
const hasLocation = () => settings.lat != null && settings.lon != null;

async function updateSettings(patch) {
    settings = await store.set(patch);
    applySettings();
    return settings;
}

// -------------------------------------------------
// Dates
// -------------------------------------------------

const pad = (n) => String(n).padStart(2, '0');
const apiDate = (d) => `${pad(d.getDate())}-${pad(d.getMonth() + 1)}-${d.getFullYear()}`;
const dayKey = (d) => apiDate(d);
const hhmm = (d) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;

/** "05:12 (CET)" on "13-12-2026" -> Date in local time */
function parseTiming(dateStr, timing) {
    const [dd, mm, yyyy] = dateStr.split('-').map(Number);
    const [h, m] = timing.split(' ')[0].split(':').map(Number);
    return new Date(yyyy, mm - 1, dd, h, m, 0, 0);
}

// -------------------------------------------------
// Location + data
// -------------------------------------------------

function getUserLocation() {
    return new Promise((resolve, reject) => {
        if (!('geolocation' in navigator)) {
            reject(new Error('unsupported'));
            return;
        }
        navigator.geolocation.getCurrentPosition(
            (pos) => resolve({ lat: pos.coords.latitude, lon: pos.coords.longitude }),
            reject,
            { timeout: 15000, maximumAge: 60 * 60 * 1000 }
        );
    });
}

async function fetchCalendar(force = false) {
    if (tauri) return invoke('get_calendar', { force });

    const { lat, lon, method } = settings;
    const cache = readJSON(STORAGE_DATA);
    if (!force && cache && cache.lat === lat && cache.lon === lon && (cache.method ?? null) === method) {
        const tomorrow = new Date();
        tomorrow.setDate(tomorrow.getDate() + 1);
        const keys = cache.days.map((d) => d.date.gregorian.date);
        if (keys.includes(dayKey(new Date())) && keys.includes(dayKey(tomorrow))) return cache.days;
    }

    const start = new Date();
    const end = new Date();
    end.setDate(end.getDate() + DAYS_TO_FETCH - 1);
    const url =
        `https://api.aladhan.com/v1/calendar/from/${apiDate(start)}/to/${apiDate(end)}` +
        `?latitude=${lat}&longitude=${lon}&shafaq=general&calendarMethod=UAQ` +
        (method != null ? `&method=${method}` : '');

    const res = await fetch(url);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const json = await res.json();
    if (!Array.isArray(json.data)) throw new Error('bad payload');
    localStorage.setItem(STORAGE_DATA, JSON.stringify({ lat, lon, method, days: json.data }));
    return json.data;
}

/** City search (Open-Meteo geocoding, no key needed). */
async function searchCities(query) {
    const url =
        `https://geocoding-api.open-meteo.com/v1/search?count=8&format=json` +
        `&language=${L()}&name=${encodeURIComponent(query)}`;
    const res = await fetch(url);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const json = await res.json();
    return json.results || [];
}

// -------------------------------------------------
// State
// -------------------------------------------------

let days = [];
let events = []; // flat, chronological: { key, marker, at, day }
let renderedStamp = null;
let timer = null;

function buildEvents(data) {
    return data.flatMap((day) =>
        PRAYERS.map((p) => ({
            ...p,
            day: day.date.gregorian.date,
            at: parseTiming(day.date.gregorian.date, day.timings[p.key]),
        }))
    );
}

async function load({ force = false } = {}) {
    setError('');
    const data = await fetchCalendar(force);
    days = data;
    events = buildEvents(data);
    renderedStamp = null;
    showTimes();
    tick();
    clearInterval(timer);
    timer = setInterval(tick, 1000);
}

async function setLocation(patch) {
    await updateSettings(patch);
    await load({ force: true });
}

async function locateAndLoad(button, errorEl) {
    button.disabled = true;
    els.openLocation.disabled = true;
    const label = button.textContent;
    button.textContent = t(L(), 'locating');
    errorEl.hidden = true;
    try {
        const c = await getUserLocation();
        // Round to ~1 km: plenty for prayer times, and keeps less precise data around.
        await setLocation({ lat: Math.round(c.lat * 100) / 100, lon: Math.round(c.lon * 100) / 100, city: null });
        showView('main');
    } catch (err) {
        console.error(err);
        errorEl.textContent = t(L(), err && err.code === 1 ? 'denied' : 'network');
        errorEl.hidden = false;
        if (errorEl === els.error) els.onboard.hidden = false;
    } finally {
        button.disabled = false;
        els.openLocation.disabled = false;
        button.textContent = label;
    }
}

// -------------------------------------------------
// Views
// -------------------------------------------------

let view = 'main';

function showView(name) {
    view = name;
    els.mainView.hidden = name !== 'main';
    els.locationView.hidden = name !== 'location';
    els.settingsView.hidden = name !== 'settings';
    els.openLocation.classList.toggle('is-active', name === 'location');
    els.openSettings.classList.toggle('is-active', name === 'settings');
    if (name === 'location') {
        els.locationError.hidden = true;
        els.citySearch.value = '';
        renderResults(null);
        els.citySearch.focus();
    }
    if (name === 'settings') renderSettings();
}

const toggleView = (name) => showView(view === name ? 'main' : name);

// -------------------------------------------------
// Render: main
// -------------------------------------------------

function setError(msg) {
    els.error.textContent = msg;
    els.error.hidden = !msg;
    if (msg) els.onboard.hidden = false;
}

function showTimes() {
    els.onboard.hidden = true;
    els.next.hidden = false;
    els.list.hidden = false;
    els.foot.hidden = false;
}

function cityLabel() {
    return settings.city || t(L(), 'currentLocation');
}

function renderHeader(todayKey) {
    els.metaDate.textContent = formatGregorian(L(), new Date());
    const day = days.find((d) => d.date.gregorian.date === todayKey);
    if (!day) {
        els.metaHijri.textContent = hasLocation() ? cityLabel() : t(L(), 'tagline');
        return;
    }
    els.metaHijri.textContent = `${formatHijri(L(), day.date.hijri)} · ${cityLabel()}`;
    const m = day.meta.method;
    els.foot.textContent = m ? methodName(L(), m.id) || m.name : '';
}

// Lucide icons (lucide.dev, ISC licence): bell-ring, bell, bell-minus, bell-off
const BELL = {
    adhan: '<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M22 8c0-2.3-.8-4.3-2-6"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/><path d="M4 2C2.8 3.7 2 5.7 2 8"/>',
    notify: '<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/>',
    silent: '<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M15 8h6"/><path d="M16.243 3.757A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673A9.4 9.4 0 0 1 18.667 12"/>',
    off: '<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M17 17H4a1 1 0 0 1-.74-1.673C4.59 13.956 6 12.499 6 8a6 6 0 0 1 .258-1.742"/><path d="m2 2 20 20"/><path d="M8.668 3.01A6 6 0 0 1 18 8c0 2.687.77 4.653 1.707 6.05"/>',
};

function bellButton(e) {
    const mode = settings.modes[e.key] || (e.marker ? 'off' : 'adhan');
    const b = document.createElement('button');
    b.type = 'button';
    b.className = `bell bell--${mode}`;
    b.dataset.key = e.key;
    b.title = t(L(), `mode_${mode}`);
    b.setAttribute('aria-label', `${prayerName(L(), e.key)}: ${b.title}`);
    b.innerHTML = `<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">${BELL[mode] || BELL.notify}</svg>`;
    return b;
}

async function cycleMode(key) {
    const marker = PRAYERS.find((p) => p.key === key)?.marker;
    const cycle = MODE_CYCLE[marker ? 'marker' : 'prayer'];
    const cur = settings.modes[key] || cycle[0];
    const next = cycle[(cycle.indexOf(cur) + 1) % cycle.length];
    await updateSettings({ modes: { [key]: next } });
    renderedStamp = null;
    tick();
}

function renderList(todayKey, now, nextEvent) {
    const todays = events.filter((e) => e.day === todayKey);
    els.list.replaceChildren(
        ...todays.map((e) => {
            const li = document.createElement('li');
            li.className = 'row';
            if (e.marker) li.classList.add('row--marker');
            if (e === nextEvent) li.classList.add('row--next');
            else if (e.at <= now) li.classList.add('row--past');

            const name = document.createElement('span');
            name.className = 'row__name';
            name.textContent = prayerName(L(), e.key);

            const time = document.createElement('time');
            time.className = 'row__time';
            time.dateTime = e.at.toISOString();
            time.textContent = hhmm(e.at);

            li.append(name, time, bellButton(e));
            return li;
        })
    );
}

function formatCountdown(ms) {
    const s = Math.max(0, Math.floor(ms / 1000));
    return `${pad(Math.floor(s / 3600))}:${pad(Math.floor((s % 3600) / 60))}:${pad(s % 60)}`;
}

function buildTicks() {
    const ns = 'http://www.w3.org/2000/svg';
    for (let i = 0; i < 60; i++) {
        const major = i % 5 === 0;
        const l = document.createElementNS(ns, 'line');
        l.setAttribute('x1', 60);
        l.setAttribute('x2', 60);
        l.setAttribute('y1', 74 - 53);
        l.setAttribute('y2', 74 - (major ? 48 : 50.5));
        l.setAttribute('class', major ? 'watch__tick watch__tick--major' : 'watch__tick');
        l.setAttribute('transform', `rotate(${i * 6} 60 74)`);
        els.watchTicks.append(l);
    }
}

function setWatch(fraction) {
    const f = Math.max(0, Math.min(1, fraction));
    els.watchArc.style.strokeDashoffset = String(1 - f);
    els.watchHand.setAttribute('transform', `rotate(${f * 360} 60 74)`);
}

function tick() {
    const now = new Date();
    const prayers = events.filter((e) => !e.marker);
    const nextIdx = prayers.findIndex((e) => e.at > now);

    const tomorrow = new Date(now);
    tomorrow.setDate(tomorrow.getDate() + 1);
    const haveTomorrow = days.some((d) => d.date.gregorian.date === dayKey(tomorrow));

    if (nextIdx === -1 || !haveTomorrow) {
        // Ran out of cached days: fetch a fresh week.
        clearInterval(timer);
        if (hasLocation()) load({ force: true }).catch(() => setError(t(L(), 'refreshFailed')));
        return;
    }

    const next = prayers[nextIdx];
    const prev = prayers[nextIdx - 1];
    const left = next.at - now;

    els.nextName.textContent = prayerName(L(), next.key);
    els.nextTime.textContent = hhmm(next.at);
    els.countdown.textContent = formatCountdown(left);
    els.next.classList.toggle('next--soon', left <= 15 * 60 * 1000);

    if (prev) {
        setWatch((now - prev.at) / (next.at - prev.at));
        els.hint.textContent = t(L(), 'now', { p: prayerName(L(), prev.key) });
    } else {
        setWatch(0);
        els.hint.textContent = '';
    }

    const todayKey = dayKey(now);
    // Re-render the list only when something changes (a prayer passes, a new day, settings).
    const stamp = `${todayKey}|${next.key}|${next.day}`;
    if (stamp !== renderedStamp) {
        renderedStamp = stamp;
        renderHeader(todayKey);
        renderList(todayKey, now, next.day === todayKey ? next : null);
    }
}

// -------------------------------------------------
// Render: location
// -------------------------------------------------

function renderResults(results, status = '') {
    els.cityResults.replaceChildren(
        ...(results || []).map((r) => {
            const li = document.createElement('li');
            const b = document.createElement('button');
            b.type = 'button';
            b.className = 'result';
            const name = document.createElement('span');
            name.className = 'result__name';
            name.textContent = r.name;
            const where = document.createElement('span');
            where.className = 'result__where';
            where.textContent = [r.admin1, r.country].filter(Boolean).join('، ');
            b.append(name, where);
            b.addEventListener('click', () => chooseCity(r));
            li.append(b);
            return li;
        })
    );
    els.cityStatus.textContent = status;
    els.cityStatus.hidden = !status;
}

let searchTimer = null;
let searchRun = 0;

function onSearchInput() {
    clearTimeout(searchTimer);
    const q = els.citySearch.value.trim();
    if (q.length < 2) {
        renderResults(null);
        return;
    }
    searchTimer = setTimeout(async () => {
        const id = ++searchRun;
        renderResults(null, t(L(), 'searching'));
        try {
            const results = await searchCities(q);
            if (id === searchRun) renderResults(results, results.length ? '' : t(L(), 'noResults'));
        } catch (err) {
            console.error(err);
            if (id === searchRun) renderResults(null, t(L(), 'searchFailed'));
        }
    }, 350);
}

async function chooseCity(r) {
    await updateSettings({
        lat: Math.round(r.latitude * 1e4) / 1e4,
        lon: Math.round(r.longitude * 1e4) / 1e4,
        city: r.name,
    });
    showView('main');
    els.next.classList.add('is-loading');
    load({ force: true })
        .catch((err) => {
            console.error(err);
            setError(t(L(), 'network'));
        })
        .finally(() => els.next.classList.remove('is-loading'));
}

// -------------------------------------------------
// Render: settings
// -------------------------------------------------

function segmented(container, options, current, onPick) {
    container.replaceChildren(
        ...options.map(([value, label]) => {
            const b = document.createElement('button');
            b.type = 'button';
            b.className = 'seg__opt';
            b.textContent = label;
            b.setAttribute('aria-pressed', String(value === current));
            b.addEventListener('click', () => onPick(value));
            return b;
        })
    );
}

function renderSettings() {
    const l = L();
    segmented(els.langSeg, LANGS.map((x) => [x.code, x.label]), l, (lang) => updateSettings({ lang }));

    els.setCity.textContent = hasLocation() ? cityLabel() : '—';

    els.methodSelect.replaceChildren(
        new Option(t(l, 'methodAuto'), ''),
        ...Object.keys(METHODS).map((id) => new Option(methodName(l, id), id))
    );
    els.methodSelect.value = settings.method == null ? '' : String(settings.method);

    els.soundName.textContent = settings.adhan_name || t(l, 'noSound');
    els.soundName.classList.toggle('is-empty', !settings.adhan_name);
    els.soundPlay.disabled = !settings.adhan_name;
    els.soundReset.hidden = !settings.adhan_name;
    els.soundPlay.textContent = t(l, previewing ? 'stop' : 'play');
    els.volume.value = Math.round(settings.volume * 100);
    els.optOverlay.checked = settings.overlay;
    els.optPause.checked = settings.pause_media;
    els.optAutostart.checked = settings.autostart;

    document.querySelectorAll('[data-desktop]').forEach((el) => (el.hidden = !tauri));
    els.desktopOnly.hidden = !!tauri;
}

let previewing = false;

function setPreviewing(on) {
    previewing = on;
    els.soundPlay.textContent = t(L(), on ? 'stop' : 'play');
}

// -------------------------------------------------
// Language
// -------------------------------------------------

function applyLanguage() {
    const l = L();
    const root = document.documentElement;
    root.lang = l;
    root.dir = langInfo(l).dir;
    localStorage.setItem('aqim:lang', l);
    document.title = t(l, 'app');
    document.querySelectorAll('[data-i18n]').forEach((el) => (el.textContent = t(l, el.dataset.i18n)));
    document.querySelectorAll('[data-i18n-title]').forEach((el) => {
        el.title = t(l, el.dataset.i18nTitle);
        el.setAttribute('aria-label', el.title);
    });
    document.querySelectorAll('[data-i18n-placeholder]').forEach((el) => (el.placeholder = t(l, el.dataset.i18nPlaceholder)));
}

function applySettings() {
    applyLanguage();
    renderedStamp = null;
    if (events.length) tick();
    else els.metaDate.textContent = formatGregorian(L(), new Date());
    if (view === 'settings') renderSettings();
}

// -------------------------------------------------
// Boot
// -------------------------------------------------

buildTicks();

els.locate.addEventListener('click', () => locateAndLoad(els.locate, els.error));
els.gpsFromPanel.addEventListener('click', () => locateAndLoad(els.gpsFromPanel, els.locationError));
els.chooseCity.addEventListener('click', () => showView('location'));
els.openLocation.addEventListener('click', () => toggleView('location'));
els.openSettings.addEventListener('click', () => toggleView('settings'));
els.setCityChange.addEventListener('click', () => showView('location'));
document.querySelectorAll('[data-back]').forEach((b) => b.addEventListener('click', () => showView('main')));
document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && view !== 'main') showView('main');
});
els.citySearch.addEventListener('input', onSearchInput);
els.list.addEventListener('click', (e) => {
    const b = e.target.closest('.bell');
    if (b) cycleMode(b.dataset.key);
});

els.methodSelect.addEventListener('change', async () => {
    const v = els.methodSelect.value;
    await updateSettings({ method: v === '' ? null : Number(v) });
    if (hasLocation()) load({ force: true }).catch(() => setError(t(L(), 'network')));
});
els.volume.addEventListener('input', () => updateSettings({ volume: Number(els.volume.value) / 100 }));
els.optOverlay.addEventListener('change', () => updateSettings({ overlay: els.optOverlay.checked }));
els.optPause.addEventListener('change', () => updateSettings({ pause_media: els.optPause.checked }));
els.optAutostart.addEventListener('change', () => updateSettings({ autostart: els.optAutostart.checked }));

if (tauri) {
    els.soundPick.addEventListener('click', async () => {
        els.soundError.hidden = true;
        try {
            const s = await invoke('pick_adhan_file');
            if (s) {
                settings = s;
                setPreviewing(false);
                renderSettings();
            }
        } catch (err) {
            console.error(err);
            els.soundError.textContent = t(L(), 'unsupported');
            els.soundError.hidden = false;
        }
    });
    els.soundPlay.addEventListener('click', async () => {
        if (previewing) {
            await invoke('stop_adhan');
            setPreviewing(false);
        } else {
            setPreviewing(await invoke('preview_adhan'));
        }
    });
    els.soundReset.addEventListener('click', async () => {
        settings = await invoke('reset_adhan_file');
        setPreviewing(false);
        renderSettings();
    });
}

settings = await store.get();
applySettings();

if (tauri) {
    // The Rust core refreshed the week in the background: re-render from its cache.
    tauri.event.listen('times://updated', () => {
        if (hasLocation()) load().catch(console.error);
    });
    // Changed from the tray menu, or from another window.
    tauri.event.listen('settings://changed', (e) => {
        settings = e.payload;
        applySettings();
    });
    tauri.event.listen('ui://settings', () => showView('settings'));
    tauri.event.listen('adhan://preview-ended', () => setPreviewing(false));
}

if (hasLocation()) {
    load().catch((err) => {
        console.error(err);
        setError(t(L(), 'network'));
    });
}
