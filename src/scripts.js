// -------------------------------------------------
// Config
// -------------------------------------------------

const PRAYERS = [
    { key: 'Fajr', name: 'الفجر' },
    { key: 'Sunrise', name: 'الشروق', marker: true }, // shown, but not a prayer to count down to
    { key: 'Dhuhr', name: 'الظهر' },
    { key: 'Asr', name: 'العصر' },
    { key: 'Maghrib', name: 'المغرب' },
    { key: 'Isha', name: 'العشاء' },
];

const DAYS_TO_FETCH = 7;
const STORAGE_COORDS = 'aqim:coords';
const STORAGE_DATA = 'aqim:data';

// Desktop app (Tauri): prayer times are fetched and cached by the Rust core,
// which also schedules the adhan. In a browser the page fetches them itself.
const tauri = window.__TAURI__;

// -------------------------------------------------
// DOM
// -------------------------------------------------

const $ = (id) => document.getElementById(id);
const els = {
    meta: $('meta'),
    refresh: $('refresh'),
    onboard: $('onboard'),
    locate: $('locate'),
    error: $('error'),
    next: $('next'),
    nextName: $('nextName'),
    nextTime: $('nextTime'),
    countdown: $('countdown'),
    progress: $('progress'),
    hint: $('hint'),
    list: $('list'),
    foot: $('foot'),
};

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

async function fetchCalendar({ lat, lon }, force = false) {
    if (tauri) return tauri.core.invoke('get_calendar', { lat, lon, force });

    const start = new Date();
    const end = new Date();
    end.setDate(end.getDate() + DAYS_TO_FETCH - 1);

    const url =
        `https://api.aladhan.com/v1/calendar/from/${apiDate(start)}/to/${apiDate(end)}` +
        `?latitude=${lat}&longitude=${lon}&shafaq=general&calendarMethod=UAQ`;

    const res = await fetch(url);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const json = await res.json();
    if (!Array.isArray(json.data)) throw new Error('bad payload');
    return json.data;
}

function readJSON(key) {
    try {
        return JSON.parse(localStorage.getItem(key));
    } catch {
        return null;
    }
}

/** Cached days are usable while they still contain today and tomorrow. */
function cachedDays(coords) {
    const cache = readJSON(STORAGE_DATA);
    if (!cache || !coords || cache.lat !== coords.lat || cache.lon !== coords.lon) return null;
    const tomorrow = new Date();
    tomorrow.setDate(tomorrow.getDate() + 1);
    const keys = cache.days.map((d) => d.date.gregorian.date);
    return keys.includes(dayKey(new Date())) && keys.includes(dayKey(tomorrow)) ? cache.days : null;
}

// -------------------------------------------------
// State
// -------------------------------------------------

let days = [];
let events = []; // flat, chronological: { key, name, marker, at, day }
let renderedDay = null;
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

async function load(coords, { force = false } = {}) {
    setError('');
    let data = force || tauri ? null : cachedDays(coords);
    if (!data) {
        data = await fetchCalendar(coords, force);
        if (!tauri) localStorage.setItem(STORAGE_DATA, JSON.stringify({ ...coords, days: data }));
    }
    days = data;
    events = buildEvents(data);
    renderedDay = null;
    showTimes();
    tick();
    clearInterval(timer);
    timer = setInterval(tick, 1000);
}

async function locateAndLoad() {
    els.locate.disabled = true;
    els.refresh.disabled = true;
    els.locate.textContent = 'جارٍ تحديد الموقع…';
    try {
        const coords = await getUserLocation();
        // Round to ~1 km: plenty for prayer times, and keeps less precise data around.
        coords.lat = Math.round(coords.lat * 100) / 100;
        coords.lon = Math.round(coords.lon * 100) / 100;
        localStorage.setItem(STORAGE_COORDS, JSON.stringify(coords));
        await load(coords, { force: true });
    } catch (err) {
        console.error(err);
        const denied = err && err.code === 1;
        setError(
            denied
                ? 'تم رفض الوصول للموقع. فعّله من إعدادات المتصفح ثم أعد المحاولة.'
                : 'تعذّر جلب أوقات الصلاة. تحقّق من اتصالك بالإنترنت.'
        );
    } finally {
        els.locate.disabled = false;
        els.refresh.disabled = false;
        els.locate.textContent = 'اسمح بالوصول لموقعك';
    }
}

// -------------------------------------------------
// Render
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
    els.refresh.hidden = false;
}

function renderHeader(todayKey) {
    const day = days.find((d) => d.date.gregorian.date === todayKey);
    if (!day) return;
    const h = day.date.hijri;
    const city = (day.meta.timezone || '').split('/').pop().replace(/_/g, ' ');
    els.meta.textContent = `${h.weekday.ar} ${h.day} ${h.month.ar} ${h.year}` + (city ? ` · ${city}` : '');
    els.foot.textContent = day.meta.method ? day.meta.method.name : '';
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
            name.textContent = e.name;

            const time = document.createElement('time');
            time.className = 'row__time';
            time.dateTime = e.at.toISOString();
            time.textContent = hhmm(e.at);

            li.append(name, time);
            return li;
        })
    );
}

function formatCountdown(ms) {
    const s = Math.max(0, Math.floor(ms / 1000));
    return `${pad(Math.floor(s / 3600))}:${pad(Math.floor((s % 3600) / 60))}:${pad(s % 60)}`;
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
        const coords = readJSON(STORAGE_COORDS);
        clearInterval(timer);
        if (coords) load(coords, { force: true }).catch(() => setError('تعذّر تحديث الأوقات.'));
        return;
    }

    const next = prayers[nextIdx];
    const prev = prayers[nextIdx - 1];
    const left = next.at - now;

    els.nextName.textContent = next.name;
    els.nextTime.textContent = hhmm(next.at);
    els.countdown.textContent = formatCountdown(left);
    els.next.classList.toggle('next--soon', left <= 15 * 60 * 1000);

    if (prev) {
        const span = next.at - prev.at;
        els.progress.style.transform = `scaleX(${Math.min(1, (now - prev.at) / span)})`;
        els.hint.textContent = `نحن الآن في وقت ${prev.name}`;
    } else {
        els.progress.style.transform = 'scaleX(0)';
        els.hint.textContent = '';
    }

    const todayKey = dayKey(now);
    // Re-render the list only when something changes (new minute crossing a prayer, or new day).
    const stamp = `${todayKey}|${next.key}|${next.day}`;
    if (stamp !== renderedDay) {
        renderedDay = stamp;
        renderHeader(todayKey);
        renderList(todayKey, now, next.day === todayKey ? next : null);
    }
}

// -------------------------------------------------
// Boot
// -------------------------------------------------

els.locate.addEventListener('click', locateAndLoad);
els.refresh.addEventListener('click', locateAndLoad);

const savedCoords = readJSON(STORAGE_COORDS) || (tauri && (await tauri.core.invoke('get_location')));
if (tauri) {
    // The Rust core refreshed the week in the background: re-render from its cache.
    tauri.event.listen('times://updated', () => {
        const coords = readJSON(STORAGE_COORDS) || savedCoords;
        if (coords) load(coords).catch(console.error);
    });
}
if (savedCoords) {
    load(savedCoords).catch((err) => {
        console.error(err);
        setError('تعذّر جلب أوقات الصلاة. تحقّق من اتصالك بالإنترنت.');
    });
}
