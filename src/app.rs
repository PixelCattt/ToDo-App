//! The widget UI (egui). Behaviour comes from `todo_app`; this file only draws and routes input.

use crate::platform;
use crate::shell::Shared;
use eframe::egui::{self, Align2, Color32, FontId, Key, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use todo_app::civil::{Date, MONTHS_LONG};
use todo_app::format::*;
use todo_app::geometry::{Side, COLLAPSED_W, EXPANDED_W, MINI_H};
use todo_app::model::*;
use todo_app::ops::{Deleted, DeletedCategory, ICONS, normalize_icon};
use todo_app::scenes::{ALL_DONE_LINES, SCENES};
use todo_app::sort::{sort_active, sort_done};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

// ------------------------------------------------------------------ palette (from styles.css)
const BG: Color32 = Color32::from_rgb(0xFB, 0xFA, 0xF7);
const PANEL: Color32 = Color32::WHITE;
const LINE: Color32 = Color32::from_rgb(0xEE, 0xEB, 0xE4);
const HOVER: Color32 = Color32::from_rgb(0xF4, 0xF2, 0xED);
const INK: Color32 = Color32::from_rgb(0x37, 0x35, 0x2F);
const INK2: Color32 = Color32::from_rgb(0x5F, 0x5E, 0x5A);
const MUTED: Color32 = Color32::from_rgb(0xA0, 0x9E, 0x98);
const GREEN: Color32 = Color32::from_rgb(0x5D, 0xA2, 0x71);
const GREEN_SOFT: Color32 = Color32::from_rgb(0xE6, 0xF2, 0xE8);
const SEL: Color32 = Color32::from_rgb(0xEA, 0xF1, 0xFC);
const ACCENT: Color32 = Color32::from_rgb(0x3E, 0x7B, 0xD6);
const PINK: Color32 = Color32::from_rgb(0xD4, 0x57, 0x7A);

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
fn hex(s: &str) -> Color32 {
    let v = u32::from_str_radix(&s[1..], 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
fn status_colors(s: Status) -> (Color32, Color32, Color32) {
    // (background, text, dot)
    match s {
        Status::Progress => (hex("#E5EEFB"), hex("#2F6BC0"), hex("#3E7BD6")),
        Status::Done => (hex("#E4F1E7"), hex("#3F8454"), hex("#5DA271")),
        _ => (hex("#F0EEEA"), hex("#6F6D67"), hex("#B3B0A8")),
    }
}

fn priority_colors(p: Priority) -> (Color32, Color32) {
    match p {
        Priority::High => (hex("#FBEAEA"), hex("#D45A5A")),
        Priority::Medium => (hex("#FFF4D6"), hex("#B07A00")),
        Priority::Low => (hex("#EAF3FB"), hex("#4A86C5")),
        Priority::None => (HOVER, MUTED),
    }
}

fn menu_header(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).color(MUTED).size(11.0));
}

fn menu_item(ui: &mut egui::Ui, _icon: &str, label: &str, selected: bool, danger: bool, enabled: bool) -> bool {
    let col = if !enabled { MUTED } else if danger { PINK } else { INK };
    let text = if selected { format!("✓  {label}") } else { format!("   {label}") };
    let resp = ui.add_enabled(enabled, egui::Button::new(RichText::new(text).color(col).size(13.0)).frame(false).min_size(Vec2::new(ui.available_width().max(140.0), 24.0)));
    resp.clicked()
}

// ------------------------------------------------------------------ clock
#[derive(Clone, Copy)]
pub struct Clock {
    pub now_ms: i64,
    pub date: Date,
    pub hour: u32,
    pub tz_offset_min: i64,
}

impl Clock {
    pub fn now() -> Clock {
        use chrono::{Datelike, Local, Timelike};
        let n = Local::now();
        Clock {
            now_ms: n.timestamp_millis(),
            date: Date { y: n.year(), m: n.month(), d: n.day() },
            hour: n.hour(),
            tz_offset_min: -i64::from(n.offset().local_minus_utc()) / 60,
        }
    }
    pub fn today_iso(&self) -> String {
        self.date.iso()
    }
}

fn svg_rgba(svg_bytes: &[u8], size: u32) -> Option<(u32, u32, Vec<u8>)> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(svg_bytes, &opt).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let ts = resvg::tiny_skia::Transform::from_scale(size as f32 / tree.size().width(), size as f32 / tree.size().height());
    resvg::render(&tree, ts, &mut pixmap.as_mut());
    Some((size, size, pixmap.take()))
}

pub fn window_icon() -> Option<egui::IconData> {
    let (w, h, rgba) = svg_rgba(include_bytes!("../assets/app.svg"), 256)?;
    Some(egui::IconData { width: w, height: h, rgba })
}

fn tray_icon_image() -> Option<tray_icon::Icon> {
    let (w, h, rgba) = svg_rgba(include_bytes!("../assets/app.svg"), 32)?;
    tray_icon::Icon::from_rgba(rgba, w, h).ok()
}

fn icon_svg(name: &str) -> &'static [u8] {
    match name {
        "work" => include_bytes!("../assets/icons/work.svg"),
        "personal" => include_bytes!("../assets/icons/personal.svg"),
        "study" => include_bytes!("../assets/icons/study.svg"),
        "home" => include_bytes!("../assets/icons/home.svg"),
        "health" => include_bytes!("../assets/icons/health.svg"),
        "creative" => include_bytes!("../assets/icons/creative.svg"),
        "shopping" => include_bytes!("../assets/icons/shopping.svg"),
        "travel" => include_bytes!("../assets/icons/travel.svg"),
        "ideas" => include_bytes!("../assets/icons/ideas.svg"),
        "goals" => include_bytes!("../assets/icons/goals.svg"),
        "nature" => include_bytes!("../assets/icons/nature.svg"),
        "finance" => include_bytes!("../assets/icons/finance.svg"),
        "mind" => include_bytes!("../assets/icons/mind.svg"),
        "fun" => include_bytes!("../assets/icons/fun.svg"),
        "food" => include_bytes!("../assets/icons/food.svg"),
        "favorite" => include_bytes!("../assets/icons/favorite.svg"),
        "pet" => include_bytes!("../assets/icons/pet.svg"),
        "notes" => include_bytes!("../assets/icons/notes.svg"),
        "morning" => include_bytes!("../assets/icons/morning.svg"),
        "afternoon" => include_bytes!("../assets/icons/afternoon.svg"),
        "evening" => include_bytes!("../assets/icons/evening.svg"),
        "sparkle" => include_bytes!("../assets/icons/sparkle.svg"),
        "check" => include_bytes!("../assets/icons/check.svg"),
        "empty" => include_bytes!("../assets/icons/empty.svg"),
        "pin-ui" => include_bytes!("../assets/icons/pin-ui.svg"),
        "auto" => include_bytes!("../assets/icons/auto.svg"),
        "clear" => include_bytes!("../assets/icons/clear.svg"),
        "folder" => include_bytes!("../assets/icons/folder.svg"),
        "tip-time" => include_bytes!("../assets/icons/tip-time.svg"),
        "tip-priority" => include_bytes!("../assets/icons/tip-priority.svg"),
        "quit" => include_bytes!("../assets/icons/quit.svg"),
        "rename" => include_bytes!("../assets/icons/rename.svg"),
        "move-left" => include_bytes!("../assets/icons/move-left.svg"),
        "move-right" => include_bytes!("../assets/icons/move-right.svg"),
        "delete" => include_bytes!("../assets/icons/delete.svg"),
        "details" => include_bytes!("../assets/icons/details.svg"),
        _ => include_bytes!("../assets/icons/notes.svg"),
    }
}

