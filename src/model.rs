//! The data model stored in `todo.json`.
//!
//! Unknown fields are kept (`extra`) so a file written by a newer or older build round-trips.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

pub type Extra = Map<String, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    /// Field absent or unrecognised on disk. `State::normalize` replaces it.
    #[default]
    Missing,
    Todo,
    Progress,
    Done,
}

impl Status {
    pub fn as_str(self) -> Option<&'static str> {
        match self {
            Status::Missing => None,
            Status::Todo => Some("todo"),
            Status::Progress => Some("progress"),
            Status::Done => Some("done"),
        }
    }
    pub fn label(self, locale: &str) -> &'static str {
        match self {
            Status::Progress => crate::lang::t(locale, "status.progress"),
            Status::Done => crate::lang::t(locale, "status.done"),
            _ => crate::lang::t(locale, "status.todo"),
        }
    }
    fn is_missing(&self) -> bool {
        matches!(self, Status::Missing)
    }
}

impl Serialize for Status {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.as_str() {
            Some(v) => s.serialize_str(v),
            None => s.serialize_none(),
        }
    }
}

impl<'de> Deserialize<'de> for Status {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        Ok(match v.as_str() {
            Some("todo") => Status::Todo,
            Some("progress") => Status::Progress,
            Some("done") => Status::Done,
            _ => Status::Missing,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    High,
    Medium,
    Low,
    None,
}

impl Priority {
    pub const ALL: [Priority; 4] = [Priority::High, Priority::Medium, Priority::Low, Priority::None];
    pub fn parse(s: &str) -> Option<Priority> {
        match s {
            "high" => Some(Priority::High),
            "medium" => Some(Priority::Medium),
            "low" => Some(Priority::Low),
            "none" => Some(Priority::None),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Priority::High => "high",
            Priority::Medium => "medium",
            Priority::Low => "low",
            Priority::None => "none",
        }
    }
    pub fn label(self, locale: &str) -> &'static str {
        match self {
            Priority::High => crate::lang::t(locale, "priority.high"),
            Priority::Medium => crate::lang::t(locale, "priority.medium"),
            Priority::Low => crate::lang::t(locale, "priority.low"),
            Priority::None => crate::lang::t(locale, "priority.none"),
        }
    }
    pub fn color(self) -> [u8; 3] {
        match self {
            Priority::High => [0xD4, 0x57, 0x7A],
            Priority::Medium => [0xC2, 0x7C, 0x1E],
            Priority::Low => [0x3E, 0x7B, 0xD6],
            Priority::None => [0xC9, 0xC6, 0xBE],
        }
    }
    pub fn rank(self) -> u8 {
        match self {
            Priority::High => 0,
            Priority::Medium => 1,
            Priority::Low => 2,
            Priority::None => 3,
        }
    }
}

/// `doneAt` is `null` when the app cleared it and absent on tasks that never had it. The two are
/// different on disk, so it is `Option<Option<i64>>`.
mod double_option {
    use super::*;
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<i64>>, D::Error> {
        let v = Value::deserialize(d)?;
        Ok(Some(match v {
            Value::Null => None,
            Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
            _ => None,
        }))
    }
    pub fn serialize<S: Serializer>(v: &Option<Option<i64>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(Some(n)) => s.serialize_i64(*n),
            _ => s.serialize_none(),
        }
    }
}

fn lenient_i64<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        _ => 0,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Subtask {
    pub id: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub done: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    #[serde(rename = "catId")]
    pub cat_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    #[serde(default, skip_serializing_if = "Status::is_missing")]
    pub status: Status,
    #[serde(default)]
    pub done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub subtasks: Vec<Subtask>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(rename = "createdAt", default, deserialize_with = "lenient_i64")]
    pub created_at: i64,
    #[serde(rename = "doneAt", default, with = "double_option", skip_serializing_if = "Option::is_none")]
    pub done_at: Option<Option<i64>>,
    #[serde(rename = "modifiedAt", default, deserialize_with = "lenient_i64")]
    pub modified_at: i64,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Task {
    pub fn priority(&self) -> Priority {
        self.priority.as_deref().and_then(Priority::parse).unwrap_or(Priority::None)
    }
    pub fn time(&self) -> &str {
        self.time.as_deref().unwrap_or("")
    }
    pub fn date(&self) -> &str {
        self.date.as_deref().unwrap_or("")
    }
    pub fn desc(&self) -> &str {
        self.desc.as_deref().unwrap_or("")
    }
    pub fn notes(&self) -> &str {
        self.notes.as_deref().unwrap_or("")
    }
    pub fn done_at(&self) -> i64 {
        self.done_at.flatten().unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<i64>,
    #[serde(rename = "activeCat", default, skip_serializing_if = "String::is_empty")]
    pub active_cat: String,
    pub categories: Vec<Category>,
    pub tasks: Vec<Task>,
    #[serde(rename = "showDone", default, skip_serializing_if = "Option::is_none")]
    pub show_done: Option<bool>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizeError {
    /// A file with no categories is treated as unreadable and is never overwritten.
    NoCategories,
}

impl State {
    /// Normalize freshly loaded data.
    pub fn normalize(&mut self) -> Result<(), NormalizeError> {
        if !self.categories.iter().any(|c| c.id == self.active_cat) {
            match self.categories.first() {
                Some(c) => self.active_cat = c.id.clone(),
                None => return Err(NormalizeError::NoCategories),
            }
        }
        for c in &mut self.categories {
            c.icon = match c.icon.as_str() {
                "work" | "suitcase" | "💼" => "suitcase",
                "personal" | "person" | "🏠" => "person",
                "study" | "books" | "📚" => "books",
                "home" | "house" | "🏡" => "house",
                "health" | "💪" => "health",
                "creative" | "light-bulb" | "🎨" => "light-bulb",
                "shopping" | "bag" | "🛒" => "bag",
                "travel" | "paper-plane" | "✈️" | "✈" => "paper-plane",
                "ideas" | "sparkles" | "💡" => "sparkles",
                "goals" | "target" | "🎯" => "target",
                "nature" | "plant" | "🌱" => "plant",
                "finance" | "💰" => "finance",
                "mind" | "brain" | "🧘" => "brain",
                "fun" | "controller" | "🎮" => "controller",
                "food" | "hamburger" | "🍳" => "hamburger",
                "favorite" | "heart" | "❤️" | "❤" => "heart",
                "pet" | "cat" | "🐾" => "pet",
                "notes" | "📝" => "notes",
                _ => "notes",
            }.into();
        }
        for t in &mut self.tasks {
            if t.status == Status::Missing {
                t.status = if t.done { Status::Done } else { Status::Todo };
            }
            t.done = t.status == Status::Done;
        }
        Ok(())
    }

    pub fn to_pretty_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("state serialises")
    }
}
