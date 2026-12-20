//! Display formatting: times, dates, tag colours, greeting, daily scene.

use crate::civil::Date;
use crate::lang::{t, tr};

/// System-provided date/time formatting data. Populated by the binary crate from OS APIs.
#[derive(Clone, Default)]
pub struct SystemDateFmt {
    pub month_names: [&'static str; 12],
    pub abbreviated_month_names: [&'static str; 12],
    pub weekday_names: [&'static str; 7],
    pub abbreviated_weekday_names: [&'static str; 7],
    pub am_designator: &'static str,
    pub pm_designator: &'static str,
    pub time_separator: &'static str,
    pub short_date_format: &'static str,
    pub time_format: &'static str,
    pub date_is_month_first: bool,
}

impl SystemDateFmt {
    /// English fallback.
    pub fn english() -> Self {
        Self {
            month_names: ["January", "February", "March", "April", "May", "June",
                "July", "August", "September", "October", "November", "December"],
            abbreviated_month_names: ["Jan", "Feb", "Mar", "Apr", "May", "Jun",
                "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
            weekday_names: ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
            abbreviated_weekday_names: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
            am_designator: "AM",
            pm_designator: "PM",
            time_separator: ":",
            short_date_format: "M/d/yyyy",
            time_format: "h:mm tt",
            date_is_month_first: true,
        }
    }
}

/// `9:05 AM` from `09:05`. Uses the system's time format, AM/PM designators and
/// time separator. Malformed input (the time picker never produces any) gives "".
pub fn fmt_time(fmt: &SystemDateFmt, hhmm: &str) -> String {
    if hhmm.is_empty() {
        return String::new();
    }
    let mut it = hhmm.split(':');
    let (Some(h), Some(m)) = (it.next(), it.next()) else { return String::new() };
    let (Ok(h), Ok(m)) = (h.trim().parse::<i64>(), m.trim().parse::<i64>()) else {
        return String::new();
    };

    let use_ampm = fmt.time_format.to_lowercase().contains('t');
    let sep = if fmt.time_separator.is_empty() { ":" } else { fmt.time_separator };

    if use_ampm {
        let ampm = if h < 12 { fmt.am_designator } else { fmt.pm_designator };
        let ampm = if ampm.is_empty() {
            if h < 12 { "AM" } else { "PM" }
        } else { ampm };
        let h12 = ((h + 11) % 12) + 1;
        format!("{h12}{sep}{m:02} {ampm}")
    } else {
        format!("{h:02}{sep}{m:02}")
    }
}

/// Ordinal suffix: 1 -> 1st, 2 -> 2nd, 3 -> 3rd, 4 -> 4th, 11 -> 11th, 21 -> 21st, etc.
fn ordinal(n: u32) -> String {
    let suffix = if (11..=13).contains(&(n % 100)) {
        "th"
    } else {
        match n % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{n}{suffix}")
}

/// `Sun, 20th December` / `Sun, 20th December (Today)` / `Mon, 21st December (Tomorrow)`
/// Same month: `20th December (Today)` / `25th December` / `19th December (Yesterday)`.
/// Different year adds ` 2027` at the end: `Sun, 20th December 2027`.
pub fn fmt_date(fmt: &SystemDateFmt, translation_locale: &str, iso: &str, today: Date) -> String {
    let Some(d) = Date::parse_iso(iso) else { return String::new() };
    let day_diff = d.days() - today.days();

    let day_str = ordinal(d.d);
    let month = fmt.month_names[d.m as usize - 1];
    let wd = fmt.abbreviated_weekday_names[d.weekday() as usize];

    let mut out = format!("{}, {} {}", wd, day_str, month);

    // Append year only when different from today's year
    if d.y != today.y {
        out.push_str(&format!(", {}", d.y));
    }

    // Today / Tomorrow / Yesterday wrapper (applies regardless of month/year)
    let label = match day_diff {
        0 => Some("date.today"),
        1 => Some("date.tomorrow"),
        -1 => Some("date.yesterday"),
        _ => None,
    };
    if let Some(key) = label {
        let wrapper = tr(translation_locale, key, &[]);
        out.push_str(&format!(" ({})", wrapper));
    }

    out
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

/// (greeting, is_sun) for an hour 0..=23. Greeting text follows the translation locale,
/// not the system date locale.
pub fn greeting(translation_locale: &str, hour: u32) -> (&'static str, bool) {
    let key = if hour < 12 {
        "greeting.morning"
    } else if hour < 17 {
        "greeting.afternoon"
    } else if hour < 21 {
        "greeting.evening"
    } else {
        "greeting.night"
    };
    (t(translation_locale, key), hour < 17)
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

/// How the OS locale orders a short date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateStyle {
    /// Month first: `Dec 18`
    MonthFirst,
    /// Day first, no comma: `18 Dec`
    DayFirstNoComma,
    /// Day first, comma: `18, Dec`
    DayFirst,
}

impl DateStyle {
    /// Derive date order from the system's short date format pattern.
    pub fn from_pattern(pattern: &str) -> DateStyle {
        if pattern.is_empty() {
            return DateStyle::MonthFirst;
        }
        let m_pos = pattern.find('M').unwrap_or(usize::MAX);
        let d_pos = pattern.find('d').unwrap_or(usize::MAX);
        if m_pos < d_pos {
            DateStyle::MonthFirst
        } else if pattern.contains(", ") {
            DateStyle::DayFirst
        } else {
            DateStyle::DayFirstNoComma
        }
    }
}

/// Format a date using the system's date style and localized month/weekday names.
/// Same format as fmt_date: weekday, ordinal day, month name, optional year,
/// optional (Today)/(Tomorrow)/(Yesterday) wrapper.
pub fn fmt_date_style(fmt: &SystemDateFmt, translation_locale: &str, iso: &str, today: Date, _style: DateStyle) -> String {
    let Some(d) = Date::parse_iso(iso) else { return String::new() };
    let day_diff = d.days() - today.days();

    let day_str = ordinal(d.d);
    let month = fmt.month_names[d.m as usize - 1];
    let wd = fmt.abbreviated_weekday_names[d.weekday() as usize];

    let mut out = format!("{}, {} {}", wd, day_str, month);

    // Append year only when different from today's year
    if d.y != today.y {
        out.push_str(&format!(", {}", d.y));
    }

    // Today / Tomorrow / Yesterday wrapper (applies regardless of month/year)
    let label = match day_diff {
        0 => Some("date.today"),
        1 => Some("date.tomorrow"),
        -1 => Some("date.yesterday"),
        _ => None,
    };
    if let Some(key) = label {
        let wrapper = tr(translation_locale, key, &[]);
        out.push_str(&format!(" ({})", wrapper));
    }

    out
}
