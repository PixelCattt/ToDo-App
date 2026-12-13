//! Display formatting: times, dates, tag colours, greeting, daily scene.

use crate::civil::{Date, MONTHS_SHORT, WEEKDAYS_SHORT};

/// `9:05 AM` from `09:05`. Malformed input (the time picker never produces any) gives "".
pub fn fmt_time(hhmm: &str) -> String {
    if hhmm.is_empty() {
        return String::new();
    }
    let mut it = hhmm.split(':');
    let (Some(h), Some(m)) = (it.next(), it.next()) else { return String::new() };
    let (Ok(h), Ok(m)) = (h.trim().parse::<i64>(), m.trim().parse::<i64>()) else {
        return String::new();
    };
    format!("{}:{:02} {}", ((h + 11) % 12) + 1, m, if h < 12 { "AM" } else { "PM" })
}

/// `Today, Dec 9` / `Tomorrow, Dec 10` / `Yesterday, Dec 8` / `Fri, Dec 18`.
///
/// Dates follow the OS locale and use the app's fixed English shape.
pub fn fmt_date(iso: &str, today: Date) -> String {
    let Some(d) = Date::parse_iso(iso) else { return String::new() };
    let md = format!("{} {}", MONTHS_SHORT[(d.m - 1) as usize], d.d);
    match d.days() - today.days() {
        0 => format!("Today, {md}"),
        1 => format!("Tomorrow, {md}"),
        -1 => format!("Yesterday, {md}"),
        _ => format!("{}, {md}", WEEKDAYS_SHORT[d.weekday() as usize]),
    }
}

pub const TAG_COLORS: [(&str, &str); 6] = [
    ("#E7F0FC", "#3E7BD6"),
    ("#EFE9FB", "#7A5BC7"),
    ("#E6F2E8", "#4F9463"),
    ("#FCE8EE", "#C94F72"),
    ("#FBF0DC", "#B87718"),
    ("#E4F4F4", "#2E8F8F"),
];

/// `for (const ch of name.toLowerCase()) h = (h * 31 + ch.charCodeAt(0)) >>> 0`.
/// `charCodeAt(0)` of a code point is its first UTF-16 unit, i.e. the high surrogate for emoji.
pub fn tag_color(name: &str) -> (&'static str, &'static str) {
    let mut h: u32 = 0;
    for ch in name.to_lowercase().chars() {
        let mut buf = [0u16; 2];
        let unit = ch.encode_utf16(&mut buf)[0];
        h = h.wrapping_mul(31).wrapping_add(u32::from(unit));
    }
    TAG_COLORS[(h % 6) as usize]
}

/// (greeting, is_sun) for an hour 0..=23.
pub fn greeting(hour: u32) -> (&'static str, bool) {
    if hour < 12 {
        ("Good morning", true)
    } else if hour < 17 {
        ("Good afternoon", false)
    } else if hour < 21 {
        ("Good evening", false)
    } else {
        ("Good night", false)
    }
}

/// Footer scene for a local day count (days since the epoch in local time) plus the click offset.
pub fn scene_index(local_day: i64, offset: usize) -> usize {
    ((local_day + offset as i64).rem_euclid(7)) as usize
}

pub fn percent(done: usize, total: usize) -> u32 {
    if total == 0 {
        0
    } else {
        ((done as f64 / total as f64) * 100.0).round() as u32
    }
}

/// Days since the epoch in local time.
/// `tz_offset_min` is minutes *behind* UTC, so Berlin in winter is -60.
pub fn local_day(now_ms: i64, tz_offset_min: i64) -> i64 {
    (now_ms - tz_offset_min * 60_000).div_euclid(86_400_000)
}

/// How the OS locale orders a short date, so a UK-English machine shows "10 Dec" where a US
/// one shows "Dec 10".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateStyle {
    /// en-US, en-CA: `Fri, Dec 18`
    MonthFirst,
    /// en-GB: `Fri 18 Dec`
    DayFirstNoComma,
    /// en-AU, en-IE, en-IN and anything else we render in English: `Fri, 18 Dec`
    DayFirst,
}

impl DateStyle {
    pub fn from_locale(name: &str) -> DateStyle {
        match name {
            "en-US" | "en-CA" | "en-PH" | "" => DateStyle::MonthFirst,
            "en-GB" => DateStyle::DayFirstNoComma,
            _ => DateStyle::DayFirst,
        }
    }
}

pub fn fmt_date_style(iso: &str, today: Date, style: DateStyle) -> String {
    let Some(d) = Date::parse_iso(iso) else { return String::new() };
    let month = MONTHS_SHORT[(d.m - 1) as usize];
    let md = match style {
        DateStyle::MonthFirst => format!("{month} {}", d.d),
        _ => format!("{} {month}", d.d),
    };
    match d.days() - today.days() {
        0 => format!("Today, {md}"),
        1 => format!("Tomorrow, {md}"),
        -1 => format!("Yesterday, {md}"),
        _ => {
            let wd = WEEKDAYS_SHORT[d.weekday() as usize];
            match style {
                DateStyle::DayFirstNoComma => format!("{wd} {md}"),
                _ => format!("{wd}, {md}"),
            }
        }
    }
}
