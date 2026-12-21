//! State operations. Each returns what its Undo toast needs, and none of them touches the clock:
//! callers pass `now_ms` and `today`.

use crate::js::js_trim;
use crate::lang::t as lang_t;
use crate::model::*;
use crate::quick_add::parse_quick_add;
use std::cell::Cell;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

pub const ICONS: [&str; 18] = [
    "suitcase", "person", "books", "house", "health", "light-bulb", "bag", "paper-plane",
    "sparkles", "target", "plant", "finance", "brain", "controller", "hamburger", "heart", "pet", "notes",
];

pub fn normalize_icon(value: &str) -> &str {
    match value {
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
    }
}

thread_local! { static COUNTER: Cell<u64> = const { Cell::new(0) }; }

/// Eight base-36 characters.
pub fn uid() -> String {
    let n = COUNTER.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    let mut h = RandomState::new().build_hasher();
    h.write_u64(n);
    let mut v = h.finish();
    let mut out = String::with_capacity(8);
    for _ in 0..8 {
        out.push(char::from_digit((v % 36) as u32, 36).unwrap());
        v /= 36;
    }
    out
}

pub struct Deleted<T> {
    pub index: usize,
    pub item: T,
}

pub struct DeletedCategory {
    pub index: usize,
    pub category: Category,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub done: usize,
    pub total: usize,
    pub pct: u32,
    pub all_done: bool,
    pub open_everywhere: usize,
}

impl State {
    pub fn seed(today: &str, now_ms: i64, locale: &str) -> State {
        let c: Vec<Category> = [(lang_t(locale, "category.work"), "suitcase"), (lang_t(locale, "category.personal"), "person"), (lang_t(locale, "category.study"), "books"), (lang_t(locale, "category.home"), "house")]
            .iter()
            .map(|(n, i)| Category { id: uid(), name: n.to_string(), icon: (*i).into(), extra: Extra::new() })
            .collect();
        let t = |cat: usize, title: &str, time: &str, done: bool| Task {
            id: uid(),
            cat_id: c[cat].id.clone(),
            title: title.into(),
            time: Some(time.into()),
            status: Status::Missing,
            done,
            date: Some(today.into()),
            desc: Some(String::new()),
            priority: Some("none".into()),
            tags: vec![],
            subtasks: vec![],
            notes: Some(String::new()),
            created_at: now_ms,
            done_at: None,
            modified_at: 0,
            extra: Extra::new(),
        };
        let sub = |text: &str, done: bool| Subtask { id: uid(), text: text.into(), done, extra: Extra::new() };
        let mut proposal = t(0, "Finish project proposal", "11:00", false);
        proposal.desc = Some("Finalize the proposal. Include timeline, scope and pricing details.".into());
        proposal.priority = Some("high".into());
        proposal.tags = vec![lang_t(locale, "tag.work").into(), lang_t(locale, "tag.proposal").into()];
        proposal.subtasks = vec![
            sub("Outline key points", true),
            sub("Add timeline and milestones", true),
            sub("Include pricing details", false),
            sub("Proofread and polish", false),
        ];
        proposal.notes = Some("Keep it concise and focus on business value. ✨".into());
        let mut call_mom = t(1, "Call mom", "18:00", false);
        call_mom.priority = Some("medium".into());
        let mut s = State {
            version: Some(1),
            active_cat: c[0].id.clone(),
            tasks: vec![
                t(0, "Reply to client emails", "09:00", true),
                proposal,
                t(0, "Team sync meeting", "13:00", true),
                t(0, "Update roadmap", "15:00", false),
                call_mom,
                t(2, "Read one chapter", "", false),
                t(3, "Water the plants 🌿", "08:00", false),
            ],
            categories: c,
            show_done: None,
            extra: Extra::new(),
        };
        s.normalize().expect("seed has categories");
        s
    }

