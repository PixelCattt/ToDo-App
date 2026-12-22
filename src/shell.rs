//! State shared between the UI and the tray / hotkey handlers, plus the background saver.

use crate::platform;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use todo_app::geometry::Layout;
use todo_app::model::State;
use todo_app::storage::{Prefs, Store};

const DEBOUNCE: Duration = Duration::from_millis(250);

#[derive(Default)]
struct Slot {
    pending: Option<State>,
    deadline: Option<Instant>,
    busy: bool,
    flush: bool,
}

/// Debounced writer on its own thread, so saving never waits for a repaint (the window may be
/// hidden in the tray) and quitting can always flush.
#[derive(Clone)]
pub struct Saver {
    inner: Arc<(Mutex<Slot>, Condvar)>,
}

impl Saver {
    pub fn new(dir: PathBuf) -> Saver {
        let inner = Arc::new((Mutex::new(Slot::default()), Condvar::new()));
        let worker = inner.clone();
        std::thread::spawn(move || {
            let store = Store::new(dir);
            let (m, cv) = &*worker;
            let mut g = m.lock().unwrap();
            loop {
                while g.pending.is_none() {
                    g = cv.wait(g).unwrap();
                }
                while !g.flush {
                    let Some(deadline) = g.deadline else { break };
                    let now = Instant::now();
                    if now >= deadline {
                        break;
                    }
                    g = cv.wait_timeout(g, deadline - now).unwrap().0;
                }
                let Some(state) = g.pending.take() else { continue };
                g.deadline = None;
                g.busy = true;
                drop(g);
                store.save(&state);
                g = m.lock().unwrap();
                g.busy = false;
                cv.notify_all();
            }
        });
        Saver { inner }
    }

    pub fn submit(&self, s: State) {
        let (m, cv) = &*self.inner;
        let mut g = m.lock().unwrap();
        g.pending = Some(s);
        g.deadline.get_or_insert(Instant::now() + DEBOUNCE);
        cv.notify_all();
    }

    /// Write anything pending now and wait for it.
    pub fn flush(&self) {
        let (m, cv) = &*self.inner;
        let mut g = m.lock().unwrap();
        g.flush = true;
        cv.notify_all();
        while g.pending.is_some() || g.busy {
            g = cv.wait(g).unwrap();
        }
        g.flush = false;
    }
}

pub struct Shared {
    pub dir: PathBuf,
    pub saver: Saver,
    pub prefs: Mutex<Prefs>,
    pub layout: Mutex<Layout>,
    pub hwnd: AtomicIsize,
    /// Set when something other than the UI moved the window (tray "Reset position").
    pub move_pending: AtomicBool,
    pub exe: String,
}

impl Shared {
    pub fn hwnd(&self) -> isize {
        let h = self.hwnd.load(Ordering::Relaxed);
        if h != 0 {
            return h;
        }
        let h = platform::find_window();
        self.hwnd.store(h, Ordering::Relaxed);
        h
    }

    pub fn save_prefs(&self) {
        self.prefs.lock().unwrap().save(&Store::new(&self.dir));
    }

    pub fn show(&self) {
        platform::show(self.hwnd());
    }
    pub fn hide(&self) {
        platform::hide(self.hwnd());
    }
    pub fn toggle_show(&self) {
        let h = self.hwnd();
        if platform::is_visible(h) {
            platform::hide(h);
        } else {
            platform::show(h);
        }
    }

    pub fn pinned(&self) -> bool {
        self.prefs.lock().unwrap().pinned()
    }
    pub fn set_pinned(&self, on: bool) {
        self.prefs.lock().unwrap().set_pinned(on);
        self.save_prefs();
        platform::set_topmost(self.hwnd(), on);
    }

    pub fn dark_mode(&self) -> bool {
        self.prefs.lock().unwrap().dark_mode()
    }

    pub fn set_dark_mode(&self, on: bool) {
        self.prefs.lock().unwrap().set_dark_mode(on);
        self.save_prefs();
    }

    pub fn autostart(&self) -> bool {
        autostart_handle(&self.exe).and_then(|a| a.is_enabled().ok()).unwrap_or(false)
    }
    pub fn set_autostart(&self, on: bool) -> bool {
        if let Some(a) = autostart_handle(&self.exe) {
            let _ = if on { a.enable() } else { a.disable() };
        }
        self.prefs.lock().unwrap().set_autostart(on, &self.exe);
        self.save_prefs();
        self.autostart()
    }

    pub fn reset_position(&self) {
        let pos = self.layout.lock().unwrap().reset_position();
        self.prefs.lock().unwrap().set_bounds(pos.0, pos.1);
        self.save_prefs();
        self.move_pending.store(true, Ordering::Relaxed);
    }

    pub fn quit(&self) -> ! {
        self.saver.flush();
        std::process::exit(0)
    }
}

fn autostart_handle(exe: &str) -> Option<auto_launch::AutoLaunch> {
    auto_launch::AutoLaunchBuilder::new().set_app_name("ToDo-App").set_app_path(exe).build().ok()
}
