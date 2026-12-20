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
    let locale = "en-US";
    let date_fmt = {
        let mn = platform::month_names();
        let amn = platform::abbreviated_month_names();
        let wn = platform::weekday_names();
        let awn = platform::abbreviated_weekday_names();
        let ad = platform::am_designator();
        let pd = platform::pm_designator();
        let ts = platform::time_separator();
        let sdf = platform::short_date_format();
        let tf = platform::time_format();
        let month_first = {
            let m = sdf.find('M').unwrap_or(usize::MAX);
            let d = sdf.find('d').unwrap_or(usize::MAX);
            m < d
        };
        // English fallbacks in case the OS locale APIs return empty strings
        const ENGLISH_MONTH_NAMES: [&str; 12] = [
            "January", "February", "March", "April", "May", "June",
            "July", "August", "September", "October", "November", "December",
        ];
        const ENGLISH_ABBREV_MONTH_NAMES: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun",
            "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        const ENGLISH_WEEKDAY_NAMES: [&str; 7] = [
            "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
        ];
        const ENGLISH_ABBREV_WEEKDAY_NAMES: [&str; 7] = [
            "Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat",
        ];
        let mut mn_arr: [&'static str; 12] = [""; 12];
        let mut amn_arr: [&'static str; 12] = [""; 12];
        let mut wn_arr: [&'static str; 7] = [""; 7];
        let mut awn_arr: [&'static str; 7] = [""; 7];
        for i in 0..12 {
            mn_arr[i] = &*Box::leak(if mn[i].is_empty() { ENGLISH_MONTH_NAMES[i].to_string() } else { mn[i].clone() }.into_boxed_str());
            amn_arr[i] = &*Box::leak(if amn[i].is_empty() { ENGLISH_ABBREV_MONTH_NAMES[i].to_string() } else { amn[i].clone() }.into_boxed_str());
        }
        for i in 0..7 {
            wn_arr[i] = &*Box::leak(if wn[i].is_empty() { ENGLISH_WEEKDAY_NAMES[i].to_string() } else { wn[i].clone() }.into_boxed_str());
            awn_arr[i] = &*Box::leak(if awn[i].is_empty() { ENGLISH_ABBREV_WEEKDAY_NAMES[i].to_string() } else { awn[i].clone() }.into_boxed_str());
        }
        todo_app::format::SystemDateFmt {
            month_names: mn_arr,
            abbreviated_month_names: amn_arr,
            weekday_names: wn_arr,
            abbreviated_weekday_names: awn_arr,
            am_designator: &*Box::leak(ad.clone().into_boxed_str()),
            pm_designator: &*Box::leak(pd.clone().into_boxed_str()),
            time_separator: &*Box::leak(ts.clone().into_boxed_str()),
            short_date_format: &*Box::leak(sdf.clone().into_boxed_str()),
            time_format: &*Box::leak(tf.clone().into_boxed_str()),
            date_is_month_first: month_first,
        }
    };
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
            let s = State::seed(&clock.today_iso(), clock.now_ms, &locale);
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
    let result = eframe::run_native(platform::WINDOW_TITLE, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, sh, state, &locale, date_fmt)))));
    shared.saver.flush();
    drop(instance);
    if let Err(e) = result {
        store.log(&format!("fatal: {e}"));
    }
}
