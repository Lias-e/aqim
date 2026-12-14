//! Prayer times: fetch a week from aladhan, cache it on disk, turn it into
//! absolute instants using the location's own timezone.

use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

pub const DAYS_TO_FETCH: i64 = 7;

/// (aladhan key, is a prayer with an adhan)
pub const PRAYERS: [(&str, bool); 6] = [
    ("Fajr", true),
    ("Sunrise", false),
    ("Dhuhr", true),
    ("Asr", true),
    ("Maghrib", true),
    ("Isha", true),
];

#[derive(Clone, Serialize, Deserialize)]
pub struct Cache {
    pub lat: f64,
    pub lon: f64,
    /// aladhan calculation method id; None = aladhan picks the nearest authority.
    #[serde(default)]
    pub method: Option<u8>,
    /// Raw aladhan day objects, same shape the web UI renders.
    pub days: Vec<Value>,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub key: &'static str,
    pub adhan: bool,
    pub at: DateTime<Utc>,
    /// "DD-MM-YYYY" in the location's calendar
    pub day: String,
    /// "HH:MM" as shown in the location
    pub time: String,
}

impl Event {
    pub fn id(&self) -> String {
        format!("{}|{}", self.day, self.key)
    }
}

fn api_date(d: NaiveDate) -> String {
    d.format("%d-%m-%Y").to_string()
}

pub fn fetch(lat: f64, lon: f64, method: Option<u8>) -> Result<Vec<Value>, String> {
    let start = Local::now().date_naive();
    let end = start + Duration::days(DAYS_TO_FETCH - 1);
    let mut url = format!(
        "https://api.aladhan.com/v1/calendar/from/{}/to/{}?latitude={lat}&longitude={lon}&shafaq=general&calendarMethod=UAQ",
        api_date(start),
        api_date(end)
    );
    if let Some(m) = method {
        url.push_str(&format!("&method={m}"));
    }
    let client = reqwest::blocking::Client::builder()
        .user_agent("Aqim desktop")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let res = client.get(url).send().map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status()));
    }
    let json: Value = res.json().map_err(|e| e.to_string())?;
    match json.get("data") {
        Some(Value::Array(days)) => Ok(days.clone()),
        _ => Err("bad payload".into()),
    }
}

pub fn load_cache(path: &Path) -> Option<Cache> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save_cache(path: &Path, cache: &Cache) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(cache) {
        let _ = std::fs::write(path, text);
    }
}

fn day_key(d: &Value) -> Option<&str> {
    d["date"]["gregorian"]["date"].as_str()
}

/// Usable while it is for these coordinates and method and still holds today and tomorrow.
pub fn cache_is_fresh(cache: &Cache, lat: f64, lon: f64, method: Option<u8>) -> bool {
    if cache.lat != lat || cache.lon != lon || cache.method != method {
        return false;
    }
    let today = Local::now().date_naive();
    let keys: Vec<&str> = cache.days.iter().filter_map(day_key).collect();
    [today, today + Duration::days(1)]
        .iter()
        .all(|d| keys.contains(&api_date(*d).as_str()))
}

fn to_utc<T: TimeZone>(tz: &T, ndt: NaiveDateTime) -> Option<DateTime<Utc>> {
    tz.from_local_datetime(&ndt).earliest().map(|t| t.with_timezone(&Utc))
}

pub fn events(days: &[Value]) -> Vec<Event> {
    let mut out = Vec::new();
    for d in days {
        let Some(date) = day_key(d) else { continue };
        let Ok(nd) = NaiveDate::parse_from_str(date, "%d-%m-%Y") else { continue };
        let tz: Option<Tz> = d["meta"]["timezone"].as_str().and_then(|s| s.parse().ok());
        for (key, adhan) in PRAYERS {
            // "05:12 (CET)" → "05:12"
            let Some(raw) = d["timings"][key].as_str() else { continue };
            let hm = raw.split_whitespace().next().unwrap_or("");
            let Ok(t) = NaiveTime::parse_from_str(hm, "%H:%M") else { continue };
            let ndt = nd.and_time(t);
            let at = match tz {
                Some(tz) => to_utc(&tz, ndt),
                None => to_utc(&Local, ndt),
            };
            if let Some(at) = at {
                out.push(Event { key, adhan, at, day: date.to_string(), time: hm.to_string() });
            }
        }
    }
    out.sort_by_key(|e| e.at);
    out
}
