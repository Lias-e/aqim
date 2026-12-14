// UI strings and date formatting for ar / en / fr.
// Tray menu and notification strings live on the Rust side (src-tauri/src/i18n.rs).

export const LANGS = [
    { code: 'ar', label: 'العربية', dir: 'rtl' },
    { code: 'en', label: 'English', dir: 'ltr' },
    { code: 'fr', label: 'Français', dir: 'ltr' },
];

const STRINGS = {
    ar: {
        app: 'أقم',
        tagline: 'أوقات الصلاة في مدينتك',
        onboard: 'اختر مدينتك أو اسمح بالوصول لموقعك لحساب أوقات الصلاة بدقة. لا يُرسل موقعك إلا لخدمة حساب الأوقات.',
        useGps: 'استخدام موقعي الحالي',
        chooseCity: 'اختيار مدينة',
        locating: 'جارٍ تحديد الموقع…',
        denied: 'تم رفض الوصول للموقع. اختر مدينتك يدوياً أو فعّل الموقع ثم أعد المحاولة.',
        network: 'تعذّر جلب أوقات الصلاة. تحقّق من اتصالك بالإنترنت.',
        refreshFailed: 'تعذّر تحديث الأوقات.',
        next: 'الصلاة القادمة',
        now: 'نحن الآن في وقت {p}',
        location: 'الموقع',
        settings: 'الإعدادات',
        back: 'رجوع',
        currentLocation: 'موقعي الحالي',
        searchCity: 'ابحث عن مدينة…',
        searching: 'جارٍ البحث…',
        noResults: 'لا توجد نتائج',
        searchFailed: 'تعذّر البحث. تحقّق من اتصالك بالإنترنت.',
        language: 'اللغة',
        change: 'تغيير',
        method: 'طريقة الحساب',
        methodAuto: 'تلقائي (الأقرب لموقعك)',
        adhanSound: 'صوت الأذان',
        noSound: 'لا يوجد ملف صوت',
        chooseFile: 'اختيار ملف…',
        play: 'تشغيل',
        stop: 'إيقاف',
        remove: 'إزالة',
        unsupported: 'صيغة غير مدعومة. استخدم ملف mp3 أو wav أو ogg أو flac.',
        volume: 'مستوى الصوت',
        alerts: 'التنبيهات',
        overlay: 'إظهار المئذنة عند الأذان',
        pauseMedia: 'إيقاف الوسائط أثناء الأذان',
        autostart: 'التشغيل مع ويندوز',
        desktopOnly: 'صوت الأذان والتنبيهات متاحة في تطبيق سطح المكتب.',
        modeHint: 'اضغط على الجرس بجانب كل صلاة لتغيير نوع التنبيه.',
        mode_adhan: 'أذان كامل',
        mode_notify: 'إشعار فقط',
        mode_silent: 'إشعار صامت',
        mode_off: 'بدون تنبيه',
        hijriSuffix: 'هـ',
    },
    en: {
        app: 'Aqim',
        tagline: 'Prayer times where you are',
        onboard: 'Choose your city or allow location access to get accurate prayer times. Your location is only sent to the prayer-times service.',
        useGps: 'Use my current location',
        chooseCity: 'Choose a city',
        locating: 'Finding your location…',
        denied: 'Location access was denied. Choose your city instead, or allow location and try again.',
        network: 'Could not get the prayer times. Check your internet connection.',
        refreshFailed: 'Could not update the times.',
        next: 'Next prayer',
        now: 'Now: {p}',
        location: 'Location',
        settings: 'Settings',
        back: 'Back',
        currentLocation: 'My location',
        searchCity: 'Search for a city…',
        searching: 'Searching…',
        noResults: 'No results',
        searchFailed: 'Search failed. Check your internet connection.',
        language: 'Language',
        change: 'Change',
        method: 'Calculation method',
        methodAuto: 'Automatic (nearest authority)',
        adhanSound: 'Adhan sound',
        noSound: 'No sound file',
        chooseFile: 'Choose file…',
        play: 'Play',
        stop: 'Stop',
        remove: 'Remove',
        unsupported: 'Unsupported format. Use an mp3, wav, ogg or flac file.',
        volume: 'Volume',
        alerts: 'Alerts',
        overlay: 'Show the minaret during the adhan',
        pauseMedia: 'Pause media during the adhan',
        autostart: 'Start with Windows',
        desktopOnly: 'The adhan sound and alerts are available in the desktop app.',
        modeHint: 'Tap the bell next to each prayer to change its alert.',
        mode_adhan: 'Full adhan',
        mode_notify: 'Notification only',
        mode_silent: 'Silent notification',
        mode_off: 'No alert',
        hijriSuffix: 'AH',
    },
    fr: {
        app: 'Aqim',
        tagline: 'Les horaires de prière chez vous',
        onboard: "Choisissez votre ville ou autorisez la localisation pour des horaires précis. Votre position n'est envoyée qu'au service de calcul des horaires.",
        useGps: 'Utiliser ma position',
        chooseCity: 'Choisir une ville',
        locating: 'Localisation en cours…',
        denied: "L'accès à la position a été refusé. Choisissez votre ville, ou autorisez la localisation et réessayez.",
        network: 'Impossible de récupérer les horaires. Vérifiez votre connexion internet.',
        refreshFailed: 'Impossible de mettre à jour les horaires.',
        next: 'Prochaine prière',
        now: 'En cours : {p}',
        location: 'Emplacement',
        settings: 'Paramètres',
        back: 'Retour',
        currentLocation: 'Ma position',
        searchCity: 'Rechercher une ville…',
        searching: 'Recherche…',
        noResults: 'Aucun résultat',
        searchFailed: 'La recherche a échoué. Vérifiez votre connexion internet.',
        language: 'Langue',
        change: 'Modifier',
        method: 'Méthode de calcul',
        methodAuto: 'Automatique (autorité la plus proche)',
        adhanSound: "Son de l'adhan",
        noSound: 'Aucun fichier audio',
        chooseFile: 'Choisir un fichier…',
        play: 'Écouter',
        stop: 'Arrêter',
        remove: 'Retirer',
        unsupported: 'Format non pris en charge. Utilisez un fichier mp3, wav, ogg ou flac.',
        volume: 'Volume',
        alerts: 'Alertes',
        overlay: "Afficher le minaret pendant l'adhan",
        pauseMedia: "Mettre les médias en pause pendant l'adhan",
        autostart: 'Lancer avec Windows',
        desktopOnly: "Le son de l'adhan et les alertes sont disponibles dans l'application de bureau.",
        modeHint: "Touchez la cloche à côté de chaque prière pour changer son alerte.",
        mode_adhan: 'Adhan complet',
        mode_notify: 'Notification seule',
        mode_silent: 'Notification silencieuse',
        mode_off: 'Aucune alerte',
        hijriSuffix: 'H',
    },
};

