//! Strings the Rust side shows itself: tray menu, tray tooltip, notifications,
//! and the adhan card. The web UI has its own table in src/i18n.js.

pub const LANGS: [&str; 3] = ["ar", "en", "fr"];

pub fn lang_or_default(lang: &str) -> &'static str {
    LANGS.into_iter().find(|l| *l == lang).unwrap_or("ar")
}

pub fn t(lang: &str, key: &str) -> &'static str {
    let (ar, en, fr) = match key {
        "app" => ("أقم", "Aqim", "Aqim"),
        "show" => ("عرض الأوقات", "Show prayer times", "Afficher les horaires"),
        "settings" => ("الإعدادات", "Settings", "Paramètres"),
        "test" => ("تجربة الأذان", "Test the adhan", "Tester l'adhan"),
        "stop" => ("إيقاف الأذان", "Stop the adhan", "Arrêter l'adhan"),
        "mute_next" => ("كتم الأذان القادم", "Mute the next adhan", "Couper le prochain adhan"),
        "overlay" => ("إظهار المئذنة", "Show the minaret", "Afficher le minaret"),
        "pause_media" => ("إيقاف الوسائط أثناء الأذان", "Pause media during the adhan", "Mettre les médias en pause pendant l'adhan"),
        "autostart" => ("التشغيل مع ويندوز", "Start with Windows", "Lancer avec Windows"),
        "quit" => ("خروج", "Quit", "Quitter"),
        "in" => ("بعد", "in", "dans"),
        "time_for" => ("حان وقت", "Time for", "C'est l'heure de"),
        "adhan_time" => ("حان وقت الأذان", "Time for the adhan", "C'est l'heure de l'adhan"),
        "stop_short" => ("إيقاف", "Stop", "Arrêter"),
        _ => ("", "", ""),
    };
    match lang {
        "en" => en,
        "fr" => fr,
        _ => ar,
    }
}

pub fn prayer(lang: &str, key: &str) -> &'static str {
    let (ar, en, fr) = match key {
        "Fajr" => ("الفجر", "Fajr", "Fajr"),
        "Sunrise" => ("الشروق", "Sunrise", "Chourouk"),
        "Dhuhr" => ("الظهر", "Dhuhr", "Dhohr"),
        "Asr" => ("العصر", "Asr", "Asr"),
        "Maghrib" => ("المغرب", "Maghrib", "Maghreb"),
        "Isha" => ("العشاء", "Isha", "Icha"),
        _ => ("", "", ""),
    };
    match lang {
        "en" => en,
        "fr" => fr,
        _ => ar,
    }
}

pub fn is_rtl(lang: &str) -> bool {
    lang == "ar"
}