fn icon_texture(ctx: &egui::Context, name: &str, size: u32) -> Option<egui::TextureHandle> {
    let key = format!("icon:{name}:{size}");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(egui::Id::new(&key))) {
        return Some(t);
    }
    let (w, h, rgba) = svg_rgba(icon_svg(name), size)?;
    let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    let tex = ctx.load_texture(&key, img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(key), tex.clone()));
    Some(tex)
}

fn paint_icon(ui: &mut egui::Ui, rect: Rect, name: &str) {
    let size = (rect.width().max(rect.height()).round() as u32).clamp(8, 256);
    if let Some(tex) = icon_texture(ui.ctx(), name, size) {
        ui.painter().image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
}

fn icon_button(ui: &mut egui::Ui, name: &str, tip: &str, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    if on || resp.hovered() {
        ui.painter().rect_filled(rect, Rounding::same(8.0), if on { GREEN_SOFT } else { HOVER });
    }
    let pad = 5.0;
    paint_icon(ui, rect.shrink(pad), name);
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ------------------------------------------------------------------ UI state
enum Undo {
    Task(Deleted<Task>),
    Cat(DeletedCategory),
    Tasks(Vec<Task>),
}

struct Toast {
    text: String,
    until: Instant,
    undo: Option<Undo>,
}

#[derive(Clone, PartialEq)]
enum Popup {
    Settings,
    Cat(String),
    Task(String),
    Status(String),
    Priority(String),
    Date(String, Date),
    Time(String),
}

enum Act {
    Toggle(String),
    SetStatus(String, Status),
    Delete(String),
    Duplicate(String),
    MoveTo(String, String),
    SetPriority(String, Priority),
    Open(String),
    CloseDetail,
    ToggleShowDone,
    SelectCat(String),
    AddCat,
    CatIcon(String, String),
    MoveCat(String, isize),
    DeleteCat(String),
    ClearCompleted,
    AddTask(String),
    Mini,
    Pin,
    Hide,
    Quit,
    AutoStart,
    OpenData,
    UndoLast,
    SetDate(String, String),
    SetTime(String, String),
}

struct Ui {
    open_id: Option<String>,
    mini: bool,
    add_input: String,
    focus_add: bool,
    rename: Option<(String, String)>,
    popup: Option<(Popup, Pos2)>,
    toast: Option<Toast>,
    scene_offset: usize,
    tag_input: String,
    sub_input: String,
    drag_cat: Option<String>,
    acts: Vec<Act>,
    clock: Clock,
    ignore_frames: u8,
    moving_since: Option<Instant>,
}

pub struct App {
    sh: Arc<Shared>,
    state: Option<State>,
    u: Ui,
    tray_pin: Option<CheckMenuItem>,
    tray_auto: Option<CheckMenuItem>,
    _tray: Option<TrayIcon>,
    _hotkeys: Option<GlobalHotKeyManager>,
}

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // Windows system fonts for emoji and CJK; the bundled font does not carry them.
    let candidates = [
        ("segoe-ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("segoe-emoji", r"C:\Windows\Fonts\seguiemj.ttf"),
        ("segoe-symbols", r"C:\Windows\Fonts\seguisym.ttf"),
        ("yahei", r"C:\Windows\Fonts\msyh.ttc"),
        ("yugothic", r"C:\Windows\Fonts\YuGothR.ttc"),
        ("malgun", r"C:\Windows\Fonts\malgun.ttf"),
    ];
    for (name, path) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(name.to_string(), egui::FontData::from_owned(bytes));
            let fam = fonts.families.entry(egui::FontFamily::Proportional).or_default();
            if name == "segoe-ui" {
                fam.insert(0, name.to_string());
            } else {
                fam.push(name.to_string());
            }
        }
    }
    ctx.set_fonts(fonts);
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, sh: Arc<Shared>, state: Option<State>) -> App {
        load_fonts(&cc.egui_ctx);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::light();
        style.visuals.override_text_color = Some(INK);
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
        style.visuals.window_rounding = Rounding::same(12.0);
        style.spacing.item_spacing = Vec2::new(6.0, 6.0);
        style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.5));
        style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.5));
        cc.egui_ctx.set_style(style);

        // tray + hotkey; their handlers run on this (the UI) thread's message loop, so they work
        // while the window is hidden
        let ctx = cc.egui_ctx.clone();
        let (mut tray, mut tray_pin, mut tray_auto) = (None, None, None);
        let menu = Menu::new();
        let show = MenuItem::new("Show ToDo-App", true, None);
        let hide = MenuItem::new("Hide", true, None);
        let auto = CheckMenuItem::new("Start with Windows", true, sh.autostart(), None);
        let pin = CheckMenuItem::new("Always on top", true, sh.pinned(), None);
        let reset = MenuItem::new("Reset position", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let _ = menu.append_items(&[&show, &hide, &PredefinedMenuItem::separator(), &auto, &pin, &reset, &PredefinedMenuItem::separator(), &quit]);
        let (show_id, hide_id, auto_id, pin_id, reset_id, quit_id) = (show.id().clone(), hide.id().clone(), auto.id().clone(), pin.id().clone(), reset.id().clone(), quit.id().clone());
        if let Some(icon) = tray_icon_image() {
            tray = TrayIconBuilder::new().with_tooltip("ToDo-App").with_icon(icon).with_menu(Box::new(menu)).with_menu_on_left_click(false).build().ok();
        }
        tray_pin.replace(pin);
        tray_auto.replace(auto);

        let s = sh.clone();
        let c = ctx.clone();
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            if e.id == show_id {
                s.show();
            } else if e.id == hide_id {
                s.hide();
            } else if e.id == auto_id {
                s.set_autostart(!s.autostart());
            } else if e.id == pin_id {
                s.set_pinned(!s.pinned());
            } else if e.id == reset_id {
                s.reset_position();
            } else if e.id == quit_id {
                s.quit();
            }
            c.request_repaint();
        }));
        let s = sh.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                s.toggle_show();
            }
        }));

        let hotkeys = GlobalHotKeyManager::new().ok();
        if let Some(m) = &hotkeys {
            let _ = m.register(HotKey::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyT));
        }
        let s = sh.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed {
                s.toggle_show();
            }
        }));

        App {
            sh,
            state,
            u: Ui {
                open_id: None,
                mini: false,
                add_input: String::new(),
                focus_add: false,
                rename: None,
                popup: None,
                toast: None,
                scene_offset: 0,
                tag_input: String::new(),
                sub_input: String::new(),
                drag_cat: None,
                acts: vec![],
                clock: Clock::now(),
                ignore_frames: 0,
                moving_since: None,
            },
            tray_pin,
            tray_auto,
            _tray: tray,
            _hotkeys: hotkeys,
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.sh.saver.flush();
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.sh.hide();
        }
        self.u.clock = Clock::now();
        if self.sh.move_pending.swap(false, Ordering::Relaxed) {
            self.u.apply_bounds(ctx, &self.sh);
        }
        self.u.track_drag(ctx, &self.sh);
        if let Some(p) = &self.tray_pin {
            if p.is_checked() != self.sh.pinned() {
                p.set_checked(self.sh.pinned());
            }
        }
        if let Some(a) = &self.tray_auto {
            let _ = a;
        }

        let before = self.state.clone();
        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            self.u.draw(ui, ctx, &self.sh, self.state.as_mut());
        });
        self.u.apply_acts(ctx, &self.sh, &mut self.state);
        if self.state != before {
            if let Some(s) = &self.state {
                self.sh.saver.submit(s.clone());
            }
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

// ------------------------------------------------------------------ behaviour glue
impl Ui {
    fn toast(&mut self, text: impl Into<String>, undo: Option<Undo>) {
        self.toast = Some(Toast { text: text.into(), until: Instant::now() + Duration::from_millis(if undo.is_some() { 5000 } else { 2600 }), undo });
    }

    fn apply_bounds(&mut self, ctx: &egui::Context, sh: &Shared) {
        let b = sh.layout.lock().unwrap().bounds;
        self.ignore_frames = 4;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(b.w as f32, b.h as f32)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(b.x as f32, b.y as f32)));
    }

    /// The OS moves the window while the user drags the header. Notice it, keep the layout in sync
    /// and remember the position once the drag settles.
    fn track_drag(&mut self, ctx: &egui::Context, sh: &Shared) {
        if self.ignore_frames > 0 {
            self.ignore_frames -= 1;
            return;
        }
        let Some(r) = ctx.input(|i| i.viewport().outer_rect) else { return };
        let (x, y) = (r.min.x.round() as i32, r.min.y.round() as i32);
        let mut l = sh.layout.lock().unwrap();
        if (l.bounds.x, l.bounds.y) != (x, y) {
            l.bounds.x = x;
            l.bounds.y = y;
            self.moving_since = Some(Instant::now());
        } else if self.moving_since.is_some_and(|t| t.elapsed() > Duration::from_millis(400)) {
            self.moving_since = None;
            let (cx, cy) = l.dragged_to(x, y);
            drop(l);
            sh.prefs.lock().unwrap().set_bounds(cx, cy);
            sh.save_prefs();
        }
    }

    fn open_detail(&mut self, ctx: &egui::Context, sh: &Shared, id: &str) {
        if self.open_id.is_none() {
            sh.layout.lock().unwrap().set_expanded(true);
            self.apply_bounds(ctx, sh);
        }
        self.open_id = Some(id.to_string());
        self.tag_input.clear();
        self.sub_input.clear();
    }

    fn close_detail(&mut self, ctx: &egui::Context, sh: &Shared) {
        if self.open_id.take().is_some() {
            sh.layout.lock().unwrap().set_expanded(false);
            self.apply_bounds(ctx, sh);
        }
    }

    fn apply_acts(&mut self, ctx: &egui::Context, sh: &Shared, state: &mut Option<State>) {
        let acts = std::mem::take(&mut self.acts);
        let now = self.clock.now_ms;
        for a in acts {
            // window / app level
            match &a {
                Act::Mini => {
                    if !self.mini {
                        self.close_detail(ctx, sh);
                    }
                    self.mini = !self.mini;
                    sh.layout.lock().unwrap().set_mini(self.mini);
                    self.apply_bounds(ctx, sh);
                    continue;
                }
                Act::Pin => {
                    let on = !sh.pinned();
                    sh.set_pinned(on);
                    self.toast(if on { "📌 Pinned — stays above other apps" } else { "Unpinned — other apps can cover it" }, None);
                    continue;
                }
                Act::Hide => {
                    sh.hide();
                    continue;
                }
                Act::Quit => sh.quit(),
                Act::AutoStart => {
                    let v = sh.set_autostart(!sh.autostart());
                    self.toast(if v { "ToDo-App will open when you start your laptop" } else { "Won’t open at startup" }, None);
                    continue;
                }
                Act::OpenData => {
                    platform::open_folder(&sh.dir);
                    continue;
                }
                Act::CloseDetail => {
                    self.close_detail(ctx, sh);
                    continue;
                }
                Act::Open(id) => {
                    if self.open_id.as_deref() == Some(id) {
                        self.close_detail(ctx, sh);
                    } else {
                        self.open_detail(ctx, sh, id);
                    }
                    continue;
                }
                _ => {}
            }
            let Some(s) = state.as_mut() else { continue };
            let today = self.clock.today_iso();
            match a {
                Act::Toggle(id) => s.toggle_task(&id, now),
                Act::SetStatus(id, st) => s.set_status(&id, st, now),
                Act::Delete(id) => {
                    if let Some(d) = s.delete_task(&id) {
                        if self.open_id.as_deref() == Some(&id) {
                            self.close_detail(ctx, sh);
                        }
                        self.toast("Task deleted", Some(Undo::Task(d)));
                    }
                }
                Act::Duplicate(id) => {
                    if let Some(new_id) = s.duplicate_task(&id, now) {
                        self.open_detail(ctx, sh, &new_id);
                        self.toast("Duplicated", None);
                    }
                }
                Act::MoveTo(id, cat) => {
                    s.move_task(&id, &cat);
                    let name = s.category(&cat).map(|c| c.name.clone()).unwrap_or_default();
                    self.toast(format!("Moved to {name}"), None);
                    if self.open_id.as_deref() == Some(&id) {
                        self.close_detail(ctx, sh);
                    }
                }
                Act::SetPriority(id, p) => s.set_priority(&id, p),
                Act::ToggleShowDone => s.show_done = Some(!s.show_done.unwrap_or(false)),
                Act::SelectCat(id) => {
                    s.select_cat(&id);
                    self.close_detail(ctx, sh);
                }
                Act::AddCat => {
                    let id = s.add_cat();
                    self.rename = Some((id, "New list".into()));
                }
                Act::CatIcon(id, icon) => s.set_cat_icon(&id, &icon),
                Act::MoveCat(id, to) => s.move_cat(&id, to),
                Act::DeleteCat(id) => match s.delete_cat(&id) {
                    Some(d) => {
                        self.close_detail(ctx, sh);
                        self.toast(format!("Deleted “{}”", d.category.name), Some(Undo::Cat(d)));
                    }
                    None => self.toast("You need at least one list", None),
                },
                Act::ClearCompleted => match s.clear_completed() {
                    Some(before) => {
                        let n = before.len() - s.tasks.len();
                        if self.open_id.as_ref().is_some_and(|o| s.task(o).is_none()) {
                            self.close_detail(ctx, sh);
                        }
                        self.toast(format!("Cleared {n} completed"), Some(Undo::Tasks(before)));
                    }
                    None => self.toast("Nothing to clear ✨", None),
                },
                Act::AddTask(text) => {
                    s.add_task(&text, &today, now);
                }
                Act::SetDate(id, d) => {
                    if let Some(t) = s.task_mut(&id) {
                        t.date = Some(d);
                    }
                }
                Act::SetTime(id, tm) => {
                    if let Some(t) = s.task_mut(&id) {
                        t.time = Some(tm);
                    }
                }
                Act::UndoLast => {
                    if let Some(Toast { undo: Some(u), .. }) = self.toast.take() {
                        match u {
                            Undo::Task(d) => s.restore_task(d),
                            Undo::Cat(d) => s.restore_cat(d),
                            Undo::Tasks(t) => s.tasks = t,
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

// ------------------------------------------------------------------ drawing
fn pill(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32, dot: Option<Color32>) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(11.5), fg);
    let w = galley.size().x + 18.0 + if dot.is_some() { 12.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
    ui.painter().rect_filled(rect, Rounding::same(11.0), bg);
    let mut x = rect.left() + 9.0;
    if let Some(d) = dot {
        ui.painter().circle_filled(Pos2::new(x + 3.0, rect.center().y), 3.0, d);
        x += 12.0;
    }
    ui.painter().galley(Pos2::new(x, rect.center().y - galley.size().y / 2.0), galley, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}



impl Ui {
    fn draw(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, sh: &Shared, state: Option<&mut State>) {
        let full = ui.max_rect();
        let (expanded, side) = {
            let l = sh.layout.lock().unwrap();
            (l.expanded, l.side)
        };
        let card_w = if expanded { (EXPANDED_W - 22) as f32 } else { (COLLAPSED_W - 20) as f32 };
        let card_h = if self.mini { (MINI_H - 20) as f32 } else { full.height() - 20.0 };
        let card = Rect::from_min_size(full.min + Vec2::new(10.0, 10.0), Vec2::new(card_w, card_h));
        // soft shadow, then the card
        for (i, a) in [10u8, 8, 6, 4].iter().enumerate() {
            ui.painter().rect_filled(card.expand(2.0 + i as f32 * 2.0).translate(Vec2::new(0.0, 3.0)), Rounding::same(18.0 + i as f32 * 2.0), Color32::from_black_alpha(*a));
        }
        ui.painter().rect_filled(card, Rounding::same(18.0), BG);
        ui.painter().rect_stroke(card, Rounding::same(18.0), Stroke::new(1.0_f32, Color32::from_black_alpha(15)));

        let list_x = if expanded && side == Side::Left { card.right() - 380.0 } else { card.left() };
        let list_rect = Rect::from_min_size(Pos2::new(list_x, card.top()), Vec2::new(380.0, card.height()));
        let detail_rect = if side == Side::Left {
            Rect::from_min_size(card.min, Vec2::new(card.width() - 380.0, card.height()))
        } else {
            Rect::from_min_size(Pos2::new(card.left() + 380.0, card.top()), Vec2::new(card.width() - 380.0, card.height()))
        };

        // keyboard
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.popup.is_some() {
                self.popup = None;
            } else if self.open_id.is_some() {
                self.acts.push(Act::CloseDetail);
            }
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::N)) {
            self.focus_add = true;
        }

        let child = |ui: &mut egui::Ui, r: Rect| ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
        let mut col = child(ui, list_rect.shrink2(Vec2::new(14.0, 0.0)));
        let open_left = state.as_ref().map(|s| s.stats().open_everywhere);
        self.header(&mut col, ctx, sh, open_left);
        if let Some(state) = state {
            if !self.mini {
                if expanded {
                    if let Some(id) = self.open_id.clone() {
                        let mut dcol = child(ui, detail_rect.shrink2(Vec2::new(16.0, 14.0)));
                        self.detail(&mut dcol, state, &id);
                        // thin divider
                        let x = if side == Side::Left { detail_rect.right() } else { detail_rect.left() };
                        ui.painter().line_segment([Pos2::new(x, card.top() + 12.0), Pos2::new(x, card.bottom() - 12.0)], Stroke::new(1.0_f32, LINE));
                    }
                }
                self.tabs(&mut col, state);
                self.list(&mut col, ctx, state);
            }
            self.popup_impl(ctx, state, Some(sh));
        } else if !self.mini {
            col.add_space(60.0);
            col.vertical_centered(|ui| {
                ui.label(RichText::new("🫣").size(36.0));
                ui.label("Couldn't open your tasks.");
                ui.label(RichText::new("They're safe — restart the app to try again.").color(MUTED));
            });
        }
        self.toast_ui(ctx, card);
    }

    fn header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, sh: &Shared, open_left: Option<usize>) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::click_and_drag());
        let p = ui.painter();
                // brand mark + name
        p.circle_filled(Pos2::new(rect.left() + 10.0, rect.center().y), 5.0, GREEN);
        let brand = p.text(Pos2::new(rect.left() + 22.0, rect.center().y), Align2::LEFT_CENTER, "ToDo-App", FontId::proportional(15.0), INK);
        if self.mini {
            if let Some(n) = open_left {
                let txt = if n > 0 { format!("· {n} left") } else { "· all done".to_string() };
                p.text(Pos2::new(brand.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, txt, FontId::proportional(12.5), MUTED);
            }
        }
        // grip
        let gx = rect.center().x - 8.0;
        for r in 0..2 {
            for c in 0..3 {
                p.circle_filled(Pos2::new(gx + c as f32 * 8.0, rect.center().y - 4.0 + r as f32 * 8.0), 1.4, Color32::from_rgb(0xD8, 0xD5, 0xCD));
            }
        }
        if resp.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if resp.double_clicked() {
            self.acts.push(Act::Mini);
        }
                let labels = ["quit", "details", "pin-ui", "folder"]; // hide, mini/expand, pin, settings
        let tips = [
            "Hide (Alt+Shift+T to bring back)",
            if self.mini { "Expand" } else { "Collapse" },
            if sh.pinned() { "Unpin (stop keeping on top)" } else { "Keep on top" },
            "Settings",
        ];
        let ons = [false, self.mini, sh.pinned(), false];
        let mut x = rect.right() - 4.0;
        for i in 0..4 {
            x -= 28.0;
            let r = Rect::from_min_size(Pos2::new(x, rect.center().y - 14.0), Vec2::splat(28.0));
            let resp = ui.put(r, |ui: &mut egui::Ui| icon_button(ui, labels[i], tips[i], ons[i]));
            if resp.clicked() {
                match i {
                    0 => self.acts.push(Act::Hide),
                    1 => self.acts.push(Act::Mini),
                    2 => self.acts.push(Act::Pin),
                    3 => self.popup = Some((Popup::Settings, resp.rect.left_bottom())),
                    _ => {}
                }
            }
        }
    }
}

// ---- tabs, list, footer
impl Ui {
    fn tabs(&mut self, ui: &mut egui::Ui, state: &mut State) {
        let mut rects: Vec<(String, Rect)> = vec![];
        egui::ScrollArea::horizontal().id_salt("tabs").max_height(40.0).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                for c in state.categories.clone() {
                    let active = c.id == state.active_cat;
                    if self.rename.as_ref().is_some_and(|(id, _)| *id == c.id) {
                        let (id, mut name) = self.rename.take().unwrap();
                        let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(100.0).char_limit(24));
                        r.request_focus();
                        let esc = ui.input(|i| i.key_pressed(Key::Escape));
                        if r.lost_focus() && !esc {
                            state.rename_cat(&id, &name);
                        } else if !r.lost_focus() && !esc {
                            self.rename = Some((id, name));
                        }
                        continue;
                    }
                    let open = state.open_in(&c.id);
                    let suffix = if open > 0 { format!("  {open}") } else { String::new() };
                    let label = format!("{}{}", c.name, suffix);
                    let galley = ui.painter().layout_no_wrap(label, FontId::proportional(13.0), if active { INK } else { INK2 });
                    let icon_w = 18.0;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + icon_w + 26.0, 30.0), Sense::click_and_drag());
                    if active || resp.hovered() {
                        ui.painter().rect_filled(rect, Rounding::same(9.0), if active { PANEL } else { HOVER });
                    }
                    if active {
                        ui.painter().rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0_f32, LINE));
                    }
                    let icon_id = normalize_icon(&c.icon);
                    paint_icon(ui, Rect::from_center_size(Pos2::new(rect.left() + 14.0, rect.center().y), Vec2::splat(16.0)), icon_id);
                    ui.painter().galley(Pos2::new(rect.left() + 10.0 + icon_w, rect.center().y - galley.size().y / 2.0), galley, INK);
                    rects.push((c.id.clone(), rect));
                    let resp = resp.on_hover_text("Drag to reorder · right-click for options");
                    if resp.double_clicked() {
                        self.rename = Some((c.id.clone(), c.name.clone()));
                    } else if resp.clicked() {
                        self.acts.push(Act::SelectCat(c.id.clone()));
                    }
                    if resp.secondary_clicked() {
                        self.popup = Some((Popup::Cat(c.id.clone()), rect.left_bottom()));
                    }
                    if resp.drag_started() {
                        self.drag_cat = Some(c.id.clone());
                    }
                }
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), Sense::click());
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "+", FontId::proportional(16.0), if resp.hovered() { INK } else { MUTED });
                if resp.on_hover_text("New category").clicked() {
                    self.acts.push(Act::AddCat);
                }
            });
        });
        if let Some(dragged) = self.drag_cat.clone() {
            if ui.input(|i| i.pointer.any_released()) {
                self.drag_cat = None;
                if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                    if let Some((target, r)) = rects.iter().find(|(_, r)| r.contains(p)) {
                        if *target != dragged {
                            let to = state.drop_index(&dragged, target, p.x > r.center().x);
                            self.acts.push(Act::MoveCat(dragged, to));
                        }
                    }
                }
            }
        }
    }

    fn list(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, state: &mut State) {
        let st = state.stats();
        let (greet, sun) = greeting(self.clock.hour);
        ui.add_space(4.0);
                ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            let icon = if sun { "morning" } else { "evening" };
            paint_icon(ui, r, icon);
            ui.vertical(|ui| {
                ui.label(RichText::new(greet).size(16.5).strong());
                ui.label(RichText::new(format!("{} of {} tasks completed", st.done, st.total)).color(MUTED).size(12.5));
            });
        });
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width() - 40.0, 8.0), Sense::hover());
            ui.painter().rect_filled(rect, Rounding::same(4.0), Color32::from_rgb(0xEC, 0xE9, 0xE1));
            let fill = Rect::from_min_size(rect.min, Vec2::new(rect.width() * st.pct as f32 / 100.0, rect.height()));
            ui.painter().rect_filled(fill, Rounding::same(4.0), GREEN);
            ui.label(RichText::new(format!("{}%", st.pct)).color(INK2).size(12.0));
        });
        ui.add_space(4.0);

        let reserved = 44.0 + 8.0 + 84.0 + 20.0;
        let h = (ui.available_height() - reserved).max(60.0);
        egui::ScrollArea::vertical().id_salt("tasks").max_height(h).min_scrolled_height(h).auto_shrink([false, false]).show(ui, |ui| {
            let list = state.active_tasks();
            if list.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("🌿").size(30.0));
                    ui.label(RichText::new("Nothing here yet — add your first task below").color(MUTED));
                });
                return;
            }
            for i in sort_active(&list) {
                self.row(ui, state, list[i]);
            }
            let done = sort_done(&list);
            if !done.is_empty() {
                ui.add_space(6.0);
                let show = state.show_done.unwrap_or(false);
                let resp = ui.add(egui::Label::new(RichText::new(format!("{} Completed · {}", if show { "▾" } else { "▸" }, done.len())).color(MUTED).size(12.5)).sense(Sense::click()));
                if resp.clicked() {
                    self.acts.push(Act::ToggleShowDone);
                }
                if show {
                    for i in done {
                        self.row(ui, state, list[i]);
                    }
                }
            }
        });

        // add form
        ui.add_space(6.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::hover());
        ui.painter().rect_filled(rect, Rounding::same(12.0), PANEL);
        ui.painter().rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0_f32, LINE));
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(12.0, 8.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        inner.label(RichText::new("+").color(MUTED).size(16.0));
        let r = inner.add(egui::TextEdit::singleline(&mut self.add_input).hint_text("Add a new task").frame(false).desired_width(rect.width() - 50.0).char_limit(200));
        if self.focus_add {
            r.request_focus();
            self.focus_add = false;
        }
        if r.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            let v = todo_app::js::js_trim(&self.add_input).to_string();
            if !v.is_empty() {
                self.acts.push(Act::AddTask(v));
                self.add_input.clear();
            }
            r.request_focus();
        }
        ui.add_space(8.0);
        self.footer(ui, st.all_done, st.open_everywhere);
    }

    fn row(&mut self, ui: &mut egui::Ui, state: &State, t: &Task) {
        let done = t.status == Status::Done;
        let selected = self.open_id.as_deref() == Some(&t.id);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), Sense::click());
        let p = ui.painter();
        if selected || resp.hovered() {
            p.rect_filled(rect, Rounding::same(11.0), if selected { SEL } else { HOVER });
        }
        // check
        let chk = Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.center().y), Vec2::splat(22.0));
        let chk_resp = ui.interact(chk, ui.id().with(("chk", &t.id)), Sense::click());
        let p = ui.painter();
        if done {
            p.circle_filled(chk.center(), 9.0, GREEN);
            p.text(chk.center(), Align2::CENTER_CENTER, "✓", FontId::proportional(12.0), Color32::WHITE);
        } else {
            p.circle_stroke(chk.center(), 9.0, Stroke::new(1.6_f32, if chk_resp.hovered() { GREEN } else { Color32::from_rgb(0xC9, 0xC6, 0xBE) }));
        }
        // title + meta
        let tx = rect.left() + 38.0;
        let title_col = if done { MUTED } else { INK };
        let galley = p.layout_no_wrap(t.title.clone(), FontId::proportional(14.0), title_col);
        let maxw = rect.width() - 38.0 - 112.0;
        let title_pos = Pos2::new(tx, rect.top() + 9.0);
        let clip = Rect::from_min_size(title_pos, Vec2::new(maxw, 20.0));
        p.with_clip_rect(clip).galley(title_pos, galley.clone(), title_col);
        if done {
            let w = galley.size().x.min(maxw);
            p.line_segment([Pos2::new(tx, title_pos.y + 9.0), Pos2::new(tx + w, title_pos.y + 9.0)], Stroke::new(1.0_f32, MUTED));
        }
        let mut meta = vec![];
        let pr = t.priority();
        if pr != Priority::None {
            meta.push(format!("● {}", pr.label()));
        }
        if !t.subtasks.is_empty() {
            meta.push(format!("✓ {}/{}", t.subtasks.iter().filter(|s| s.done).count(), t.subtasks.len()));
        }
        if !t.notes().is_empty() {
            meta.push("📝".into());
        }
        if !t.time().is_empty() {
            meta.push(fmt_time(t.time()));
        }
        if !t.date().is_empty() && t.date() != self.clock.today_iso() {
            meta.push(fmt_date(t.date(), self.clock.date));
        }
        let mut mx = tx;
        let m = ui.painter().with_clip_rect(Rect::from_min_size(Pos2::new(tx, rect.top() + 30.0), Vec2::new(maxw, 16.0)));
        for (i, part) in meta.iter().enumerate() {
            let c = if i == 0 && pr != Priority::None && part.starts_with('●') { rgb(pr.color()) } else { MUTED };
            let g = m.layout_no_wrap(part.clone(), FontId::proportional(11.5), c);
            let w = g.size().x;
            m.galley(Pos2::new(mx, rect.top() + 31.0), g, c);
            mx += w + 10.0;
        }
        for tag in t.tags.iter().take(2) {
            let (bg, fg) = tag_color(tag);
            let g = m.layout_no_wrap(tag.clone(), FontId::proportional(11.0), hex(fg));
            let w = g.size().x + 12.0;
            if mx + w < tx + maxw {
                m.rect_filled(Rect::from_min_size(Pos2::new(mx, rect.top() + 30.0), Vec2::new(w, 16.0)), Rounding::same(8.0), hex(bg));
                m.galley(Pos2::new(mx + 6.0, rect.top() + 31.0), g, hex(fg));
                mx += w + 5.0;
            }
        }
        // status pill
        let (bg, fg, dot) = status_colors(t.status);
        let galley = ui.painter().layout_no_wrap(t.status.label().to_string(), FontId::proportional(11.5), fg);
        let pw = galley.size().x + 30.0;
        let pill_r = Rect::from_min_size(Pos2::new(rect.right() - pw - 28.0, rect.center().y - 11.0), Vec2::new(pw, 22.0));
        let pill_resp = ui.interact(pill_r, ui.id().with(("pill", &t.id)), Sense::click());
        ui.painter().rect_filled(pill_r, Rounding::same(11.0), bg);
        ui.painter().circle_filled(Pos2::new(pill_r.left() + 11.0, pill_r.center().y), 3.0, dot);
        ui.painter().galley(Pos2::new(pill_r.left() + 20.0, pill_r.center().y - galley.size().y / 2.0), galley, fg);
        // delete
        let del = Rect::from_center_size(Pos2::new(rect.right() - 14.0, rect.center().y), Vec2::splat(20.0));
        let del_resp = ui.interact(del, ui.id().with(("del", &t.id)), Sense::click());
        if resp.hovered() || del_resp.hovered() {
            ui.painter().text(del.center(), Align2::CENTER_CENTER, "✕", FontId::proportional(12.0), if del_resp.hovered() { PINK } else { MUTED });
        }
        let _ = state;
        if chk_resp.clicked() {
            self.acts.push(Act::Toggle(t.id.clone()));
        } else if del_resp.clicked() {
            self.acts.push(Act::Delete(t.id.clone()));
        } else if pill_resp.clicked() {
            self.popup = Some((Popup::Status(t.id.clone()), pill_r.left_bottom()));
        } else if resp.clicked() {
            self.acts.push(Act::Open(t.id.clone()));
        }
        if resp.secondary_clicked() {
            self.popup = Some((Popup::Task(t.id.clone()), ui.input(|i| i.pointer.interact_pos()).unwrap_or(rect.center())));
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui, all_done: bool, open: usize) {
        let _ = open;
        let idx = scene_index(local_day(self.clock.now_ms, self.clock.tz_offset_min), self.scene_offset);
        let sc = &SCENES[idx];
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 84.0), Sense::click());
        {
            let p = ui.painter();
            p.rect_filled(rect, Rounding::same(14.0), if all_done { GREEN_SOFT } else { rgb(sc.bg.0) });
            p.rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0_f32, Color32::from_black_alpha(10)));
            // a small hand-drawn-ish scene: ground and accent
            let ground = Rect::from_min_max(Pos2::new(rect.left() + 14.0, rect.bottom() - 16.0), Pos2::new(rect.left() + 130.0, rect.bottom() - 12.0));
            p.rect_filled(ground, Rounding::same(2.0), rgb(sc.bg.1));
        }
        let mark_rect = Rect::from_center_size(Pos2::new(rect.left() + 72.0, rect.bottom() - 38.0), Vec2::splat(28.0));
        paint_icon(ui, mark_rect, sc.mark);
        let lines = if all_done { ALL_DONE_LINES } else { sc.lines };
        let c = if all_done { GREEN } else { rgb(sc.ink) };
        ui.painter().text(Pos2::new(rect.left() + 150.0, rect.center().y - 11.0), Align2::LEFT_CENTER, lines[0], FontId::proportional(15.0), c);
        ui.painter().text(Pos2::new(rect.left() + 150.0, rect.center().y + 11.0), Align2::LEFT_CENTER, lines[1], FontId::proportional(15.0), c);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.scene_offset += 1;
        }
    }
}

