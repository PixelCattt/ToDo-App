//! Quick-add parsing: `Gym 6pm`, `Standup at 9:30am`, `Review 17:00`, `Pay rent !high`.
//!
//! The source patterns are JavaScript regexes, where `\d` and `\b` are ASCII-only, `\s` is the JS
//! whitespace set, and the `i` flag folds ASCII only. The Rust `regex` crate is Unicode-aware by
//! default, so every class below is spelled out to keep behaviour identical.

use crate::js::{js_trim, WS};
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub title: String,
    pub time: String,
    pub priority: &'static str,
}

fn re_priority() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(&format!(r"{WS}!((?i-u:high|med|medium|low))(?-u:\b)")).unwrap())
}

fn re_ampm() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(&format!(
            r"{WS}+(?:(?i-u:at){WS}+)?((?-u:\d){{1,2}})(?::((?-u:\d){{2}}))?{WS}*((?i-u:am|pm)){WS}*$"
        ))
        .unwrap()
    })
}

fn re_24h() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // The source's 24-hour pattern has no `i` flag, so `AT 17:00` keeps its `AT`.
    R.get_or_init(|| {
        Regex::new(&format!(r"{WS}+(?:at{WS}+)?([01]?[0-9]|2[0-3]):([0-5][0-9]){WS}*$")).unwrap()
    })
}

pub fn parse_quick_add(text: &str) -> Parsed {
    let mut title = js_trim(text).to_string();
    let mut time = String::new();
    let mut priority = "none";

    if let Some(m) = re_priority().captures(&title) {
        let whole = m.get(0).unwrap().as_str().to_string();
        priority = match m[1].to_ascii_lowercase().as_str() {
            "high" => "high",
            "med" | "medium" => "medium",
            _ => "low",
        };
        // JS `String.replace(string, '')` removes the first occurrence of the matched text.
        title = title.replacen(&whole, "", 1);
    }

    let caps = re_ampm().captures(&title).or_else(|| re_24h().captures(&title));
    if let Some(c) = caps {
        let mut h: u32 = c[1].parse().unwrap();
        let min: u32 = c.get(2).map_or(0, |m| m.as_str().parse().unwrap());
        let ap = c.get(3).map(|m| m.as_str().to_ascii_lowercase());
        match ap.as_deref() {
            Some("pm") if h < 12 => h += 12,
            Some("am") if h == 12 => h = 0,
            _ => {}
        }
        if h < 24 && min < 60 {
            time = format!("{h:02}:{min:02}");
            let start = c.get(0).unwrap().start();
            title.truncate(start);
        }
    }

    let trimmed = js_trim(&title);
    let title = if trimmed.is_empty() { js_trim(text).to_string() } else { trimmed.to_string() };
    Parsed { title, time, priority }
}
