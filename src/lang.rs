//! Translations. Every `langs/*.json` next to the cargo.toml is embedded into the exe at
//! compile time, so the binary carries every language and switches at runtime by locale.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize)]
pub struct Lang {
    pub keys: BTreeMap<String, String>,
}

include!(concat!(env!("GEN_DIR"), "/langs_generated.rs"));

/// All loaded languages, keyed by locale tag (e.g. `"en-US"`).
static LOADED: once_cell::sync::Lazy<BTreeMap<String, Lang>> =
    once_cell::sync::Lazy::new(|| {
        let mut m = BTreeMap::new();
        for (tag, bytes, _display) in LANGS {
            if let Ok(lang) = serde_json::from_slice::<Lang>(bytes) {
                m.insert(tag.to_string(), lang);
            }
        }
        m
    });

/// Look up a translation key for `locale`. Falls back to `"en-US"`, then returns the key itself.
pub fn t<'a>(locale: &str, key: &'a str) -> &'a str {
    let from_lang: Option<&'static str> = LOADED.get(locale)
        .and_then(|l| l.keys.get(key))
        .map(|s| s.as_str());
    if let Some(s) = from_lang {
        return s;
    }
    let from_en: Option<&'static str> = LOADED.get("en-US")
        .and_then(|l| l.keys.get(key))
        .map(|s| s.as_str());
    if let Some(s) = from_en {
        return s;
    }
    key
}

/// Look up a translation key with `{name}` placeholders replaced by `args`.
pub fn tr<'a>(locale: &str, key: &'a str, args: &[(&str, &str)]) -> String {
    let mut out = t(locale, key).to_string();
    for (name, val) in args {
        out = out.replace(&format!("{{{name}}}"), val);
    }
    out
}

/// Display name for a locale (e.g. `"English (US)"` for `"en-US"`).
pub fn display_name(locale: &str) -> &str {
    LANGS.iter().find(|(tag, _, _)| *tag == locale).map(|(_, _, name)| *name).unwrap_or(locale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn en_us_has_keys() {
        assert!(LOADED.contains_key("en-US"));
        assert_eq!(t("en-US", "app.title"), "ToDo-App");
    }

    #[test]
    fn unknown_key_returns_itself() {
        assert_eq!(t("en-US", "does.not.exist"), "does.not.exist");
    }

    #[test]
    fn placeholder_substitution() {
        assert_eq!(tr("en-US", "notification.deleted", &[("title", "Buy milk")]), "Deleted \"Buy milk\"");
    }
}