// ---- detail panel
fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(text).color(MUTED).size(12.0));
}

impl Ui {
    fn detail(&mut self, ui: &mut egui::Ui, state: &mut State, id: &str) {
        let today = self.clock.date;
        let (mut title, mut desc) = {
            let Some(t) = state.task(id) else { return; };
            (t.title.clone(), t.desc().to_string())
        };
        // title row
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut title).font(FontId::proportional(18.0)).frame(false).hint_text("Untitled").desired_width(ui.available_width() - 64.0).char_limit(200));
            if r.changed() {
                if let Some(t) = state.task_mut(id) { t.title = title.replace('\n', " "); }
            }
            let _ = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            if icon_button(ui, "details", "More", false).clicked() {
                self.popup = Some((Popup::Task(id.to_string()), ui.cursor().min + Vec2::new(0.0, 30.0)));
            }
            if icon_button(ui, "quit", "Close (Esc)", false).clicked() {
                self.acts.push(Act::CloseDetail);
            }
        });
        if ui.add(egui::TextEdit::multiline(&mut desc).hint_text("Add a description...").desired_rows(2).desired_width(f32::INFINITY).frame(false).char_limit(2000)).changed() {
            if let Some(t) = state.task_mut(id) { t.desc = Some(desc); }
        }

        ui.add_space(4.0);
        egui::ScrollArea::vertical().id_salt("detail").auto_shrink([false, false]).show(ui, |ui| {
            let prop = |ui: &mut egui::Ui, label: &str| {
                ui.add_sized([72.0, 24.0], egui::Label::new(RichText::new(label).color(MUTED).size(12.5)));
            };
            let (status, prio, date_s, time_s, tags, subtasks) = {
                let Some(t) = state.task(id) else { return; };
                (t.status, t.priority(), t.date().to_string(), t.time().to_string(), t.tags.clone(), t.subtasks.clone())
            };

            ui.horizontal(|ui| {
                prop(ui, "Status");
                let (bg, fg, dot) = status_colors(status);
                if pill(ui, status.label(), bg, fg, Some(dot)).clicked() {
                    self.popup = Some((Popup::Status(id.to_string()), ui.cursor().min));
                }
            });
            ui.horizontal(|ui| {
                prop(ui, "Priority");
                let (bg, fg) = priority_colors(prio);
                if pill(ui, prio.label(), bg, fg, None).clicked() {
                    self.popup = Some((Popup::Priority(id.to_string()), ui.cursor().min));
                }
            });
            ui.horizontal(|ui| {
                prop(ui, "Due date");
                let label = if date_s.is_empty() { "Set date".to_string() } else { fmt_date(&date_s, today) };
                if pill(ui, &label, HOVER, if date_s.is_empty() { MUTED } else { INK2 }, None).clicked() {
                    let view = Date::parse_iso(&date_s).unwrap_or(today);
                    self.popup = Some((Popup::Date(id.to_string(), Date { d: 1, ..view }), ui.cursor().min));
                }
            });
            ui.horizontal(|ui| {
                prop(ui, "Time");
                let label = if time_s.is_empty() { "Set time".to_string() } else { fmt_time(&time_s) };
                if pill(ui, &label, HOVER, if time_s.is_empty() { MUTED } else { INK2 }, None).clicked() {
                    self.popup = Some((Popup::Time(id.to_string()), ui.cursor().min));
                }
            });

            // tags
            let mut remove_tag: Option<usize> = None;
            let mut add_tag: Option<String> = None;
            ui.horizontal_wrapped(|ui| {
                prop(ui, "Tags");
                for (i, tag) in tags.iter().enumerate() {
                    let (bg, fg) = tag_color(tag);
                    let r = pill(ui, tag, hex(bg), hex(fg), None).on_hover_text("Click to remove");
                    if r.clicked() { remove_tag = Some(i); }
                }
                let r = ui.add(egui::TextEdit::singleline(&mut self.tag_input).hint_text("+ Add").desired_width(70.0).frame(false).char_limit(24));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                let comma = r.has_focus() && self.tag_input.ends_with(',');
                if (enter || comma) && !todo_app::js::js_trim(&self.tag_input).is_empty() {
                    add_tag = Some(std::mem::take(&mut self.tag_input));
                    r.request_focus();
                } else if r.has_focus() && self.tag_input.is_empty() && ui.input(|i| i.key_pressed(Key::Backspace)) && !tags.is_empty() {
                    remove_tag = Some(tags.len() - 1);
                }
            });
            if let Some(i) = remove_tag { if let Some(t) = state.task_mut(id) { if i < t.tags.len() { t.tags.remove(i); } } }
            if let Some(v) = add_tag { state.add_tag(id, &v); }

            // subtasks
            ui.add_space(8.0);
            let n_done = subtasks.iter().filter(|s| s.done).count();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Subtasks").strong().size(13.0));
                ui.label(RichText::new(format!("{} / {}", n_done, subtasks.len())).color(MUTED).size(12.0));
            });
            let mut toggle_sub: Option<usize> = None;
            let mut del: Option<usize> = None;
            let mut changed_text: Option<(usize, String)> = None;
            for (i, s) in subtasks.iter().enumerate() {
                ui.horizontal(|ui| {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    if s.done {
                        ui.painter().circle_filled(r.center(), 8.0, GREEN);
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, "✓", FontId::proportional(11.0), Color32::WHITE);
                    } else {
                        ui.painter().circle_stroke(r.center(), 8.0, Stroke::new(1.5_f32, Color32::from_rgb(0xC9, 0xC6, 0xBE)));
                    }
                    if resp.clicked() { toggle_sub = Some(i); }
                    let mut text = s.text.clone();
                    let col = if s.done { MUTED } else { INK };
                    if ui.add(egui::TextEdit::singleline(&mut text).text_color(col).frame(false).desired_width(ui.available_width() - 26.0)).changed() {
                        changed_text = Some((i, text));
                    }
                    if ui.add(egui::Label::new(RichText::new("×").color(MUTED).size(12.0)).sense(Sense::click())).clicked() { del = Some(i); }
                });
            }
            if let Some(i) = toggle_sub { if let Some(t) = state.task_mut(id) { if let Some(s)=t.subtasks.get_mut(i){ s.done = !s.done; } } }
            if let Some((i, txt)) = changed_text { if let Some(t) = state.task_mut(id) { if let Some(s)=t.subtasks.get_mut(i){ s.text = txt; } } }
            if let Some(i) = del { if let Some(t) = state.task_mut(id) { if i < t.subtasks.len() { t.subtasks.remove(i); } } }

            let mut add_sub: Option<String> = None;
            ui.horizontal(|ui| {
                ui.label(RichText::new("+").color(MUTED));
                let r = ui.add(egui::TextEdit::singleline(&mut self.sub_input).hint_text("Add a subtask").frame(false).desired_width(ui.available_width()).char_limit(200));
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    add_sub = Some(std::mem::take(&mut self.sub_input));
                    r.request_focus();
                }
            });
            if let Some(v) = add_sub { state.add_subtask(id, &v); }

            section_label(ui, "Notes");
            let mut notes = state.task(id).map(|t| t.notes().to_string()).unwrap_or_default();
            if ui.add(egui::TextEdit::multiline(&mut notes).hint_text("Write anything...").desired_rows(3).desired_width(f32::INFINITY).char_limit(5000)).changed() {
                if let Some(t) = state.task_mut(id) { t.notes = Some(notes); }
            }
        });
    }


    fn popup_impl(&mut self, ctx: &egui::Context, state: &mut State, _sh: Option<&Shared>) {
        let Some((popup, pos)) = self.popup.clone() else { return; };
        let mut close = false;
        let mut next: Option<(Popup, Pos2)> = None;
        let area = egui::Area::new(egui::Id::new("popup")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.set_min_width(170.0);
                match &popup {
                    Popup::Settings => {
                        if menu_item(ui, "", "Toggle always on top", false, false, true) { self.acts.push(Act::Pin); close = true; }
                        if menu_item(ui, "", "Toggle start with Windows", false, false, true) { self.acts.push(Act::AutoStart); close = true; }
                        if menu_item(ui, "", "Clear completed in this list", false, false, true) { self.acts.push(Act::ClearCompleted); close = true; }
                        if menu_item(ui, "", "Open data & backups folder", false, false, true) { self.acts.push(Act::OpenData); close = true; }
                        ui.separator();
                        if menu_item(ui, "", "Quit app", false, true, true) { self.acts.push(Act::Quit); close = true; }
                    }
                    Popup::Cat(id) => {
                        let first = state.categories.first().is_some_and(|c| c.id == *id);
                        let last = state.categories.last().is_some_and(|c| c.id == *id);
                        let idx = state.categories.iter().position(|c| c.id == *id).unwrap_or(0) as isize;
                        if menu_item(ui, "", "Rename", false, false, true) {
                            let name = state.category(id).map(|c| c.name.clone()).unwrap_or_default();
                            self.rename = Some((id.clone(), name)); close = true;
                        }
                        if menu_item(ui, "", "Move left", false, false, !first) { self.acts.push(Act::MoveCat(id.clone(), idx - 1)); close = true; }
                        if menu_item(ui, "", "Move right", false, false, !last) { self.acts.push(Act::MoveCat(id.clone(), idx + 1)); close = true; }
                        menu_header(ui, "Icon");
                        ui.horizontal_wrapped(|ui| {
                            ui.set_max_width(190.0);
                            for name in ICONS {
                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                                if resp.hovered() { ui.painter().rect_filled(r, Rounding::same(6.0), HOVER); }
                                paint_icon(ui, r.shrink(3.0), name);
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    self.acts.push(Act::CatIcon(id.clone(), (*name).to_string()));
                                    close = true;
                                }
                            }
                        });
                        ui.separator();
                        if menu_item(ui, "", "Delete list", false, true, state.categories.len() > 1) { self.acts.push(Act::DeleteCat(id.clone())); close = true; }
                    }
                    Popup::Task(id) => {
                        let Some(t) = state.task(id) else { return; };
                        if menu_item(ui, "", "Open details", false, false, true) { self.acts.push(Act::Open(id.clone())); close = true; }
                        menu_header(ui, "Status");
                        for st in [Status::Todo, Status::Progress, Status::Done] {
                            if menu_item(ui, "", st.label(), t.status == st, false, true) { self.acts.push(Act::SetStatus(id.clone(), st)); close = true; }
                        }
                        menu_header(ui, "Priority");
                        for p in Priority::ALL {
                            if menu_item(ui, "", p.label(), t.priority() == p, false, true) { self.acts.push(Act::SetPriority(id.clone(), p)); close = true; }
                        }
                        ui.separator();
                        if menu_item(ui, "", "Duplicate", false, false, true) { self.acts.push(Act::Duplicate(id.clone())); close = true; }
                        let others: Vec<_> = state.categories.iter().filter(|c| c.id != t.cat_id).cloned().collect();
                        if !others.is_empty() {
                            menu_header(ui, "Move to");
                            for c in others {
                                if menu_item(ui, "", &c.name, false, false, true) { self.acts.push(Act::MoveTo(id.clone(), c.id.clone())); close = true; }
                            }
                        }
                        ui.separator();
                        if menu_item(ui, "", "Delete", false, true, true) { self.acts.push(Act::Delete(id.clone())); close = true; }
                    }
                    Popup::Status(id) => {
                        let cur = state.task(id).map(|t| t.status).unwrap_or(Status::Todo);
                        for st in [Status::Todo, Status::Progress, Status::Done] {
                            if menu_item(ui, "", st.label(), cur == st, false, true) { self.acts.push(Act::SetStatus(id.clone(), st)); close = true; }
                        }
                    }
                    Popup::Priority(id) => {
                        let cur = state.task(id).map(|t| t.priority()).unwrap_or(Priority::None);
                        for p in Priority::ALL {
                            if menu_item(ui, "", p.label(), cur == p, false, true) { self.acts.push(Act::SetPriority(id.clone(), p)); close = true; }
                        }
                    }
                    Popup::Date(id, view) => {
                        let today = self.clock.date;
                        let cur = state.task(id).and_then(|t| Date::parse_iso(t.date()));
                        ui.horizontal(|ui| {
                            for (label, offset) in [("Today", 0), ("Tomorrow", 1), ("Next week", 7)] {
                                if ui.button(label).clicked() { self.acts.push(Act::SetDate(id.clone(), today.add_days(offset).iso())); close = true; }
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.button("<").clicked() {
                                let (y, m) = if view.m == 1 { (view.y - 1, 12) } else { (view.y, view.m - 1) };
                                next = Some((Popup::Date(id.clone(), Date { y, m, d: 1 }), pos));
                            }
                            ui.label(format!("{} {}", MONTHS_LONG[(view.m - 1) as usize], view.y));
                            if ui.button(">").clicked() {
                                let (y, m) = if view.m == 12 { (view.y + 1, 1) } else { (view.y, view.m + 1) };
                                next = Some((Popup::Date(id.clone(), Date { y, m, d: 1 }), pos));
                            }
                        });
                        egui::Grid::new("cal").spacing([2.0, 2.0]).show(ui, |ui| {
                            for d in ["S", "M", "T", "W", "T", "F", "S"] { ui.label(RichText::new(d).color(MUTED).size(11.0)); }
                            ui.end_row();
                            let lead = view.weekday();
                            let days = todo_app::civil::days_in_month(view.y, view.m);
                            for cell in 0..(lead + days) {
                                if cell < lead { ui.label(""); }
                                else {
                                    let d = Date { d: cell - lead + 1, ..*view };
                                    let mut txt = RichText::new(d.d.to_string()).size(12.5);
                                    if d == today { txt = txt.color(ACCENT).strong(); }
                                    let b = egui::Button::new(txt).fill(if Some(d) == cur { SEL } else { Color32::TRANSPARENT }).min_size(Vec2::splat(26.0));
                                    if ui.add(b).clicked() { self.acts.push(Act::SetDate(id.clone(), d.iso())); close = true; }
                                }
                                if (cell + 1) % 7 == 0 { ui.end_row(); }
                            }
                        });
                        if ui.button("Clear").clicked() { self.acts.push(Act::SetDate(id.clone(), String::new())); close = true; }
                    }
                    Popup::Time(id) => {
                        ui.horizontal(|ui| {
                            for v in ["09:00", "12:00", "15:00", "18:00"] {
                                if ui.button(fmt_time(v).replace(":00", "")).clicked() { self.acts.push(Act::SetTime(id.clone(), v.into())); close = true; }
                            }
                        });
                        let mut cur = state.task(id).map(|t| t.time().to_string()).unwrap_or_default();
                        let r = ui.add(egui::TextEdit::singleline(&mut cur).desired_width(90.0).hint_text("HH:MM"));
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { self.acts.push(Act::SetTime(id.clone(), cur)); close = true; }
                        if ui.button("Clear").clicked() { self.acts.push(Act::SetTime(id.clone(), String::new())); close = true; }
                    }
                }
            });
        });
        let clicked_outside = ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !area.response.rect.contains(p));
        if let Some(n) = next { self.popup = Some(n); }
        else if close || clicked_outside { self.popup = None; }
    }
    fn toast_ui(&mut self, ctx: &egui::Context, card: Rect) {
        if self.toast.as_ref().is_some_and(|t| Instant::now() > t.until) {
            self.toast = None;
        }
        let Some(t) = &self.toast else { return };
        let (text, has_undo) = (t.text.clone(), t.undo.is_some());
        egui::Area::new(egui::Id::new("toast")).order(egui::Order::Tooltip).fixed_pos(Pos2::new(card.left() + 16.0, card.bottom() - 70.0)).show(ctx, |ui| {
            egui::Frame::none().fill(INK).rounding(Rounding::same(12.0)).inner_margin(Margin::symmetric(14.0, 9.0)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(text).color(Color32::WHITE).size(13.0));
                    if has_undo && ui.add(egui::Label::new(RichText::new("Undo").color(hex("#9FD3AB")).strong()).sense(Sense::click())).clicked() {
                        self.acts.push(Act::UndoLast);
                    }
                });
            });
        });
    }
}
