//! Quick-add parsing: `Pay rent !high @19:00 #home`.
//!
//! A token is a whitespace-delimited word that starts with `!`, `@` or `#`, so it always has
//! a space (or the start/end of the text) on both sides. Anything that is not a *valid* token
//! stays in the title untouched.
//!
//! - `!hi`/`!high`/`!med`/`!medium`/`!lo`/`!low` -> priority
//! - `@19:00`/`@9PM`/`@9:30PM`                   -> time today
//! - `@1h`/`@1w2d1h22m`                          -> now + duration
//! - `@1w2d5h2m|19:00`                           -> now + duration, then at that time on that day
//! - `@9-25`/`@2027-09-25`/`@19`                 -> date (`@19` = day of the current month)
//! - `@9-25|9:05PM`                              -> date + time
//! - `#work`                                     -> label (repeatable)
//!
//! Only the last valid `!` and the last valid `@` are used; earlier ones stay in the title.
//! Removing a token also removes the single space after it, so the space before it remains.
//!
//! The parser never indexes into strings at arbitrary offsets and never panics on user input.

use crate::civil::{civil_from_days, days_in_month};
use crate::js::{is_js_whitespace, js_trim};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub title: String,
    /// `HH:MM`, or empty when no time was given.
    pub time: String,
    /// ISO `YYYY-MM-DD`, or `None` when no date/time was given.
    pub date: Option<String>,
    pub priority: &'static str,
    pub labels: Vec<String>,
}

const MIN: i64 = 60_000;
const DAY: i64 = 86_400_000;

/// `(date, time)` where `time` is `None` for date-only tokens.
type DateTime = (String, Option<String>);

fn parse_priority(s: &str) -> Option<&'static str> {
    match s.to_ascii_lowercase().as_str() {
        "hi" | "high" => Some("high"),
        "med" | "medium" => Some("medium"),
        "lo" | "low" => Some("low"),
        _ => None,
    }
}

/// `19:00`, `9PM`, `9:30pm` -> (hour, minute).
fn parse_time(s: &str) -> Option<(u32, u32)> {
    if !s.is_ascii() {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    let (body, ampm) = match (lower.strip_suffix("am"), lower.strip_suffix("pm")) {
        (Some(b), _) => (b, Some(false)),
        (_, Some(b)) => (b, Some(true)),
        _ => (lower.as_str(), None),
    };
    let (h, m) = match body.split_once(':') {
        Some((h, m)) => {
            if m.len() != 2 {
                return None;
            }
            (h, m)
        }
        // A bare number is only a time when am/pm follows (`@9pm`); otherwise it is a date.
        None if ampm.is_some() => (body, "0"),
        None => return None,
    };
    if h.is_empty() || h.len() > 2 || !h.bytes().all(|b| b.is_ascii_digit()) || !m.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    if m > 59 {
        return None;
    }
    let h = match ampm {
        None if h < 24 => h,
        Some(pm) if (1..=12).contains(&h) => (h % 12) + if pm { 12 } else { 0 },
        _ => return None,
    };
    Some((h, m))
}

/// `1w2d1h22m` -> milliseconds. Units must be in w, d, h, m order, each at most once.
fn parse_duration(s: &str) -> Option<i64> {
    if s.is_empty() || !s.is_ascii() {
        return None;
    }
    let mut rest = s;
    let mut total: i64 = 0;
    let mut stage = 0; // index into UNITS of the first unit still allowed
    const UNITS: [(u8, i64); 4] = [(b'w', 7 * DAY), (b'd', DAY), (b'h', 60 * MIN), (b'm', MIN)];
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || digits >= rest.len() {
            return None;
        }
        let n: i64 = rest[..digits].parse().ok()?;
        let unit = rest.as_bytes()[digits];
        let idx = UNITS.iter().position(|(u, _)| *u == unit)?;
        if idx < stage {
            return None;
        }
        stage = idx + 1;
        total = total.checked_add(n.checked_mul(UNITS[idx].1)?)?;
        rest = &rest[digits + 1..];
    }
    Some(total)
}

fn valid_date(y: i32, m: u32, d: u32) -> Option<String> {
    if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
        return None;
    }
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