    pub fn category(&self, id: &str) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }
    pub fn task_mut(&mut self, id: &str) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }
    pub fn active_tasks(&self) -> Vec<&Task> {
        self.tasks.iter().filter(|t| t.cat_id == self.active_cat).collect()
    }
    pub fn open_in(&self, cat_id: &str) -> usize {
        self.tasks.iter().filter(|t| t.cat_id == cat_id && !t.done).count()
    }

    pub fn stats(&self) -> Stats {
        let list = self.active_tasks();
        let done = list.iter().filter(|t| t.done).count();
        Stats {
            done,
            total: list.len(),
            pct: crate::format::percent(done, list.len()),
            all_done: !list.is_empty() && done == list.len(),
            open_everywhere: self.tasks.iter().filter(|t| !t.done).count(),
        }
    }

    // ----- tasks -----

    pub fn add_task(&mut self, text: &str, now_ms: i64, tz_offset_min: i64) -> String {
        let p = parse_quick_add(text, now_ms, tz_offset_min);
        let t = Task {
            id: uid(),
            cat_id: self.active_cat.clone(),
            title: p.title,
            time: if p.time.is_empty() { None } else { Some(p.time) },
            status: Status::Todo,
            done: false,
            date: p.date,
            desc: Some(String::new()),
            priority: Some(p.priority.into()),
            tags: p.labels,
            subtasks: vec![],
            notes: Some(String::new()),
            created_at: now_ms,
            done_at: None,
            modified_at: 0,
            extra: Extra::new(),
        };
        let id = t.id.clone();
        self.tasks.push(t);
        id
    }

    pub fn set_status(&mut self, id: &str, s: Status, now_ms: i64) {
        if let Some(t) = self.task_mut(id) {
            if t.status == s {
                return;
            }
            t.status = s;
            t.done = s == Status::Done;
            t.done_at = Some(if t.done { Some(now_ms) } else { None });
            t.modified_at = now_ms;
        }
    }

    pub fn toggle_task(&mut self, id: &str, now_ms: i64) {
        if let Some(t) = self.task(id) {
            let next = if t.status == Status::Done { Status::Todo } else { Status::Done };
            self.set_status(id, next, now_ms);
        }
    }

    pub fn delete_task(&mut self, id: &str) -> Option<Deleted<Task>> {
        let index = self.tasks.iter().position(|t| t.id == id)?;
        Some(Deleted { index, item: self.tasks.remove(index) })
    }

    pub fn restore_task(&mut self, d: Deleted<Task>) {
        let at = d.index.min(self.tasks.len());
        self.tasks.insert(at, d.item);
    }

    pub fn duplicate_task(&mut self, id: &str, now_ms: i64) -> Option<String> {
        let idx = self.tasks.iter().position(|t| t.id == id)?;
        let mut copy = self.tasks[idx].clone();
        copy.id = uid();
        copy.title = format!("{} (copy)", copy.title);
        copy.status = Status::Todo;
        copy.done = false;
        copy.done_at = Some(None);
        copy.created_at = now_ms;
        copy.modified_at = 0;
        for s in &mut copy.subtasks {
            s.id = uid();
        }
        let new_id = copy.id.clone();
        self.tasks.insert(idx + 1, copy);
        Some(new_id)
    }

    pub fn move_task(&mut self, id: &str, cat_id: &str) {
        if let Some(t) = self.task_mut(id) {
            t.cat_id = cat_id.into();
        }
    }

    pub fn set_priority(&mut self, id: &str, p: Priority, now_ms: i64) {
        if let Some(t) = self.task_mut(id) {
            if t.priority.as_deref() != Some(p.as_str()) {
                t.priority = Some(p.as_str().into());
                t.modified_at = now_ms;
            }
        }
    }

    pub fn add_tag(&mut self, id: &str, raw: &str) {
        let v = js_trim(raw).replace(',', "");
        if js_trim(raw).is_empty() {
            return;
        }
        if let Some(t) = self.task_mut(id) {
            if !t.tags.iter().any(|x| x.to_lowercase() == v.to_lowercase()) {
                t.tags.push(v);
            }
        }
    }

    pub fn add_subtask(&mut self, id: &str, raw: &str) {
        let v = js_trim(raw);
        if v.is_empty() {
            return;
        }
        if let Some(t) = self.task_mut(id) {
            t.subtasks.push(Subtask { id: uid(), text: v.into(), done: false, extra: Extra::new() });
        }
    }

    pub fn clear_completed(&mut self) -> Option<Vec<Task>> {
        let active = self.active_cat.clone();
        let n = self.tasks.iter().filter(|t| t.cat_id == active && t.done).count();
        if n == 0 {
            return None;
        }
        let before = self.tasks.clone();
        self.tasks.retain(|t| !(t.cat_id == active && t.done));
        Some(before)
    }

    // ----- lists -----

    pub fn select_cat(&mut self, id: &str) {
        self.active_cat = id.into();
    }

    pub fn add_cat(&mut self) -> String {
        let c = Category {
            id: uid(),
            name: "New list".into(),
            icon: ICONS[(self.categories.len() + 4) % ICONS.len()].into(),
            extra: Extra::new(),
        };
        let id = c.id.clone();
        self.categories.push(c);
        self.active_cat = id.clone();
        id
    }

    pub fn rename_cat(&mut self, id: &str, name: &str) {
        let v = js_trim(name);
        if v.is_empty() {
            return;
        }
        if let Some(c) = self.categories.iter_mut().find(|c| c.id == id) {
            c.name = v.into();
        }
    }

    pub fn set_cat_icon(&mut self, id: &str, icon: &str) {
        if let Some(c) = self.categories.iter_mut().find(|c| c.id == id) {
            c.icon = icon.into();
        }
    }

    pub fn move_cat(&mut self, id: &str, to_index: isize) {
        let Some(from) = self.categories.iter().position(|c| c.id == id) else { return };
        let to = to_index.clamp(0, self.categories.len() as isize - 1) as usize;
        if from == to {
            return;
        }
        let c = self.categories.remove(from);
        self.categories.insert(to, c);
    }

    /// Where a dragged tab lands when dropped on `target` (before or after its midpoint).
    pub fn drop_index(&self, dragged: &str, target: &str, after: bool) -> isize {
        let without: Vec<&Category> = self.categories.iter().filter(|c| c.id != dragged).collect();
        let at = without.iter().position(|c| c.id == target).map_or(-1, |i| i as isize);
        at + isize::from(after)
    }

    pub fn delete_cat(&mut self, id: &str) -> Option<DeletedCategory> {
        if self.categories.len() <= 1 {
            return None;
        }
        let index = self.categories.iter().position(|c| c.id == id)?;
        let category = self.categories.remove(index);
        let tasks: Vec<Task> = self.tasks.iter().filter(|t| t.cat_id == id).cloned().collect();
        self.tasks.retain(|t| t.cat_id != id);
        if self.active_cat == id {
            self.active_cat = self.categories[index.saturating_sub(1)].id.clone();
        }
        Some(DeletedCategory { index, category, tasks })
    }

    pub fn restore_cat(&mut self, d: DeletedCategory) {
        let at = d.index.min(self.categories.len());
        self.active_cat = d.category.id.clone();
        self.categories.insert(at, d.category);
        self.tasks.extend(d.tasks);
    }
}
