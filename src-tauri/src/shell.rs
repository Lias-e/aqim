//! Where the taskbar clock is. Windows mirrors the taskbar for right-to-left
//! display languages (Arabic, Hebrew, Persian…), which puts the clock and the
//! tray on the left.

#[cfg(windows)]
pub fn clock_on_left() -> bool {
    // Primary language ids of RTL Windows display languages.
    const RTL: [u16; 11] = [
        0x01, // Arabic
        0x0D, // Hebrew
        0x20, // Urdu
        0x29, // Persian
        0x3D, // Yiddish
        0x59, // Sindhi
        0x5A, // Syriac
        0x63, // Pashto
        0x65, // Divehi
        0x80, // Uyghur
        0x92, // Central Kurdish
    ];
    let lang = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    RTL.contains(&(lang & 0x3FF))
}

#[cfg(not(windows))]
pub fn clock_on_left() -> bool {
    false
}
