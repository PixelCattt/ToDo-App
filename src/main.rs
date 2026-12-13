#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod art;
mod fx;
mod platform;
mod shell;

use shell::{Saver, Shared};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize};
use std::sync::{Arc, Mutex};
use todo_app::geometry::Layout;
use todo_app::model::State;
use todo_app::storage::{Loaded, Prefs, Store};

fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("ToDo-App")
}

fn main() {
    platform::set_dpi_aware();
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();

    // second launch: bring the running widget to the front and exit
    let instance = single_instance::SingleInstance::new("com.todo-app.widget").expect("instance lock");
    if !instance.is_single() {
        let h = platform::find_window();
        if h != 0 {
            platform::show(h);
        }
        return;
    }

    let dir = data_dir();
    let store = Store::new(&dir);
    store.log(&format!("start {} installed {}", env!("CARGO_PKG_VERSION"), exe));

    let mut prefs = Prefs::load(&store);
    let mut dirty = prefs.migrate_v2();
    // first launch turns "start with Windows" on; a moved install re-points it at this exe
    if prefs.autostart_on_launch(&exe) {
        prefs.set_autostart(true, &exe);
        if let Ok(a) = auto_launch::AutoLaunchBuilder::new().set_app_name("ToDo-App").set_app_path(&exe).build() {
            let _ = a.enable();
        }
        dirty = true;
    }
    if dirty {
        prefs.save(&store);
    }

    let (areas, primary) = platform::work_areas();
    let layout = Layout::create(areas, primary, prefs.bounds());

    // The widget retries a failed read a few times before giving up, and never saves over a file it
    // could not read.
    let mut loaded = store.load();
    for i in 0..6u64 {
        if !matches!(loaded, Loaded::Error) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500 * (i + 1)));
        loaded = store.load();
    }

    let clock = app::Clock::now();
    let saver = Saver::new(dir.clone());
    let state: Option<State> = match loaded {
        Loaded::Ok(s) => Some(s),
        Loaded::Empty => {
            let s = State::seed(&clock.today_iso(), clock.now_ms);
            saver.submit(s.clone());
            Some(s)
        }
        Loaded::Error => None,
    };

    let pinned = prefs.pinned();
    let b = layout.bounds;
    let shared = Arc::new(Shared {
        dir,
        saver,
        prefs: Mutex::new(prefs),
        layout: Mutex::new(layout),
        hwnd: AtomicIsize::new(0),
        move_pending: AtomicBool::new(false),
        exe,
    });

    let mut vp = eframe::egui::ViewportBuilder::default()
        .with_title(platform::WINDOW_TITLE)
        .with_inner_size([b.w as f32, b.h as f32])
        .with_position([b.x as f32, b.y as f32])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_maximize_button(false)
        .with_taskbar(false);
    if pinned {
        vp = vp.with_always_on_top();
    }
    if let Some(icon) = app::window_icon() {
        vp = vp.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport: vp, ..Default::default() };
    let sh = shared.clone();
    let result = eframe::run_native(platform::WINDOW_TITLE, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, sh, state)))));
    shared.saver.flush();
    drop(instance);
    if let Err(e) = result {
        store.log(&format!("fatal: {e}"));
    }
}