const PRAYER_NAMES = {
    ar: { Fajr: 'الفجر', Sunrise: 'الشروق', Dhuhr: 'الظهر', Asr: 'العصر', Maghrib: 'المغرب', Isha: 'العشاء' },
    en: { Fajr: 'Fajr', Sunrise: 'Sunrise', Dhuhr: 'Dhuhr', Asr: 'Asr', Maghrib: 'Maghrib', Isha: 'Isha' },
    fr: { Fajr: 'Fajr', Sunrise: 'Chourouk', Dhuhr: 'Dhohr', Asr: 'Asr', Maghrib: 'Maghreb', Isha: 'Icha' },
};

// Gregorian months as written in Algeria (جانفي، فيفري، …).
const WEEKDAYS = {
    ar: ['الأحد', 'الإثنين', 'الثلاثاء', 'الأربعاء', 'الخميس', 'الجمعة', 'السبت'],
    en: ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'],
    fr: ['dimanche', 'lundi', 'mardi', 'mercredi', 'jeudi', 'vendredi', 'samedi'],
};
const MONTHS = {
    ar: ['جانفي', 'فيفري', 'مارس', 'أفريل', 'ماي', 'جوان', 'جويلية', 'أوت', 'سبتمبر', 'أكتوبر', 'نوفمبر', 'ديسمبر'],
    en: ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'],
    fr: ['janvier', 'février', 'mars', 'avril', 'mai', 'juin', 'juillet', 'août', 'septembre', 'octobre', 'novembre', 'décembre'],
};
const HIJRI_MONTHS = {
    ar: ['محرّم', 'صفر', 'ربيع الأول', 'ربيع الآخر', 'جمادى الأولى', 'جمادى الآخرة', 'رجب', 'شعبان', 'رمضان', 'شوّال', 'ذو القعدة', 'ذو الحجة'],
    en: ['Muharram', 'Safar', "Rabi' al-Awwal", "Rabi' al-Thani", 'Jumada al-Ula', 'Jumada al-Akhirah', 'Rajab', "Sha'ban", 'Ramadan', 'Shawwal', "Dhu al-Qi'dah", 'Dhu al-Hijjah'],
    fr: ['mouharram', 'safar', 'rabia al-awal', 'rabia ath-thani', 'joumada al-oula', 'joumada ath-thania', 'rajab', 'chaabane', 'ramadan', 'chawwal', 'dhou al-qi’da', 'dhou al-hijja'],
};

