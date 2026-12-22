//! Persistence: `todo.json`, `window.json`, rolling and daily backups, and `app.log`.
//!
//! Every file operation is retried with backoff (antivirus and
//! indexing can briefly lock files after sign-in), writes go through a `.tmp` file and a rename,
//! a rename that stays blocked falls back to writing in place, and a data file that exists but
//! cannot be read is never replaced by a fresh one.

use crate::civil::{iso_timestamp, utc_day};
use crate::model::State;
use serde_json::{Map, Value};
use std::cell::Cell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const DATA: &str = "todo.json";
const LOG_ROTATE_BYTES: u64 = 256 * 1024;

pub enum Loaded {
    /// No data file exists yet (first run).
    Empty,
    Ok(State),
    /// A file exists but nothing readable was found. The caller must not save over it.
    Error,
}

pub struct Store {
    dir: PathBuf,
    /// Base of the retry backoff, 120 ms in the app. Tests use 0.
    retry_base_ms: u64,
    backed_up: Cell<bool>,
    now_ms: Box<dyn Fn() -> i64>,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Store {
        Store::with(dir, 120, Box::new(system_now_ms))
    }

    pub fn with(dir: impl Into<PathBuf>, retry_base_ms: u64, now_ms: Box<dyn Fn() -> i64>) -> Store {
        Store { dir: dir.into(), retry_base_ms, backed_up: Cell::new(false), now_ms }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    pub fn log(&self, msg: &str) {
        let line = format!("[{}] {}\n", iso_timestamp((self.now_ms)()), msg);
        let _ = (|| -> io::Result<()> {
            fs::create_dir_all(&self.dir)?;
            let f = self.file("app.log");
            if f.exists() && fs::metadata(&f)?.len() > LOG_ROTATE_BYTES {
                fs::rename(&f, self.file("app.log.old"))?;
            }
            use io::Write;
            fs::OpenOptions::new().create(true).append(true).open(f)?.write_all(line.as_bytes())
        })();
    }

    fn retry<T>(&self, label: &str, tries: u32, mut f: impl FnMut() -> io::Result<T>) -> io::Result<T> {
        let mut i = 1;
        loop {
            match f() {
                Ok(v) => return Ok(v),
                Err(e) => {
                    if i >= tries {
                        self.log(&format!("{label} FAILED: {e}"));
                        return Err(e);
                    }
                    std::thread::sleep(Duration::from_millis(self.retry_base_ms * u64::from(i)));
                    i += 1;
                }
            }
        }
    }

    fn write_file_safe(&self, file: &Path, text: &str) -> io::Result<()> {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        let tmp = with_suffix(file, ".tmp");
        fs::create_dir_all(&self.dir)?;
        self.retry(&format!("write tmp {name}"), 8, || fs::write(&tmp, text))?;
        if self.retry(&format!("rename {name}"), 5, || fs::rename(&tmp, file)).is_err() {
            // rename blocked (file locked): fall back to writing in place
            self.retry(&format!("direct write {name}"), 8, || fs::write(file, text))?;
            let _ = fs::remove_file(&tmp);
        }
        Ok(())
    }

    pub fn read_json_value(&self, name: &str) -> Option<Value> {
        let text = fs::read_to_string(self.file(name)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn write_json_value(&self, name: &str, v: &Value) -> io::Result<()> {
        self.write_file_safe(&self.file(name), &serde_json::to_string_pretty(v).unwrap())
    }

    /// Load the tasks. Never pretends the file is missing when it merely failed to read.
    pub fn load(&self) -> Loaded {
        let file = self.file(DATA);
        let candidates = [file.clone(), with_suffix(&file, ".tmp"), self.file("todo.bak.json")];
        if !candidates.iter().any(|f| f.exists()) {
            self.log("load: no data yet (first run)");
            return Loaded::Empty;
        }
        for f in &candidates {
            if !f.exists() {
                continue;
            }
            let label = format!("read {}", f.file_name().unwrap().to_string_lossy());
            let parsed = self.retry(&label, 6, || {
                let text = fs::read_to_string(f)?;
                serde_json::from_str::<Value>(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
            });
            let Ok(raw) = parsed else { continue };
            // Accept only an object with `categories` and `tasks` arrays.
            let shaped = raw.get("categories").is_some_and(Value::is_array) && raw.get("tasks").is_some_and(Value::is_array);
            if !shaped {
                continue;
            }
            let Ok(mut state) = serde_json::from_value::<State>(raw.clone()) else { continue };
            if state.normalize().is_err() {
                continue;
            }
            if *f != file {
                self.log(&format!("load: recovered from {}", f.file_name().unwrap().to_string_lossy()));
            }
            self.backup_once(&raw);
            return Loaded::Ok(state);
        }
        self.log("load: data file exists but could not be read");
        Loaded::Error
    }

    /// One rolling backup per app start, plus one per UTC day kept for a week.
    fn backup_once(&self, raw: &Value) {
        if self.backed_up.replace(true) {
            return;
        }
        let r = (|| -> io::Result<()> {
            let text = serde_json::to_string_pretty(raw).unwrap();
            self.write_file_safe(&self.file("todo.bak.json"), &text)?;
            let dir = self.file("backups");
            fs::create_dir_all(&dir)?;
            let day = utc_day((self.now_ms)());
            fs::write(dir.join(format!("todo-{day}.json")), &text)?;
            let mut names: Vec<String> = fs::read_dir(&dir)?
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| n.starts_with("todo-"))
                .collect();
            names.sort();
            let keep_from = names.len().saturating_sub(7);
            for n in &names[..keep_from] {
                fs::remove_file(dir.join(n))?;
            }
            Ok(())
        })();
        if let Err(e) = r {
            self.log(&format!("backup failed: {e}"));
        }
    }

    pub fn save(&self, state: &State) -> bool {
        self.write_file_safe(&self.file(DATA), &state.to_pretty_json()).is_ok()
    }
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

pub fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------- window.json

/// `window.json`, kept as a loose object so unknown keys survive and truthiness checks
/// (`!prefs.v2`, `prefs.autoStart !== false`) stay literal.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prefs(pub Map<String, Value>);

impl Prefs {
    pub fn load(store: &Store) -> Prefs {
        match store.read_json_value("window.json") {
            Some(Value::Object(m)) => Prefs(m),
            _ => Prefs::default(),
        }
    }

    pub fn save(&self, store: &Store) {
        let _ = store.write_json_value("window.json", &Value::Object(self.0.clone()));
    }

    fn truthy(&self, k: &str) -> bool {
        match self.0.get(k) {
            None | Some(Value::Null) | Some(Value::Bool(false)) => false,
            Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
            Some(Value::String(s)) => !s.is_empty(),
            _ => true,
        }
    }

    pub fn pinned(&self) -> bool {
        self.truthy("pinned")
    }

    pub fn set_pinned(&mut self, on: bool) {
        self.0.insert("pinned".into(), Value::Bool(on));
    }

    pub fn dark_mode(&self) -> bool {
        self.truthy("dark_mode")
    }

    pub fn set_dark_mode(&mut self, on: bool) {
        self.0.insert("dark_mode".into(), Value::Bool(on));
    }

    /// v2: widgets sit behind other apps by default (the pin opts back into always-on-top).
    /// Returns true when the file needs saving.
    pub fn migrate_v2(&mut self) -> bool {
        if self.truthy("v2") {
            return false;
        }
        self.set_pinned(false);
        self.0.insert("v2".into(), Value::Bool(true));
        true
    }

    pub fn bounds(&self) -> Option<(i32, i32)> {
        let b = self.0.get("bounds")?;
        let n = |k: &str| b.get(k).and_then(Value::as_f64).map(|f| f as i32);
        Some((n("x")?, n("y")?))
    }

    pub fn set_bounds(&mut self, x: i32, y: i32) {
        let mut m = Map::new();
        m.insert("x".into(), x.into());
        m.insert("y".into(), y.into());
        self.0.insert("bounds".into(), Value::Object(m));
    }

    pub fn set_autostart(&mut self, on: bool, exe: &str) {
        self.0.insert("autoStart".into(), Value::Bool(on));
        self.0.insert("autoStartExe".into(), Value::String(exe.into()));
    }

    /// Whether start-up should be (re)enabled at launch.
    /// First launch turns it on; a moved install re-points it at the current exe.
    pub fn autostart_on_launch(&mut self, current_exe: &str) -> bool {
        if !self.truthy("autoStartInit") {
            self.0.insert("autoStartInit".into(), Value::Bool(true));
            return true;
        }
        let user_turned_off = self.0.get("autoStart") == Some(&Value::Bool(false));
        let stored_exe = self.0.get("autoStartExe").and_then(Value::as_str);
        !user_turned_off && stored_exe != Some(current_exe)
    }
}