fn num(s: &str) -> Option<u32> {
    if s.is_empty() || s.len() > 4 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// `2027-9-25`, `9-25`, `19` -> ISO date. `today` is the local (y, m).
fn parse_date(s: &str, year: i32, month: u32) -> Option<String> {
    let parts: Vec<&str> = s.split('-').collect();
    match parts.as_slice() {
        [y, m, d] if y.len() == 4 => valid_date(num(y)? as i32, num(m)?, num(d)?),
        [m, d] => valid_date(year, num(m)?, num(d)?),
        [d] => valid_date(year, month, num(d)?),
        _ => None,
    }
}

/// Local calendar date and `HH:MM` for an instant.
fn local_parts(ms: i64, tz_offset_min: i64) -> Option<(i32, u32, u32, u32, u32)> {
    let local = ms.checked_sub(tz_offset_min.checked_mul(MIN)?)?;
    let d = civil_from_days(local.div_euclid(DAY));
    let min_of_day = local.rem_euclid(DAY) / MIN;
    Some((d.y, d.m, d.d, (min_of_day / 60) as u32, (min_of_day % 60) as u32))
}

fn fmt_time((h, m): (u32, u32)) -> String {
    format!("{h:02}:{m:02}")
}

/// Parse the part after `@`. Returns `(date, time)`; `time` is `None` for date-only tokens.
fn parse_at(args: &str, now_ms: i64, tz_offset_min: i64) -> Option<DateTime> {
    let (ny, nm, nd, _, _) = local_parts(now_ms, tz_offset_min)?;
    let today = valid_date(ny, nm, nd)?;

    if let Some((left, right)) = args.split_once('|') {
        let time = parse_time(right)?;
        if let Some(dur) = parse_duration(left) {
            let (y, m, d, _, _) = local_parts(now_ms.checked_add(dur)?, tz_offset_min)?;
            return Some((valid_date(y, m, d)?, Some(fmt_time(time))));
        }
        return Some((parse_date(left, ny, nm)?, Some(fmt_time(time))));
    }
    if let Some(time) = parse_time(args) {
        return Some((today, Some(fmt_time(time))));
    }
    if let Some(dur) = parse_duration(args) {
        let (y, m, d, h, min) = local_parts(now_ms.checked_add(dur)?, tz_offset_min)?;
        return Some((valid_date(y, m, d)?, Some(fmt_time((h, min)))));
    }
    Some((parse_date(args, ny, nm)?, None))
}

enum Kind {
    Prio(&'static str),
    At(DateTime),
    Label(String),
}

/// `now_ms` is the current UTC time in ms; `tz_offset_min` is `UTC - local` in minutes
/// (the same convention as JS `getTimezoneOffset`).
pub fn parse_quick_add(text: &str, now_ms: i64, tz_offset_min: i64) -> Parsed {
    let trimmed = js_trim(text);

    // Split into whitespace-delimited words with their byte spans.
    let mut words: Vec<(usize, usize, Option<Kind>)> = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in trimmed.char_indices().chain(std::iter::once((trimmed.len(), ' '))) {
        match (is_js_whitespace(c), start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                let word = &trimmed[s..i];
                let kind = match word.as_bytes()[0] {
                    b'!' => parse_priority(&word[1..]).map(Kind::Prio),
                    b'@' => parse_at(&word[1..], now_ms, tz_offset_min).map(Kind::At),
                    b'#' if word.len() > 1 => Some(Kind::Label(word[1..].to_string())),
                    _ => None,
                };
                words.push((s, i, kind));
                start = None;
            }
            _ => {}
        }
    }

    // Only the last valid `!` and the last valid `@` are consumed; earlier ones stay in the title.
    let last_prio = words.iter().rposition(|w| matches!(w.2, Some(Kind::Prio(_))));
    let last_at = words.iter().rposition(|w| matches!(w.2, Some(Kind::At(_))));

    let mut priority = "none";
    let mut time = String::new();
    let mut date = None;
    let mut labels = Vec::new();
    let mut title = String::new();
    let mut copied = 0; // end of the text already copied into `title`

    for (idx, (s, e, kind)) in words.iter().enumerate() {
        let used = match kind {
            Some(Kind::Prio(p)) if Some(idx) == last_prio => {
                priority = p;
                true
            }
            Some(Kind::At((d, t))) if Some(idx) == last_at => {
                date = Some(d.clone());
                time = t.clone().unwrap_or_default();
                true
            }
            Some(Kind::Label(l)) => {
                labels.push(l.clone());
                true
            }
            _ => false,
        };
        if used {
            title.push_str(&trimmed[copied..*s]);
            // Drop the token plus exactly one trailing whitespace character.
            copied = *e + trimmed[*e..].chars().next().map_or(0, char::len_utf8);
        }
    }
    title.push_str(&trimmed[copied.min(trimmed.len())..]);

    let title = js_trim(&title);
    let title = if title.is_empty() { trimmed } else { title };
    Parsed { title: title.to_string(), time, date, priority, labels }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-20 18:00 UTC, local = UTC+1 -> 19:00 local.
    const NOW: i64 = 1_797_789_600_000;
    const TZ: i64 = -60;

    fn p(s: &str) -> Parsed {
        parse_quick_add(s, NOW, TZ)
    }

    #[test]
    fn plain_title() {
        let r = p("Buy milk");
        assert_eq!((r.title.as_str(), r.priority, r.time.as_str(), r.date), ("Buy milk", "none", "", None));
    }

    #[test]
    fn crash_regression_e_bang_hi() {
        let r = p("e !hi");
        assert_eq!((r.title.as_str(), r.priority), ("e", "high"));
    }

    #[test]
    fn spec_example() {
        let r = p("#important Pay !high @19:00 Rent to some@onemail.com!");
        assert_eq!(r.title, "Pay Rent to some@onemail.com!");
        assert_eq!(r.priority, "high");
        assert_eq!((r.time.as_str(), r.date.as_deref()), ("19:00", Some("2026-12-20")));
        assert_eq!(r.labels, vec!["important"]);
    }

    #[test]
    fn needs_spaces_and_removes_one_trailing_space() {
        assert_eq!(p("Pay!highRent").title, "Pay!highRent");
        assert_eq!(p("Pay !high Rent").title, "Pay Rent");
        assert_eq!(p("Pay !high  Rent").title, "Pay  Rent");
        assert_eq!(p("Pay Rent !high").title, "Pay Rent");
    }

    #[test]
    fn priorities() {
        for (s, want) in [("hi", "high"), ("high", "high"), ("med", "medium"), ("medium", "medium"), ("lo", "low"), ("low", "low")] {
            assert_eq!(p(&format!("x !{s}")).priority, want);
        }
        assert_eq!(p("x !HIGH").priority, "high");
        let r = p("x !nope");
        assert_eq!((r.priority, r.title.as_str()), ("none", "x !nope"));
    }

    #[test]
    fn last_valid_wins_earlier_stay_in_title() {
        let r = p("a !low b !high c !wat");
        assert_eq!(r.priority, "high");
        assert_eq!(r.title, "a !low b c !wat");
        let r = p("a @9:00 b @10:00");
        assert_eq!(r.time, "10:00");
        assert_eq!(r.title, "a @9:00 b");
    }

    #[test]
    fn times() {
        assert_eq!(p("x @19:00").time, "19:00");
        assert_eq!(p("x @9PM").time, "21:00");
        assert_eq!(p("x @9:30PM").time, "21:30");
        assert_eq!(p("x @12am").time, "00:00");
        assert_eq!(p("x @12pm").time, "12:00");
        assert_eq!(p("x @24:00").title, "x @24:00");
        assert_eq!(p("x @13pm").title, "x @13pm");
    }

    #[test]
    fn durations_use_local_time() {
        let r = p("x @1h");
        assert_eq!((r.time.as_str(), r.date.as_deref()), ("20:00", Some("2026-12-20")));
        let r = p("x @1w2d5h2m|19:00");
        assert_eq!((r.time.as_str(), r.date.as_deref()), ("19:00", Some("2026-12-30")));
        let r = p("x @1w2d5h2m|9:05PM");
        assert_eq!((r.time.as_str(), r.date.as_deref()), ("21:05", Some("2026-12-30")));
        // Crossing local midnight.
        let r = p("x @5h");
        assert_eq!((r.time.as_str(), r.date.as_deref()), ("00:00", Some("2026-12-21")));
        assert_eq!(p("x @1d1w").title, "x @1d1w");
        assert_eq!(p("x @99999999999999999999w").title, "x @99999999999999999999w");
    }

    #[test]
    fn dates() {
        let r = p("x @9-25");
        assert_eq!((r.date.as_deref(), r.time.as_str()), (Some("2026-09-25"), ""));
        assert_eq!(p("x @2027-9-25").date.as_deref(), Some("2027-09-25"));
        assert_eq!(p("x @2027-09-25").date.as_deref(), Some("2027-09-25"));
        assert_eq!(p("x @19").date.as_deref(), Some("2026-12-19"));
        assert_eq!(p("x @9-25|19:00").time, "19:00");
        assert_eq!(p("x @2027-09-25|9:05PM").time, "21:05");
        assert_eq!(p("x @2-30").title, "x @2-30");
        assert_eq!(p("x @32").title, "x @32");
        assert_eq!(p("x @13-1").title, "x @13-1");
    }

    #[test]
    fn labels() {
        let r = p("#work x #urgent #home");
        assert_eq!(r.title, "x");
        assert_eq!(r.labels, vec!["work", "urgent", "home"]);
        assert_eq!(p("x # y").title, "x # y");
    }

    #[test]
    fn only_tokens_keeps_original_text() {
        assert_eq!(p("!high").title, "!high");
        assert_eq!(p("   ").title, "");
    }

    #[test]
    fn unicode_never_panics() {
        for s in ["ünï !hi", "@９", "日本語 @１９:００ #ラベル", "@\u{0301}", "x\u{3000}!hi\u{3000}y", "!", "@", "#", "@|", "@1h|", "@|9pm", "||", "@-", "@--"] {
            let _ = p(s);
        }
        assert_eq!(p("x\u{3000}!hi\u{3000}y").title, "x\u{3000}y");
    }
}