// aladhan calculation methods: id → [ar, en, fr]
export const METHODS = {
    1: ['جامعة العلوم الإسلامية، كراتشي', 'University of Islamic Sciences, Karachi', 'Université des sciences islamiques, Karachi'],
    2: ['الجمعية الإسلامية لأمريكا الشمالية', 'Islamic Society of North America', "Société islamique d'Amérique du Nord"],
    3: ['رابطة العالم الإسلامي', 'Muslim World League', 'Ligue islamique mondiale'],
    4: ['جامعة أم القرى، مكة المكرمة', 'Umm Al-Qura University, Makkah', 'Université Umm al-Qura, La Mecque'],
    5: ['الهيئة المصرية العامة للمساحة', 'Egyptian General Authority of Survey', "Autorité générale égyptienne d'arpentage"],
    7: ['معهد الجيوفيزياء، جامعة طهران', 'Institute of Geophysics, University of Tehran', 'Institut de géophysique, Université de Téhéran'],
    8: ['منطقة الخليج', 'Gulf Region', 'Région du Golfe'],
    9: ['الكويت', 'Kuwait', 'Koweït'],
    10: ['قطر', 'Qatar', 'Qatar'],
    11: ['مجلس الشؤون الإسلامية، سنغافورة', 'Majlis Ugama Islam Singapura', 'Majlis Ugama Islam Singapura'],
    12: ['اتحاد المنظمات الإسلامية في فرنسا', 'Union of Islamic Organisations of France', 'Union des organisations islamiques de France'],
    13: ['رئاسة الشؤون الدينية، تركيا', 'Diyanet, Turkey', 'Diyanet, Turquie'],
    14: ['الإدارة الدينية لمسلمي روسيا', 'Spiritual Administration of Muslims of Russia', 'Administration spirituelle des musulmans de Russie'],
    15: ['لجنة رؤية الهلال', 'Moonsighting Committee Worldwide', "Comité d'observation du croissant"],
    16: ['دبي', 'Dubai', 'Dubaï'],
    17: ['إدارة التنمية الإسلامية، ماليزيا', 'JAKIM, Malaysia', 'JAKIM, Malaisie'],
    18: ['وزارة الشؤون الدينية، تونس', 'Ministry of Religious Affairs, Tunisia', 'Ministère des Affaires religieuses, Tunisie'],
    19: ['وزارة الشؤون الدينية والأوقاف، الجزائر', 'Ministry of Religious Affairs, Algeria', 'Ministère des Affaires religieuses, Algérie'],
    20: ['وزارة الشؤون الدينية، إندونيسيا', 'Ministry of Religious Affairs, Indonesia', 'Ministère des Affaires religieuses, Indonésie'],
    21: ['وزارة الأوقاف والشؤون الإسلامية، المغرب', 'Ministry of Habous and Islamic Affairs, Morocco', 'Ministère des Habous et des Affaires islamiques, Maroc'],
    22: ['الجالية الإسلامية في لشبونة', 'Islamic Community of Lisbon', 'Communauté islamique de Lisbonne'],
    23: ['وزارة الأوقاف، الأردن', 'Ministry of Awqaf, Jordan', 'Ministère des Awqaf, Jordanie'],
};

const idx = (lang) => (lang === 'en' ? 1 : lang === 'fr' ? 2 : 0);

export function langInfo(lang) {
    return LANGS.find((l) => l.code === lang) || LANGS[0];
}

export function t(lang, key, vars = {}) {
    const s = (STRINGS[lang] || STRINGS.ar)[key] ?? STRINGS.ar[key] ?? key;
    return s.replace(/\{(\w+)\}/g, (_, v) => vars[v] ?? '');
}

export const prayerName = (lang, key) => (PRAYER_NAMES[lang] || PRAYER_NAMES.ar)[key];

export const methodName = (lang, id) => (METHODS[id] ? METHODS[id][idx(lang)] : '');

/** "الإثنين 14 ديسمبر 2026" / "Monday 14 December 2026" / "lundi 14 décembre 2026" */
export function formatGregorian(lang, date) {
    const l = WEEKDAYS[lang] ? lang : 'ar';
    return `${WEEKDAYS[l][date.getDay()]} ${date.getDate()} ${MONTHS[l][date.getMonth()]} ${date.getFullYear()}`;
}

/** aladhan hijri object → "5 رجب 1448 هـ" */
export function formatHijri(lang, hijri) {
    const l = HIJRI_MONTHS[lang] ? lang : 'ar';
    const month = HIJRI_MONTHS[l][Number(hijri.month.number) - 1] || hijri.month.en;
    return `${Number(hijri.day)} ${month} ${hijri.year} ${t(l, 'hijriSuffix')}`;
}
