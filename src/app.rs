//! The widget UI (egui). Behaviour comes from `todo_app`; this file draws it and routes input.
//!
//! The look and the motion use the app's palette, sizes, easing curves and timings. Everything is
//! painted by hand so each element can animate on its own.

use crate::art;
use crate::fx::{self, ease, fade, mix, spring};
use crate::platform;
use todo_app::lang::{t as lang_t, tr as lang_tr};
use crate::shell::Shared;
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Key, Pos2, Rect, RichText, Rounding, Sense, Shape, Stroke, Vec2};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use todo_app::civil::Date;
use todo_app::format::*;
use todo_app::geometry::{Side, COLLAPSED_W, EXPANDED_W};
use todo_app::model::*;
use todo_app::ops::{Deleted, DeletedCategory, ICONS};
use todo_app::scenes::SCENES;
use todo_app::sort::{sort_active, sort_done};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

// ------------------------------------------------------------------ palette
struct Palette {
    bg: Color32,
    panel: Color32,
    line: Color32,
    line_soft: Color32,
    hover: Color32,
    ink: Color32,
    ink2: Color32,
    muted: Color32,
    green: Color32,
    green_soft: Color32,
    sel: Color32,
    accent: Color32,
    pink: Color32,
    pink_soft: Color32,
    amber: Color32,
    amber_soft: Color32,
    blue_soft: Color32,
    track: Color32,
}

impl Palette {
    fn light() -> Self {
        Self {
            bg: Color32::from_rgb(0xFB, 0xFA, 0xF7),
            panel: Color32::WHITE,
            line: Color32::from_rgb(0xEE, 0xEB, 0xE4),
            line_soft: Color32::from_rgb(0xF3, 0xF1, 0xEC),
            hover: Color32::from_rgb(0xF4, 0xF2, 0xED),
            ink: Color32::from_rgb(0x37, 0x35, 0x2F),
            ink2: Color32::from_rgb(0x5F, 0x5E, 0x5A),
            muted: Color32::from_rgb(0xA0, 0x9E, 0x98),
            green: Color32::from_rgb(0x5D, 0xA2, 0x71),
            green_soft: Color32::from_rgb(0xE6, 0xF2, 0xE8),
            sel: Color32::from_rgb(0xEA, 0xF1, 0xFC),
            accent: Color32::from_rgb(0x3E, 0x7B, 0xD6),
            pink: Color32::from_rgb(0xD4, 0x57, 0x7A),
            pink_soft: Color32::from_rgb(0xFC, 0xE8, 0xEE),
            amber: Color32::from_rgb(0xC2, 0x7C, 0x1E),
            amber_soft: Color32::from_rgb(0xFB, 0xF0, 0xDC),
            blue_soft: Color32::from_rgb(0xE7, 0xF0, 0xFC),
            track: Color32::from_rgb(0xEF, 0xED, 0xE8),
        }
    }

    fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x1A, 0x1A, 0x1A),
            panel: Color32::from_rgb(0x25, 0x25, 0x25),
            line: Color32::from_rgb(0x33, 0x33, 0x33),
            line_soft: Color32::from_rgb(0x2A, 0x2A, 0x2A),
            hover: Color32::from_rgb(0x2E, 0x2E, 0x2E),
            ink: Color32::from_rgb(0xE8, 0xE8, 0xE8),
            ink2: Color32::from_rgb(0xB0, 0xB0, 0xB0),
            muted: Color32::from_rgb(0x70, 0x70, 0x70),
            green: Color32::from_rgb(0x5D, 0xA2, 0x71),
            green_soft: Color32::from_rgb(0x1E, 0x2E, 0x24),
            sel: Color32::from_rgb(0x2A, 0x3A, 0x4C),
            accent: Color32::from_rgb(0x4E, 0x8B, 0xE6),
            pink: Color32::from_rgb(0xD4, 0x57, 0x7A),
            pink_soft: Color32::from_rgb(0x3E, 0x2A, 0x30),
            amber: Color32::from_rgb(0xC2, 0x7C, 0x1E),
            amber_soft: Color32::from_rgb(0x3E, 0x2E, 0x1A),
            blue_soft: Color32::from_rgb(0x1E, 0x2E, 0x3E),
            track: Color32::from_rgb(0x2A, 0x2A, 0x2A),
        }
    }
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
fn hex(s: &str) -> Color32 {
    let v = u32::from_str_radix(&s[1..], 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
fn status_colors(pal: &Palette, s: Status) -> (Color32, Color32, Color32) {
    // (background, text, dot)
    match s {
        Status::Progress => (pal.blue_soft, pal.accent, pal.accent),
        Status::Done => (pal.green_soft, pal.green, pal.green),
        _ => (pal.track, pal.muted, pal.muted),
    }
}
fn prio_colors(pal: &Palette, p: Priority) -> (Color32, Color32) {
    match p {
        Priority::High => (pal.pink_soft, pal.pink),
        Priority::Medium => (pal.amber_soft, pal.amber),
        Priority::Low => (pal.blue_soft, pal.accent),
        Priority::None => (pal.hover, pal.muted),
    }
}

// ------------------------------------------------------------------ fonts
fn f_reg(sz: f32) -> FontId {
    FontId::proportional(sz)
}
fn f_semi(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("semibold".into()))
}
fn f_bold(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("bold".into()))
}
fn f_hand(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("hand".into()))
}

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let load = |fonts: &mut egui::FontDefinitions, key: &str, file: &str| -> bool {
        match std::fs::read(format!(r"C:\Windows\Fonts\{file}")) {
            Ok(bytes) => {
                fonts.font_data.insert(key.to_string(), egui::FontData::from_owned(bytes));
                true
            }
            Err(_) => false,
        }
    };
    // Windows fonts: Segoe UI; symbols and CJK as fallbacks (never emoji: the
    // icons are SVG).
    let regular = load(&mut fonts, "segoe-ui", "segoeui.ttf");
    let semi = load(&mut fonts, "segoe-semi", "segoeuisb.ttf");
    let bold = load(&mut fonts, "segoe-bold", "segoeuib.ttf");
    let hand = load(&mut fonts, "segoe-print", "segoepr.ttf");
    let mut fallbacks = vec![];
    for (key, file) in [("segoe-symbols", "seguisym.ttf"), ("yahei", "msyh.ttc"), ("yugothic", "YuGothR.ttc"), ("malgun", "malgun.ttf")] {
        if load(&mut fonts, key, file) {
            fallbacks.push(key.to_string());
        }
    }
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    if regular {
        prop.insert(0, "segoe-ui".into());
    }
    prop.extend(fallbacks.iter().cloned());
    let base = prop.clone();
    for (name, ok, key) in [("semibold", semi, "segoe-semi"), ("bold", bold, "segoe-bold"), ("hand", hand, "segoe-print")] {
        let mut list = base.clone();
        if ok {
            list.insert(0, key.to_string());
        }
        fonts.families.insert(FontFamily::Name(name.into()), list);
    }
    ctx.set_fonts(fonts);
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

// ------------------------------------------------------------------ SVG textures
/// Rasterise an SVG. tiny-skia produces premultiplied sRGB pixels, which is exactly what egui
/// textures expect, so they are passed through untouched.
fn svg_rgba(svg_bytes: &[u8], size: u32) -> Option<(u32, u32, Vec<u8>)> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(svg_bytes, &opt).ok()?;
    let sw = tree.size().width();
    let sh = tree.size().height();
    // uniform scale so the icon keeps its aspect ratio; bounding box touches at least 2 opposite sides
    let scale = (size as f32 / sw).min(size as f32 / sh);
    let dw = sw * scale;
    let dh = sh * scale;
    // center within the size x size canvas
    let tx = (size as f32 - dw) * 0.5;
    let ty = (size as f32 - dh) * 0.5;
    let ts = resvg::tiny_skia::Transform::from_scale(scale, scale)
        .post_translate(tx, ty);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    resvg::render(&tree, ts, &mut pixmap.as_mut());
    Some((size, size, pixmap.take()))
}

/// Undo premultiplication for platform icon APIs, which expect straight alpha.
fn unpremultiply(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as f32 / 255.0;
        if a > 0.0 && a < 1.0 {
            for c in &mut px[..3] {
                *c = ((*c as f32 / a).round()).min(255.0) as u8;
            }
        }
    }
}

pub fn window_icon() -> Option<egui::IconData> {
    let (w, h, mut rgba) = svg_rgba(include_bytes!("../assets/app.svg"), 256)?;
    unpremultiply(&mut rgba);
    Some(egui::IconData { width: w, height: h, rgba })
}

fn tray_icon_image() -> Option<tray_icon::Icon> {
    let (w, h, mut rgba) = svg_rgba(include_bytes!("../assets/app.svg"), 32)?;
    unpremultiply(&mut rgba);
    tray_icon::Icon::from_rgba(rgba, w, h).ok()
}

include!(concat!(env!("GEN_DIR"), "/icons_generated.rs"));

/// A cached texture for an SVG at a pixel size (crisp at any display scale).
/// `opts` controls texture filtering: `NEAREST` for crisp straight icons,
/// `self.palette.lineAR` for smoothly rotated icons like the pin.
fn svg_texture(ctx: &egui::Context, key: &str, svg: &[u8], px: u32, opts: egui::TextureOptions) -> Option<egui::TextureHandle> {
    let linear = matches!(opts.minification, egui::TextureFilter::Linear);
    let suffix = if linear { ":linear" } else { ":nearest" };
    let full = format!("svg:{key}:{px}{suffix}");
    let id = egui::Id::new(&full);
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let (w, h, rgba) = svg_rgba(svg, px)?;
    let img = egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], &rgba);
    let tex = ctx.load_texture(&full, img, opts);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Some(tex)
}

fn px_for(ctx: &egui::Context, pts: f32) -> u32 {
    ((pts * ctx.pixels_per_point()).ceil() as u32).clamp(8, 1024)
}

/// Paint a named icon, optionally scaled / rotated / faded.
/// `raster_px` overrides the texture rasterization size (0 = use `size`).
/// Use this to rasterize at 2× for crisp icons that also rotate smoothly under self.palette.lineAR sampling.
fn icon_at(p: &egui::Painter, ctx: &egui::Context, name: &str, center: Pos2, size: f32, raster_px: u32, scale: f32, angle: f32, alpha: f32, opts: egui::TextureOptions) {
    let px = if raster_px > 0 { raster_px } else { px_for(ctx, size) };
    if let Some(tex) = svg_texture(ctx, name, icons_svg(name), px, opts) {
        fx::paint_tex(p, tex.id(), center, Vec2::splat(size), scale, angle, fade(Color32::WHITE, alpha));
    }
}

/// ------------------------------------------------------------------ drawing primitives
fn txt(p: &egui::Painter, pos: Pos2, anchor: Align2, s: &str, font: FontId, col: Color32) -> Rect {
    p.text(pos, anchor, s, font, col)
}

fn text_width(p: &egui::Painter, s: &str, font: FontId) -> f32 {
    p.layout_no_wrap(s.to_string(), font, Color32::WHITE).size().x
}

/// Truncate with an ellipsis to fit `max_w`.
fn ellipsize(p: &egui::Painter, s: &str, font: FontId, max_w: f32) -> String {
    if text_width(p, s, font.clone()) <= max_w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let cand: String = chars[..mid].iter().collect::<String>() + "…";
        if text_width(p, &cand, font.clone()) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

/// Rotated text (CSS `transform: rotate`), pivoting about the text's centre.
fn text_rotated(p: &egui::Painter, center: Pos2, s: &str, font: FontId, col: Color32, angle: f32) {
    let galley = p.layout_no_wrap(s.to_string(), font, col);
    let half = galley.size() * 0.5;
    let (sn, cs) = angle.sin_cos();
    let rot = Vec2::new(half.x * cs - half.y * sn, half.x * sn + half.y * cs);
    let pos = center - rot;
    p.add(Shape::Text(egui::epaint::TextShape::new(pos, galley, col).with_angle(angle)));
}

fn gradient_round_rect(p: &egui::Painter, r: Rect, radius: f32, c0: Color32, c1: Color32, alpha: f32, dir: Vec2) {
    // antialiased underlay, then a vertex-coloured fan for the 135° gradient
    p.rect_filled(r, Rounding::same(radius), fade(mix(c0, c1, 0.5), alpha));
    let inner = r.shrink(0.6);
    let pts = fx::rounded_rect_path(inner, radius - 0.6);
    let center = inner.center();
    let dir = dir.normalized();
    let span = (inner.width() * dir.x.abs() + inner.height() * dir.y.abs()).max(1.0);
    let colour_at = |q: Pos2| {
        let t = (((q - inner.left_top()).dot(dir)) / span).clamp(0.0, 1.0);
        fade(mix(c0, c1, t), alpha)
    };
    let mut mesh = egui::epaint::Mesh::default();
    mesh.vertices.push(egui::epaint::Vertex { pos: center, uv: egui::epaint::WHITE_UV, color: colour_at(center) });
    for q in &pts {
        mesh.vertices.push(egui::epaint::Vertex { pos: *q, uv: egui::epaint::WHITE_UV, color: colour_at(*q) });
    }
    for i in 1..pts.len() as u32 {
        mesh.indices.extend_from_slice(&[0, i, i + 1]);
    }
    p.add(Shape::mesh(mesh));
}

/// Stroke an arbitrary open polyline with round-ish joins.
fn polyline(p: &egui::Painter, pts: &[Pos2], width: f32, col: Color32) {
    p.add(Shape::line(pts.to_vec(), Stroke::new(width, col)));
    let r = width * 0.5;
    for q in [pts.first(), pts.last()].into_iter().flatten() {
        p.circle_filled(*q, r, col);
    }
}

/// The tick inside a checkbox, drawn progressively (`stroke-dashoffset` animation).
fn draw_tick(p: &egui::Painter, c: Pos2, size: f32, progress: f32, width: f32, col: Color32) {
    if progress <= 0.001 {
        return;
    }
    // path "M5 12.5l4.5 4.5L19 7.5" in a 24 box
    let k = size / 24.0;
    let pt = |x: f32, y: f32| c + Vec2::new((x - 12.0) * k, (y - 12.0) * k);
    let (a, b, d) = (pt(5.0, 12.5), pt(9.5, 17.0), pt(19.0, 7.5));
    let l1 = (b - a).length();
    let l2 = (d - b).length();
    let drawn = (l1 + l2) * progress.clamp(0.0, 1.0);
    let mut pts = vec![a];
    if drawn <= l1 {
        pts.push(a + (b - a) * (drawn / l1));
    } else {
        pts.push(b);
        pts.push(b + (d - b) * ((drawn - l1) / l2));
    }
    polyline(p, &pts, width, col);
}

fn draw_x(p: &egui::Painter, c: Pos2, size: f32, width: f32, col: Color32) {
    let h = size * 0.25; // path spans 6..18 of 24
    p.line_segment([c + Vec2::new(-h, -h), c + Vec2::new(h, h)], Stroke::new(width, col));
    p.line_segment([c + Vec2::new(-h, h), c + Vec2::new(h, -h)], Stroke::new(width, col));
    for d in [Vec2::new(-h, -h), Vec2::new(h, h), Vec2::new(-h, h), Vec2::new(h, -h)] {
        p.circle_filled(c + d, width * 0.5, col);
    }
}

fn draw_plus(p: &egui::Painter, c: Pos2, half: f32, width: f32, angle: f32, col: Color32) {
    let (s, co) = angle.sin_cos();
    let rot = |v: Vec2| Vec2::new(v.x * co - v.y * s, v.x * s + v.y * co);
    p.line_segment([c + rot(Vec2::new(-half, 0.0)), c + rot(Vec2::new(half, 0.0))], Stroke::new(width, col));
    p.line_segment([c + rot(Vec2::new(0.0, -half)), c + rot(Vec2::new(0.0, half))], Stroke::new(width, col));
}

fn draw_dots3(p: &egui::Painter, c: Pos2, size: f32, col: Color32) {
    let k = size / 24.0;
    for dx in [-7.0, 0.0, 7.0] {
        p.circle_filled(c + Vec2::new(dx * k, 0.0), 1.6 * k, col);
    }
}

fn draw_chevron(p: &egui::Painter, c: Pos2, size: f32, angle: f32, width: f32, col: Color32) {
    // path "M9 6l6 6-6 6" in 24 box
    let k = size / 24.0;
    let (s, co) = angle.sin_cos();
    let at = |x: f32, y: f32| {
        let v = Vec2::new((x - 12.0) * k, (y - 12.0) * k);
        c + Vec2::new(v.x * co - v.y * s, v.x * s + v.y * co)
    };
    polyline(p, &[at(9.0, 6.0), at(15.0, 12.0), at(9.0, 18.0)], width, col);
}

fn draw_subtick(p: &egui::Painter, c: Pos2, size: f32, col: Color32) {
    let k = size / 24.0;
    let at = |x: f32, y: f32| c + Vec2::new((x - 12.0) * k, (y - 12.0) * k);
    polyline(p, &[at(5.0, 12.0), at(9.0, 16.0), at(19.0, 6.0)], 2.0 * k, col);
}

fn dashed_round_rect(p: &egui::Painter, r: Rect, radius: f32, col: Color32) {
    let pts = fx::rounded_rect_path(r, radius);
    let n = pts.len();
    // Draw each corner arc as a separate dashed line so dashes don't merge across corners
    for corner in 0..4 {
        let start = corner * 7;
        let end = start + 7;
        p.extend(Shape::dashed_line(&pts[start..end], Stroke::new(1.0_f32, col), 3.0, 3.0));
    }
    // Draw each straight side as a separate dashed line
    let straight_pairs = [(6, 7), (13, 14), (20, 21), (27, 28)];
    for (i, j) in straight_pairs {
        p.extend(Shape::dashed_line(&[pts[i], pts[j % n]], Stroke::new(1.0_f32, col), 3.0, 3.0));
    }
}

fn soft_shadow(p: &egui::Painter, r: Rect, radius: f32, strength: f32, spread: f32) {
    for i in 0..6 {
        let t = i as f32 / 6.0;
        let a = (strength * (1.0 - t) * 255.0 / 6.0) as u8;
        p.rect_filled(r.expand(spread * t).translate(Vec2::new(0.0, spread * 0.3)), Rounding::same(radius + spread * t), Color32::from_rgba_unmultiplied(40, 30, 10, a));
    }
}

fn pointer_in(ctx: &egui::Context, r: Rect) -> bool {
    ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| r.contains(p))
}

fn pressed_in(ctx: &egui::Context, r: Rect) -> bool {
    ctx.input(|i| i.pointer.primary_down() && i.pointer.hover_pos().is_some_and(|p| r.contains(p)))
}

// ------------------------------------------------------------------ UI state
enum Undo {
    Task(Deleted<Task>),
    Cat(DeletedCategory),
    Tasks(Vec<Task>),
}

struct Toast {
    text: String,
    t0: f64,
    until: Instant,
    undo: Option<Undo>,
}

#[derive(Clone, PartialEq)]
#[allow(dead_code)]
enum Popup {
    Settings,
    Cat(String),
    Task(String),
    Status(String),
    Priority(String),
    Date(String, Date),
    Time(String),
    Language,
}

#[allow(dead_code)]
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
    ToggleDarkMode,
    Quit,
    AutoStart,
    OpenData,
    UndoLast,
    SetDate(String, String),
    SetTime(String, String),
    SetLanguage(String),
}

/// A row that has left the data but is still animating out.
struct Ghost {
    task: Task,
    index: usize,
    t0: f64,
    /// seconds to wait (check pop, burst) before collapsing
    delay: f32,
}

struct FloatHeart {
    t0: f64,
    x: f32,
    size: f32,
    icon: &'static str,
}

struct Ui {
    open_id: Option<String>,
    mini: bool,
    add_input: String,
    focus_add: bool,
    add_focus: bool,
    rename: Option<(String, String)>,
    popup: Option<(Popup, Pos2)>,
    popup_t0: f64,
    toast: Option<Toast>,
    scene_offset: usize,
    tag_input: String,
    sub_input: String,
    drag_cat: Option<String>,
    drop_hint: Option<(String, bool)>,
    acts: Vec<Act>,
    clock: Clock,
    palette: Palette,
    date_style: DateStyle,
    locale: String,
    language: String,
    date_fmt: todo_app::format::SystemDateFmt,
    ignore_frames: u8,
    moving_since: Option<Instant>,
    // ---- animation state (all times are `ctx.input(|i| i.time)` seconds)
    t_start: f64,
    epoch_t0: f64,
    row_seen: HashMap<String, f64>,
    row_prev_y: HashMap<String, f32>,
    glide: HashMap<String, (f32, f64)>,
    ghosts: Vec<Ghost>,
    pops: HashMap<String, f64>,
    bursts: HashMap<String, (f64, u32)>,
    swaps: HashMap<String, f64>,
    tab_prev_x: HashMap<String, f32>,
    tab_glide: HashMap<String, (f32, f64)>,
    hearts: Vec<FloatHeart>,
    scene_swap_t: f64,
    scene_prev: usize,
    last_scene: usize,
    pct_shown: (f32, f32, f64),
    detail_t: (bool, f64),
    detail_alpha_id: Option<String>,
    cal_slide: (f32, f64),
    tag_pops: HashMap<String, f64>,
    sub_seen: HashMap<String, f64>,
    rng: u32,
}

impl Ui {
    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng % 10_000) as f32 / 10_000.0
    }
}

pub struct App {
    sh: Arc<Shared>,
    state: Option<State>,
    u: Ui,
    _tray: Option<TrayIcon>,
    _hotkeys: Option<GlobalHotKeyManager>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, sh: Arc<Shared>, state: Option<State>, locale: &str, date_fmt: todo_app::format::SystemDateFmt) -> App {
        load_fonts(&cc.egui_ctx);
        let dark = sh.dark_mode();
        let mut style = (*cc.egui_ctx.style()).clone();
        let pal = if dark { Palette::dark() } else { Palette::light() };
        style.visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        style.visuals.override_text_color = Some(pal.ink);
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
        style.visuals.selection.bg_fill = pal.sel;
        style.visuals.selection.stroke = Stroke::new(1.0_f32, pal.ink);
        style.visuals.window_rounding = Rounding::same(12.0);
        style.spacing.item_spacing = Vec2::new(6.0, 6.0);
        style.text_styles.insert(egui::TextStyle::Body, f_reg(13.5));
        style.text_styles.insert(egui::TextStyle::Button, f_reg(13.5));
        let mut scroll = egui::style::ScrollStyle::floating();
        scroll.bar_width = 6.0;
        scroll.floating_width = 4.0;
        scroll.floating_allocated_width = 0.0;
        style.spacing.scroll = scroll;
        cc.egui_ctx.set_style(style);

        let ctx = cc.egui_ctx.clone();
        let mut tray = None;
        let mut hotkeys = None;
        // The tray and hotkey are Windows features; other systems (used only for development
        // screenshots) skip them because the tray needs a GTK main loop there.
        if cfg!(windows) {
            let menu = Menu::new();
            let show = MenuItem::new(lang_t(locale, "tray.show_hide"), true, None);
            let auto = CheckMenuItem::new(lang_t(locale, "tray.autostart"), true, sh.autostart(), None);
            let reset = MenuItem::new(lang_t(locale, "tray.reset_position"), true, None);
            let quit = MenuItem::new(lang_t(locale, "tray.quit"), true, None);
            let _ = menu.append_items(&[&show, &reset, &PredefinedMenuItem::separator(), &auto, &PredefinedMenuItem::separator(), &quit]);
            let (show_id, auto_id, reset_id, quit_id) = (show.id().clone(), auto.id().clone(), reset.id().clone(), quit.id().clone());
            if let Some(icon) = tray_icon_image() {
                tray = TrayIconBuilder::new().with_tooltip(lang_t(locale, "app.title")).with_icon(icon).with_menu(Box::new(menu)).with_menu_on_left_click(false).build().ok();
            }

            let s = sh.clone();
            let c = ctx.clone();
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                if e.id == show_id {
                    s.toggle_show();
                } else if e.id == auto_id {
                    s.set_autostart(!s.autostart());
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
                    s.show();
                }
            }));

            hotkeys = GlobalHotKeyManager::new().ok();
            if let Some(m) = &hotkeys {
                let _ = m.register(HotKey::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyT));
            }
            let s = sh.clone();
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                if e.state == HotKeyState::Pressed {
                    s.toggle_show();
                }
            }));
        }

        let t = ctx.input(|i| i.time);
        let clock = Clock::now();
        // Pick a random daily scene for this launch, so the banner is not always the same one.
        let mut seed = 0x9E37_79B9u32 ^ (clock.now_ms as u32);
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let scene_offset = (seed as usize) % 7;
        let scene_start = scene_index(local_day(clock.now_ms, clock.tz_offset_min), scene_offset);
        App {
            sh,
            state,
            u: Ui {
                open_id: None,
                mini: false,
                add_input: String::new(),
                focus_add: false,
                add_focus: false,
                rename: None,
                popup: None,
                popup_t0: 0.0,
                toast: None,
                scene_offset,
                tag_input: String::new(),
                sub_input: String::new(),
                drag_cat: None,
                drop_hint: None,
                acts: vec![],
                clock,
                palette: if dark { Palette::dark() } else { Palette::light() },
                date_style: DateStyle::from_pattern(&date_fmt.short_date_format),
                locale: locale.to_string(),
                language: locale.to_string(),
                date_fmt,
                ignore_frames: 0,
                moving_since: None,
                t_start: t,
                epoch_t0: t,
                row_seen: HashMap::new(),
                row_prev_y: HashMap::new(),
                glide: HashMap::new(),
                ghosts: vec![],
                pops: HashMap::new(),
                bursts: HashMap::new(),
                swaps: HashMap::new(),
                tab_prev_x: HashMap::new(),
                tab_glide: HashMap::new(),
                hearts: vec![],
                scene_swap_t: -10.0,
                scene_prev: scene_start,
                last_scene: scene_start,
                pct_shown: (0.0, f32::NAN, t),
                detail_t: (false, -10.0),
                detail_alpha_id: None,
                cal_slide: (0.0, -10.0),
                tag_pops: HashMap::new(),
                sub_seen: HashMap::new(),
                rng: seed,
            },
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
        let t = ctx.input(|i| i.time);
        self.u.clock = Clock::now();
        if self.sh.move_pending.swap(false, Ordering::Relaxed) {
            self.u.apply_bounds(ctx, &self.sh);
        }
        self.u.track_drag(ctx, &self.sh);
        // the detail panel fades out before the window shrinks back
        if self.u.open_id.is_none() && !self.u.detail_t.0 && self.u.detail_alpha_id.is_some() && t - self.u.detail_t.1 > 0.3 {
            self.u.detail_alpha_id = None;
            self.sh.layout.lock().unwrap().set_expanded(false);
            self.u.apply_bounds(ctx, &self.sh);
        }

        let before = self.state.clone();
        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            self.u.draw(ui, ctx, &self.sh, self.state.as_mut());
        });
        self.u.apply_acts(ctx, &self.sh, &mut self.state, t);
        if self.state != before {
            if let Some(s) = &self.state {
                self.sh.saver.submit(s.clone());
            }
        }
        // the sprout, sun, clouds and shimmer never stop moving
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

// ------------------------------------------------------------------ behaviour glue
impl Ui {
    fn toast(&mut self, t: f64, text: impl Into<String>, undo: Option<Undo>) {
        self.toast = Some(Toast { text: text.into(), t0: t, until: Instant::now() + Duration::from_millis(if undo.is_some() { 5000 } else { 2600 }), undo });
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

    fn open_detail(&mut self, ctx: &egui::Context, sh: &Shared, id: &str, t: f64) {
        if self.open_id.is_none() {
            sh.layout.lock().unwrap().set_expanded(true);
            self.apply_bounds(ctx, sh);
            self.detail_t = (true, t);
        }
        self.open_id = Some(id.to_string());
        self.detail_alpha_id = Some(id.to_string());
        self.tag_input.clear();
        self.sub_input.clear();
        self.sub_seen.clear();
    }

    fn close_detail(&mut self, t: f64) {
        if self.open_id.take().is_some() {
            self.detail_t = (false, t);
        }
    }

    fn reset_epoch(&mut self, t: f64) {
        self.epoch_t0 = t;
        self.row_seen.clear();
        self.row_prev_y.clear();
        self.glide.clear();
        self.ghosts.clear();
    }

    fn active_index(s: &State, id: &str) -> Option<usize> {
        let list = s.active_tasks();
        sort_active(&list).iter().position(|&i| list[i].id == id)
    }

    fn celebrate(&mut self, t: f64) {
        let idx = scene_index(local_day(self.clock.now_ms, self.clock.tz_offset_min), self.scene_offset);
        let marks = [SCENES[idx].mark, "heart", "flower"];
        for i in 0..5 {
            let x = 60.0 + self.rand() * 240.0;
            let size = 12.0 + self.rand() * 8.0;
            self.hearts.push(FloatHeart { t0: t + i as f64 * 0.12, x, size, icon: marks[i % 3] });
        }
    }

    fn status_changed(&mut self, s: &State, id: &str, was_done: bool, idx: Option<usize>, t: f64) {
        let Some(task) = s.task(id) else { return };
        self.swaps.insert(id.to_string(), t);
        self.pops.insert(id.to_string(), t);
        if task.done && !was_done {
            let seed = (self.rand() * 1000.0) as u32;
            self.bursts.insert(id.to_string(), (t, seed));
            if !s.show_done.unwrap_or(false) {
                if let Some(index) = idx {
                    self.ghosts.push(Ghost { task: task.clone(), index, t0: t, delay: 0.65 });
                }
            }
            if s.stats().all_done {
                self.celebrate(t);
            }
        }
    }

    fn apply_acts(&mut self, ctx: &egui::Context, sh: &Shared, state: &mut Option<State>, t: f64) {
        let acts = std::mem::take(&mut self.acts);
        let now = self.clock.now_ms;
        for a in acts {
            match &a {
                Act::Mini => {
                    if !self.mini {
                        self.close_detail(t);
                        if self.detail_alpha_id.take().is_some() {
                            sh.layout.lock().unwrap().set_expanded(false);
                        }
                    }
                    self.mini = !self.mini;
                    sh.layout.lock().unwrap().set_mini(self.mini);
                    self.apply_bounds(ctx, sh);
                    continue;
                }
                Act::Pin => {
                    let on = !sh.pinned();
                    sh.set_pinned(on);
                    self.toast(t, if on { lang_t(&self.locale, "tray.pinned_tooltip") } else { lang_t(&self.locale, "tray.unpinned_tooltip") }, None);
                    continue;
                }
                Act::ToggleDarkMode => {
                    let on = !sh.dark_mode();
                    sh.set_dark_mode(on);
                    self.palette = if on { Palette::dark() } else { Palette::light() };
                    self.toast(t, if on { lang_t(&self.locale, "settings.dark_mode_on") } else { lang_t(&self.locale, "settings.dark_mode_off") }, None);
                }
                Act::Hide => {
                    sh.hide();
                    continue;
                }
                Act::Quit => sh.quit(),
                Act::AutoStart => {
                    let v = sh.set_autostart(!sh.autostart());
                    self.toast(t, if v { lang_t(&self.locale, "tray.autostart_on") } else { lang_t(&self.locale, "tray.autostart_off") }, None);
                    continue;
                }
                Act::SetLanguage(lang) => {
                    self.language = lang.clone();
                    self.locale = lang.clone();
                    self.toast(t, lang_t(&self.locale, "settings.change_language"), None);
                    continue;
                }
                Act::OpenData => {
                    platform::open_folder(&sh.dir);
                    continue;
                }
                Act::CloseDetail => {
                    self.close_detail(t);
                    continue;
                }
                Act::Open(id) => {
                    if self.open_id.as_deref() == Some(id) {
                        self.close_detail(t);
                    } else {
                        self.open_detail(ctx, sh, id, t);
                    }
                    continue;
                }
                _ => {}
            }
            let Some(s) = state.as_mut() else { continue };
            match a {
                Act::Toggle(id) => {
                    let (was_done, idx) = (s.task(&id).is_some_and(|x| x.done), Self::active_index(s, &id));
                    s.toggle_task(&id, now);
                    self.status_changed(s, &id, was_done, idx, t);
                }
                Act::SetStatus(id, st) => {
                    let (was_done, idx) = (s.task(&id).is_some_and(|x| x.done), Self::active_index(s, &id));
                    s.set_status(&id, st, now);
                    self.status_changed(s, &id, was_done, idx, t);
                }
                Act::Delete(id) => {
                    let idx = Self::active_index(s, &id);
                    if let Some(d) = s.delete_task(&id) {
                        if self.open_id.as_deref() == Some(&id) {
                            self.close_detail(t);
                        }
                        if let Some(index) = idx {
                            self.ghosts.push(Ghost { task: d.item.clone(), index, t0: t, delay: 0.0 });
                        }
                        let title: String = d.item.title.chars().take(28).collect();
                        self.toast(t, lang_tr(&self.locale, "notification.deleted", &[("title", title.as_str())]), Some(Undo::Task(d)));
                    }
                }
                Act::Duplicate(id) => {
                    if let Some(new_id) = s.duplicate_task(&id, now, &self.locale) {
                        self.open_detail(ctx, sh, &new_id, t);
                        self.toast(t, lang_t(&self.locale, "notification.duplicated"), None);
                    }
                }
                Act::MoveTo(id, cat) => {
                    s.move_task(&id, &cat);
                    let name = s.category(&cat).map(|c| c.name.clone()).unwrap_or_default();
                    self.toast(t, lang_tr(&self.locale, "notification.moved", &[("name", name.as_str())]), None);
                    if self.open_id.as_deref() == Some(&id) {
                        self.close_detail(t);
                    }
                }
                Act::SetPriority(id, p) => s.set_priority(&id, p, now),
                Act::ToggleShowDone => s.show_done = Some(!s.show_done.unwrap_or(false)),
                Act::SelectCat(id) => {
                    if s.active_cat != id {
                        s.select_cat(&id);
                        self.close_detail(t);
                        self.reset_epoch(t);
                    }
                }
                Act::AddCat => {
                    let id = s.add_cat(&self.locale);
                    self.close_detail(t);
                    self.rename = Some((id, lang_t(&self.locale, "category.new").into()));
                    self.reset_epoch(t);
                }
                Act::CatIcon(id, icon) => s.set_cat_icon(&id, &icon),
                Act::MoveCat(id, to) => s.move_cat(&id, to),
                Act::DeleteCat(id) => match s.delete_cat(&id) {
                    Some(d) => {
                        self.close_detail(t);
                        self.reset_epoch(t);
                        let name = d.category.name.clone();
                        self.toast(t, lang_tr(&self.locale, "category.deleted", &[("name", name.as_str())]), Some(Undo::Cat(d)));
                    }
                    None => self.toast(t, lang_t(&self.locale, "category.at_least_one"), None),
                },
                Act::ClearCompleted => match s.clear_completed() {
                    Some(before) => {
                        let n = before.len() - s.tasks.len();
                        if self.open_id.as_ref().is_some_and(|o| s.task(o).is_none()) {
                            self.close_detail(t);
                        }
                        self.toast(t, lang_tr(&self.locale, "category.cleared", &[("n", &n.to_string())]), Some(Undo::Tasks(before)));
                    }
                    None => self.toast(t, lang_t(&self.locale, "category.nothing_to_clear"), None),
                },
                Act::AddTask(text) => {
                    s.add_task(&text, now, self.clock.tz_offset_min);
                }
                Act::SetDate(id, d) => {
                    if let Some(x) = s.task_mut(&id) {
                        x.date = Some(d);
                        x.modified_at = now;
                    }
                }
                Act::SetTime(id, tm) => {
                    if let Some(x) = s.task_mut(&id) {
                        x.time = Some(tm);
                        x.modified_at = now;
                    }
                }
                Act::UndoLast => {
                    if let Some(Toast { undo: Some(u), .. }) = self.toast.take() {
                        match u {
                            Undo::Task(d) => s.restore_task(d),
                            Undo::Cat(d) => s.restore_cat(d),
                            Undo::Tasks(tasks) => s.tasks = tasks,
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

// ------------------------------------------------------------------ drawing: card, header
struct RowData {
    task: Task,
    /// (t0, delay) for a row that is on its way out
    ghost: Option<(f64, f32)>,
}

impl Ui {
    fn draw(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, sh: &Shared, state: Option<&mut State>) {
        let t = ctx.input(|i| i.time);
        let full = ui.max_rect();
        let (expanded, side) = {
            let l = sh.layout.lock().unwrap();
            (l.expanded, l.side)
        };
        let card_w = if expanded { (EXPANDED_W - 22) as f32 } else { (COLLAPSED_W - 20) as f32 };
        // mini: 54px header + 1px border each side + 6px extra so the space under the icon is 15px like the other sides
        let card_h = if self.mini { 62.0 } else { full.height() - 16.0 };
        let x = if expanded && side == Side::Left { full.right() - 8.0 - card_w } else { full.left() + 8.0 };
        // cardIn: fade and rise on start-up
        let enter = ease(((t - self.t_start) / 0.45) as f32);
        let card = Rect::from_min_size(Pos2::new(x, full.top() + 8.0 + (1.0 - enter) * 8.0), Vec2::new(card_w, card_h));
        let mut p = ui.painter().clone();
        p.set_opacity(enter);
        soft_shadow(&p, card, 18.0, 0.16, 14.0);
        p.rect_filled(card, Rounding::same(18.0), self.palette.bg);
        p.rect_stroke(card, Rounding::same(18.0), Stroke::new(1.0_f32, Color32::from_black_alpha(15)));

        let inner = card.shrink(1.0);
        let hdr = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 54.0));
        let tabs_rect = Rect::from_min_size(Pos2::new(inner.left(), hdr.bottom()), Vec2::new(inner.width(), 53.0));
        let panes_top = tabs_rect.bottom();
        let panes_h = (inner.bottom() - panes_top).max(0.0);
        let list_w = (COLLAPSED_W - 22) as f32;
        let list_x = if expanded && side == Side::Left { inner.right() - list_w } else { inner.left() };
        let list_col = Rect::from_min_size(Pos2::new(list_x, panes_top), Vec2::new(list_w, panes_h));
        let detail_col = if side == Side::Left {
            Rect::from_min_max(Pos2::new(inner.left(), panes_top), Pos2::new(list_x - 1.0, inner.bottom()))
        } else {
            Rect::from_min_max(Pos2::new(list_x + list_w + 1.0, panes_top), inner.right_bottom())
        };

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

        let open_left = state.as_ref().map(|s| s.stats().open_everywhere);
        self.header(ui, ctx, &p, hdr, sh, open_left, t);

        match state {
            Some(state) if !self.mini => {
                self.tabs(ui, ctx, &p, tabs_rect, state, t);
                // detail column first so it sits under the list's shadow-free edge
                let showing = self.open_id.clone().or_else(|| self.detail_alpha_id.clone());
                if expanded {
                    if let Some(id) = showing {
                        let open_p = if self.detail_t.0 { ((t - self.detail_t.1) / 0.28) as f32 } else { 1.0 - ((t - self.detail_t.1) / 0.28) as f32 };
                        self.detail_panel(ui, ctx, &p, detail_col, side, state, &id, open_p.clamp(0.0, 1.0), t);
                    }
                }
                self.list_column(ui, ctx, &p, list_col, state, t);
                self.popup_impl(ctx, state, sh, t);
            }
            Some(state) => {
                self.popup_impl(ctx, state, sh, t);
            }
            None if !self.mini => {
                let c = Pos2::new(list_col.center().x, list_col.top() + 80.0);
                icon_at(&p, ctx, "paper1", c, 36.0, 0, 1.0, 0.0, 1.0, egui::TextureOptions::NEAREST);
                txt(&p, c + Vec2::new(0.0, 40.0), Align2::CENTER_CENTER, lang_t(&self.locale, "error.couldnt_open"), f_reg(14.0), self.palette.ink);
                txt(&p, c + Vec2::new(0.0, 62.0), Align2::CENTER_CENTER, lang_t(&self.locale, "error.safe_restart"), f_reg(12.5), self.palette.muted);
            }
            None => {}
        }
        self.toast_ui(ctx, card, t);
        self.hearts.retain(|h| t - h.t0 < 1.4);
    }

    fn header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &egui::Painter, hdr: Rect, sh: &Shared, open_left: Option<usize>, t: f64) {
        let cy = hdr.center().y;
        let bg = ui.interact(hdr, ui.id().with("hdr"), Sense::click_and_drag());
        if bg.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if bg.double_clicked() {
            self.acts.push(Act::Mini);
        }
        // sprout logo
        let logo = Rect::from_center_size(Pos2::new(hdr.left() + 30.0, cy + 3.0), Vec2::splat(32.0));
        if let Some(tex) = svg_texture(ctx, "app", icons_svg("app"), px_for(ctx, 32.0), egui::TextureOptions::NEAREST) {
            fx::paint_tex_pivot(p, tex.id(), logo, logo.min + Vec2::new(16.0, 28.8), 0.0, Vec2::ZERO, Vec2::splat(1.0), Color32::WHITE);
        }
        let brand = txt(p, Pos2::new(logo.right() + 8.0, cy + 3.0), Align2::LEFT_CENTER, lang_t(&self.locale, "app.title"), f_semi(16.0), self.palette.ink);
        if self.mini {
            if let Some(n) = open_left {
                let s = if n > 0 { lang_tr(&self.locale, "header.left", &[("n", &n.to_string())]) } else { lang_t(&self.locale, "header.all_done").to_string() };
                txt(p, Pos2::new(brand.right() + 8.0, cy + 4.0), Align2::LEFT_CENTER, &s, f_semi(12.0), self.palette.muted);
            }
        }
        // buttons, right to left: close, collapse, pin, dark mode, settings
        let pinned = sh.pinned();
        let dark = sh.dark_mode();
        let mut x = hdr.right() - 14.0 - 32.0;
        for kind in 0..5 {
            let r = Rect::from_min_size(Pos2::new(x, cy - 13.0), Vec2::splat(32.0));
            let id = ui.id().with(("hbtn", kind));
            let resp = ui.interact(r, id, Sense::click());
            let hov = fx::tween(ctx, id.with("h"), resp.hovered(), 0.15, |v| v);
            let down = pressed_in(ctx, r) && resp.hovered();
            let press = fx::tween(ctx, id.with("p"), down, 0.15, spring);
            if hov > 0.0 {
                p.rect_filled(r, Rounding::same(8.0), fade(self.palette.hover, hov));
            }
            let on = kind == 2 && pinned;
            let col = mix(self.palette.ink2, self.palette.ink, hov);
            let c = r.center();
            let s = 1.0 - 0.1 * press;
            match kind {
                0 => draw_x(p, c, 16.0 * s, 1.35, col),
                1 => polyline(p, &[c + Vec2::new(-4.67 * s, 0.0), c + Vec2::new(4.67 * s, 0.0)], 1.35, col),
                2 => {
                    let rot = fx::tween(ctx, id.with("r"), on, 0.3, spring);
                    if let Some(tex) = svg_texture(ctx, "pin", icons_svg("pin"), px_for(ctx, 16.0), egui::TextureOptions::LINEAR) {
                        fx::paint_tex(p, tex.id(), c, Vec2::splat(16.0 * s), 1.0, (-45.0f32 * rot).to_radians(), Color32::WHITE);
                    }
                }
                3 => {
                    let icon_name = if dark { "sun" } else { "moon2" };
                    if let Some(tex) = svg_texture(ctx, icon_name, icons_svg(icon_name), px_for(ctx, 16.0), egui::TextureOptions::NEAREST) {
                        fx::paint_tex(p, tex.id(), c, Vec2::splat(16.0 * s), 1.0, 0.0, Color32::WHITE);
                    }
                }
                _ => draw_dots3(p, c, 16.0 * s, col),
            }
            if resp.clicked() {
                match kind {
                    0 => {
                        if ctx.input(|i| i.modifiers.shift) {
                            self.acts.push(Act::Quit);
                        } else {
                            self.acts.push(Act::Hide);
                        }
                    }
                    1 => self.acts.push(Act::Mini),
                    2 => self.acts.push(Act::Pin),
                    3 => self.acts.push(Act::ToggleDarkMode),
                    _ => {
                        self.popup = Some((Popup::Settings, r.left_bottom() + Vec2::new(0.0, 4.0)));
                        self.popup_t0 = t;
                    }
                }
            }
            let tip = match kind {
                0 => lang_t(&self.locale, "window.hide_hotkey"),
                1 => if self.mini { lang_t(&self.locale, "window.expand") } else { lang_t(&self.locale, "window.collapse") },
                2 => if pinned { lang_t(&self.locale, "window.unpin_tooltip") } else { lang_t(&self.locale, "window.pin_tooltip") },
                3 => if dark { lang_t(&self.locale, "settings.dark_mode_off") } else { lang_t(&self.locale, "settings.dark_mode_on") },
                _ => lang_t(&self.locale, "window.settings"),
            };
            resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
            x -= 32.0;
        }
    }
}

// ------------------------------------------------------------------ drawing: tabs
impl Ui {
    fn tabs(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &egui::Painter, rect: Rect, state: &mut State, t: f64) {
        let cats = state.categories.clone();
        let name_font = |active: bool| if active { f_semi(13.5) } else { f_reg(13.5) };
        let widths: Vec<f32> = cats
            .iter()
            .map(|c| {
                let active = c.id == state.active_cat;
                let n = state.open_in(&c.id);
                let name_w = if self.rename.as_ref().is_some_and(|(id, _)| *id == c.id) { 90.0 } else { text_width(p, &c.name, name_font(active)) };
                let count_w = if n > 0 { 1.0 + text_width(p, &n.to_string(), f_reg(11.0)) } else { 0.0 };
                11.0 + 22.0 + 7.0 + name_w + 7.0 + count_w + 14.0
            })
            .collect();
        let add_w = 32.0;
        let total = 14.0 + widths.iter().map(|w| w + 8.0).sum::<f32>() + add_w + 15.0;

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
        let mut rects: Vec<(String, Rect)> = vec![];
        egui::ScrollArea::horizontal().id_salt("tabs").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut child, |ui| {
            let (area, _) = ui.allocate_exact_size(Vec2::new(total.max(rect.width()), rect.height()), Sense::hover());
            let mut x = area.left() + 14.0;
            let top = area.top() + 7.0;
            for (i, c) in cats.iter().enumerate() {
                let w = widths[i];
                let active = c.id == state.active_cat;
                // FLIP glide when tabs are reordered
                let x_rel = x - area.left();
                if let Some(prev) = self.tab_prev_x.get(&c.id).copied() {
                    let off = self.tab_offset(&c.id, t);
                    let d = prev - x_rel;
                    if d.abs() > 1.0 {
                        self.tab_glide.insert(c.id.clone(), (d + off, t));
                    }
                }
                self.tab_prev_x.insert(c.id.clone(), x_rel);
                let off = self.tab_offset(&c.id, t);
                let base = Rect::from_min_size(Pos2::new(x, top), Vec2::new(w, 36.0));
                rects.push((c.id.clone(), base));
                let id = ui.id().with(("tab", &c.id));
                let resp = ui.interact(base, id, Sense::click_and_drag());
                let hov = fx::tween(ctx, id.with("h"), resp.hovered() && self.drag_cat.is_none(), 0.2, |v| v);
                let act_t = fx::tween(ctx, id.with("a"), active, 0.2, |v| v);
                let down = resp.is_pointer_button_down_on() && resp.hovered();
                let press = fx::tween(ctx, id.with("p"), down, 0.2, spring);
                let dragging = self.drag_cat.as_deref() == Some(&c.id);
                let emoji_t = fx::tween(ctx, id.with("e"), resp.hovered(), 0.35, spring);
                let mut sc = 1.0 - 0.05 * press;
                let mut alpha = 1.0;
                if dragging {
                    sc *= 0.96;
                    alpha = 0.35;
                }
                let mut tp = p.clone();
                tp.multiply_opacity(alpha);
                let r = Rect::from_center_size(base.center() + Vec2::new(off, 0.0), base.size() * sc);
                let fill = mix(mix(self.palette.panel, self.palette.hover, hov), self.palette.green_soft, act_t);
                tp.rect_filled(r, Rounding::same(12.0), fill);
                let is_dark = self.palette.bg == Palette::dark().bg;
                tp.rect_stroke(r.shrink(0.5), Rounding::same(12.0), Stroke::new(1.0_f32, if is_dark { self.palette.green } else { hex("#D2E7D6") }));
                let cy = r.center().y;
                let icon_c = Pos2::new(r.left() + 11.0 + 11.0, cy);
                icon_at(&tp, ctx, &c.icon, icon_c, 17.0, px_for(ctx, 34.0), (1.0 + 0.18 * emoji_t) * sc, (-8.0f32 * emoji_t).to_radians(), alpha, egui::TextureOptions::LINEAR);
                let nx = r.left() + 11.0 + 22.0 + 7.0;
                if self.rename.as_ref().is_some_and(|(rid, _)| *rid == c.id) {
                    let (rid, mut name) = self.rename.take().unwrap();
                    let er = Rect::from_min_size(Pos2::new(nx, cy - 10.0), Vec2::new(90.0, 20.0));
                    let mut ed = ui.new_child(egui::UiBuilder::new().max_rect(er));
                    let resp_e = ed.add(egui::TextEdit::singleline(&mut name).font(f_semi(13.5)).frame(false).desired_width(90.0).char_limit(24));
                    resp_e.request_focus();
                    let esc = ui.input(|i| i.key_pressed(Key::Escape));
                    let enter = ui.input(|i| i.key_pressed(Key::Enter)) && resp_e.has_focus();
                    let clicked_outside = ui.input(|i| i.pointer.any_pressed()) && !resp_e.hovered();
                    if esc {
                        // cancel rename, discard changes
                    } else if enter || clicked_outside || resp_e.lost_focus() {
                        state.rename_cat(&rid, &name);
                    } else {
                        self.rename = Some((rid, name));
                    }
                } else {
                    let name_col = mix(self.palette.ink2, self.palette.ink, act_t);
                    let nr = txt(&tp, Pos2::new(nx, cy), Align2::LEFT_CENTER, &c.name, name_font(active), name_col);
                    let n = state.open_in(&c.id);
                    if n > 0 {
                        txt(&tp, Pos2::new(nr.right() + 8.0, cy), Align2::LEFT_CENTER, &n.to_string(), f_reg(11.0), self.palette.muted);
                    }
                }
                if resp.double_clicked() {
                    self.rename = Some((c.id.clone(), c.name.clone()));
                } else if resp.clicked() {
                    self.acts.push(Act::SelectCat(c.id.clone()));
                }
                if resp.secondary_clicked() {
                    self.popup = Some((Popup::Cat(c.id.clone()), base.left_bottom() + Vec2::new(0.0, 4.0)));
                    self.popup_t0 = t;
                }
                if resp.drag_started() {
                    self.drag_cat = Some(c.id.clone());
                }
                resp.on_hover_text(lang_t(&self.locale, "list.reorder_hint")).on_hover_cursor(egui::CursorIcon::PointingHand);
                x += w + 8.0;
            }
            // the dashed "+" tab
            let add = Rect::from_min_size(Pos2::new(x, top), Vec2::new(add_w, 36.0));
            let id = ui.id().with("tab-add");
            let resp = ui.interact(add, id, Sense::click());
            let hov = fx::tween(ctx, id.with("h"), resp.hovered(), 0.2, |v| v);
            let press = fx::tween(ctx, id.with("p"), resp.is_pointer_button_down_on() && resp.hovered(), 0.2, spring);
            let r = Rect::from_center_size(add.center(), add.size() * (1.0 - 0.05 * press));
            p.rect_filled(r, Rounding::same(12.0), mix(self.palette.panel, self.palette.hover, hov));
            dashed_round_rect(p, r.shrink(0.5), 12.0, hex("#DDD9D0"));
            draw_plus(p, r.center(), 4.5, 1.4, 0.0, self.palette.muted);
            if resp.on_hover_text(lang_t(&self.locale, "category.new_category")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.acts.push(Act::AddCat);
            }
        });

        // reorder: a green bar shows where the tab will land
        if let Some(dragged) = self.drag_cat.clone() {
            self.drop_hint = None;
            if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
                if let Some((target, r)) = rects.iter().find(|(id, r)| *id != dragged && r.expand2(Vec2::new(4.0, 0.0)).contains(pos)) {
                    self.drop_hint = Some((target.clone(), pos.x > r.center().x));
                }
            }
            if let Some((target, after)) = self.drop_hint.clone() {
                if let Some((_, r)) = rects.iter().find(|(id, _)| *id == target) {
                    let x = if after { r.right() + 5.0 } else { r.left() - 5.0 };
                    p.rect_filled(Rect::from_min_max(Pos2::new(x - 1.5, r.top() + 6.0), Pos2::new(x + 1.5, r.bottom() - 6.0)), Rounding::same(3.0), self.palette.green);
                }
            }
            if ctx.input(|i| i.pointer.any_released()) {
                self.drag_cat = None;
                if let Some((target, after)) = self.drop_hint.take() {
                    let to = state.drop_index(&dragged, &target, after);
                    self.acts.push(Act::MoveCat(dragged, to));
                }
            }
        }
    }

    fn tab_offset(&self, id: &str, t: f64) -> f32 {
        match self.tab_glide.get(id) {
            Some((from, t0)) => from * (1.0 - ease(((t - t0) / 0.38) as f32)),
            None => 0.0,
        }
    }
}

// ------------------------------------------------------------------ drawing: list column
fn has_meta(t: &Task, _today: &str) -> bool {
    t.priority() != Priority::None || !t.subtasks.is_empty() || !t.date().is_empty() || !t.time().is_empty()
}

impl Ui {
    fn list_column(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &egui::Painter, col: Rect, state: &mut State, t: f64) {
        let left = col.left() + 14.0;
        let w = col.width() - 28.0;
        let today_rect = Rect::from_min_size(Pos2::new(left, col.top()), Vec2::new(w, 97.0));
        self.today_card(ctx, p, today_rect, state, t);

        let bottom = col.bottom() - 14.0;
        let footer = Rect::from_min_size(Pos2::new(left, bottom - 74.0), Vec2::new(w, 74.0));
        let add = Rect::from_min_size(Pos2::new(left, footer.top() - 10.0 - 46.0), Vec2::new(w, 46.0));
        let list_rect = Rect::from_min_max(Pos2::new(left, today_rect.bottom() + 10.0), Pos2::new(left + w, add.top() - 8.0));

        // ---- rows
        let today_iso = self.clock.today_iso();
        self.ghosts.retain(|g| t - g.t0 - g.delay as f64 <= 0.3 && g.task.cat_id == state.active_cat);
        let list = state.active_tasks();
        let mut rows: Vec<RowData> = sort_active(&list).into_iter().map(|i| RowData { task: list[i].clone(), ghost: None }).collect();
        let mut ghosts: Vec<&Ghost> = self.ghosts.iter().collect();
        ghosts.sort_by_key(|g| g.index);
        for g in ghosts {
            rows.insert(g.index.min(rows.len()), RowData { task: g.task.clone(), ghost: Some((g.t0, g.delay)) });
        }
        let done_rows: Vec<Task> = sort_done(&list).into_iter().map(|i| list[i].clone()).collect();
        let nothing = list.is_empty() && self.ghosts.is_empty();
        let show_done = state.show_done.unwrap_or(false);
        drop(list);
        let any_ghost = !self.ghosts.is_empty();

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list_rect).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(list_rect.expand2(Vec2::new(6.0, 0.0)).intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt(("tasks", state.active_cat.clone())).auto_shrink([false, false]).show(&mut child, |ui| {
            let content_top = ui.cursor().min.y;
            if nothing {
                self.empty_state(ui, ctx, p, w, "plant", 30.0, &[lang_t(&self.locale, "empty.nothing_here"), lang_t(&self.locale, "empty.add_first_task")], 30.0, t);
                return;
            }
            if rows.is_empty() {
                self.empty_state(ui, ctx, p, w, "check", 22.0, &[lang_t(&self.locale, "empty.all_caught_up")], 18.0, t);
            }
            for (i, r) in rows.iter().enumerate() {
                self.task_row(ui, ctx, p, w, &r.task, i, r.ghost, content_top, any_ghost, &today_iso, t);
            }
            if !done_rows.is_empty() {
                self.done_toggle(ui, ctx, p, w, done_rows.len(), show_done, t);
                if show_done {
                    for (i, task) in done_rows.iter().enumerate() {
                        self.task_row(ui, ctx, p, w, task, i, None, content_top, any_ghost, &today_iso, t);
                    }
                }
            }
            ui.add_space(4.0);
        });

        self.add_form(ui, ctx, p, add, t);
        self.footer(ui, ctx, p, footer, state.stats().all_done, t);

        // finished one-shot animations
        self.pops.retain(|_, t0| t - *t0 < 0.5);
        self.bursts.retain(|_, (t0, _)| t - *t0 < 0.7);
        self.swaps.retain(|_, t0| t - *t0 < 0.5);
        self.glide.retain(|_, (_, t0)| t - *t0 < 0.5);
        self.tab_glide.retain(|_, (_, t0)| t - *t0 < 0.45);
    }

    fn today_card(&mut self, ctx: &egui::Context, p: &egui::Painter, r: Rect, state: &State, t: f64) {
        p.rect_filled(r, Rounding::same(14.0), self.palette.panel);
        p.rect_stroke(r.shrink(0.5), Rounding::same(14.0), Stroke::new(1.0_f32, self.palette.line_soft));
        let st = state.stats();
        let (greet, _) = greeting(&self.locale, self.clock.hour);
        let h = self.clock.hour;
        let icon = if h < 12 { "sun" } else if h < 17 { "sun-behind-cloud" } else { "moon1" };
        let ic = Pos2::new(r.left() + 16.0 + 17.0, r.top() + 36.0);
        icon_at(p, ctx, icon, ic, 28.0, 0, 1.0, 0.0, 1.0, egui::TextureOptions::NEAREST);
        let tx = r.left() + 16.0 + 34.0 + 12.0;
        txt(p, Pos2::new(tx, r.top() + 27.0), Align2::LEFT_CENTER, greet, f_semi(18.0), self.palette.ink);
        let sub = if st.total > 0 { lang_tr(&self.locale, "stats.completed", &[("n", &st.done.to_string()), ("total", &st.total.to_string())]) } else { lang_t(&self.locale, "stats.no_tasks").to_string() };
        txt(p, Pos2::new(tx, r.top() + 49.0), Align2::LEFT_CENTER, &sub, f_reg(12.0), self.palette.muted);

        // progress bar: the fill springs to its new width
        let target = st.pct as f32;
        if self.pct_shown.1.is_nan() {
            self.pct_shown = (0.0, target, t);
        } else if (self.pct_shown.1 - target).abs() > 0.01 {
            let cur = self.pct_now(t);
            self.pct_shown = (cur, target, t);
        }
        let shown = self.pct_now(t);
        let bar = Rect::from_min_size(Pos2::new(r.left() + 16.0, r.top() + 75.0 - 4.0), Vec2::new(r.width() - 32.0 - 12.0 - 32.0, 8.0));
        p.rect_filled(bar, Rounding::same(4.0), self.palette.track);
        let fw = (bar.width() * shown / 100.0).max(0.0);
        if fw > 0.5 {
            let fill = Rect::from_min_size(bar.min, Vec2::new(fw.min(bar.width()), 8.0));
            gradient_round_rect(p, fill, 4.0, hex("#8CC79A"), self.palette.green, 1.0, Vec2::new(1.0, 0.0));
            // shimmer: a soft highlight sweeps across the fill during the first 60 % of each 2.8 s
            let cyc = fx::phase(t, 2.8, 0.0);
            if cyc < 0.6 {
                let e = fx::bezier(0.25, 0.1, 0.25, 1.0, cyc / 0.6);
                let x0 = fill.left() + fill.width() * fx::lerp(-1.0, 1.0, e);
                let band = Rect::from_min_size(Pos2::new(x0, fill.top()), Vec2::new(fill.width(), fill.height()));
                let clip = p.with_clip_rect(fill.intersect(p.clip_rect()));
                let c0 = Color32::from_white_alpha(0);
                let c1 = Color32::from_white_alpha(140);
                let mut mesh = egui::epaint::Mesh::default();
                let xs = [band.left(), band.center().x, band.right()];
                for (k, xv) in xs.iter().enumerate() {
                    let col = if k == 1 { c1 } else { c0 };
                    mesh.vertices.push(egui::epaint::Vertex { pos: Pos2::new(*xv, band.top()), uv: egui::epaint::WHITE_UV, color: col });
                    mesh.vertices.push(egui::epaint::Vertex { pos: Pos2::new(*xv, band.bottom()), uv: egui::epaint::WHITE_UV, color: col });
                }
                mesh.indices.extend_from_slice(&[0, 1, 2, 1, 2, 3, 2, 3, 4, 3, 4, 5]);
                clip.add(Shape::mesh(mesh));
            }
        }
        txt(p, Pos2::new(r.right() - 16.0, r.top() + 75.0), Align2::RIGHT_CENTER, &format!("{}%", st.pct), f_semi(12.0), self.palette.ink2);
    }

    fn pct_now(&self, t: f64) -> f32 {
        let (from, to, t0) = self.pct_shown;
        fx::lerp(from, to, spring(((t - t0) / 0.6) as f32))
    }

    fn empty_state(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &egui::Painter, w: f32, icon: &str, icon_size: f32, lines: &[&str], pad: f32, t: f64) {
        let h = pad + icon_size + 12.0 + lines.len() as f32 * 20.0 + pad;
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        let seen = *self.row_seen.entry(format!("empty:{icon}")).or_insert(t);
        let e = ease(((t - seen) / 0.5) as f32);
        let mut pp = p.clone();
        pp.set_opacity(e.min(1.0));
        icon_at(&pp, ctx, icon, Pos2::new(r.center().x, r.top() + pad + icon_size / 2.0 + (1.0 - e) * 8.0), icon_size, 0, 1.0, 0.0, 1.0, egui::TextureOptions::NEAREST);
        for (i, l) in lines.iter().enumerate() {
            txt(&pp, Pos2::new(r.center().x, r.top() + pad + icon_size + 12.0 + 10.0 + i as f32 * 19.5), Align2::CENTER_CENTER, l, f_reg(13.0), self.palette.muted);
        }
    }

    fn done_toggle(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &egui::Painter, w: f32, n: usize, open: bool, t: f64) {
        ui.add_space(8.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 31.0), Sense::hover());
        ui.add_space(2.0);
        let seen = *self.row_seen.entry("done-toggle".into()).or_insert(t);
        let e = ease(((t - seen) / 0.35) as f32);
        let mut pp = p.clone();
        pp.set_opacity(e);
        let id = ui.id().with("done-toggle");
        let resp = ui.interact(r, id, Sense::click());
        let hov = fx::tween(ctx, id.with("h"), resp.hovered(), 0.15, |v| v);
        let r = r.translate(Vec2::new(0.0, (1.0 - e) * 8.0));
        pp.rect_filled(r, Rounding::same(9.0), fade(self.palette.hover, hov));
        let col = mix(self.palette.muted, self.palette.ink2, hov);
        let rot = fx::tween(ctx, id.with("o"), open, 0.3, spring);
        draw_chevron(&pp, Pos2::new(r.left() + 8.0 + 7.0, r.center().y), 14.0, rot * std::f32::consts::FRAC_PI_2, 1.3, col);
        let label = txt(&pp, Pos2::new(r.left() + 8.0 + 14.0 + 6.0, r.center().y), Align2::LEFT_CENTER, lang_t(&self.locale, "status.done"), f_semi(12.5), col);
        let ns = n.to_string();
        let nw = text_width(&pp, &ns, f_reg(11.0));
        let badge = Rect::from_min_size(Pos2::new(label.right() + 6.0, r.center().y - 9.0), Vec2::new(nw + 14.0, 18.0));
        pp.rect_filled(badge, Rounding::same(9.0), mix(self.palette.hover, hex("#EAE7E0"), hov));
        txt(&pp, badge.center(), Align2::CENTER_CENTER, &ns, f_reg(11.0), col);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.acts.push(Act::ToggleShowDone);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn task_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, _p: &egui::Painter, w: f32, task: &Task, i: usize, ghost: Option<(f64, f32)>, content_top: f32, any_ghost: bool, today_iso: &str, t: f64) {
        let id_s = task.id.clone();
        let meta = has_meta(task, today_iso);
        let full_h = if meta { 61.0 } else { 41.0 };
        // leaving: the row fades, slides right and collapses
        let leave = match ghost {
            Some((t0, delay)) => ease(((t - t0 - delay as f64) / 0.28).clamp(0.0, 1.0) as f32),
            None => 0.0,
        };
        let h = (full_h + 2.0) * (1.0 - leave);
        let (slot, _) = ui.allocate_exact_size(Vec2::new(w, h.max(0.0)), Sense::hover());
        if h < 1.0 {
            return;
        }
        let layout = Rect::from_min_size(slot.min, Vec2::new(w, full_h));

        // enter animation (taskIn): only for rows not seen yet
        let seen = *self.row_seen.entry(id_s.clone()).or_insert(t + i as f64 * 0.035);
        let en = ease(((t - seen) / 0.42).clamp(0.0, 1.0) as f32);
        // FLIP glide: rows that moved because of a re-sort slide from their old spot
        let y_c = layout.top() - content_top;
        if let Some(prev) = self.row_prev_y.get(&id_s).copied() {
            let d = prev - y_c;
            if d.abs() > 1.0 && !any_ghost && ghost.is_none() {
                let cur = self.glide_offset(&id_s, t);
                self.glide.insert(id_s.clone(), (d + cur, t));
            }
        }
        self.row_prev_y.insert(id_s.clone(), y_c);
        let gl = self.glide_offset(&id_s, t);

        let off = Vec2::new(24.0 * leave, (1.0 - en) * 8.0 + gl);
        let alpha = en * (1.0 - leave);
        let r = layout.translate(off);
        let mut rp = ui.painter().clone();
        rp.multiply_opacity(alpha);

        let id = ui.id().with(("row", &id_s));
        let live = ghost.is_none();
        let resp = ui.interact(layout, id, if live { Sense::click() } else { Sense::hover() });
        let hovered = live && pointer_in(ctx, layout) && self.popup.is_none() && ctx.input(|i| i.pointer.hover_pos()).is_some();
        let selected = self.open_id.as_deref() == Some(&id_s);
        let hov = fx::tween(ctx, id.with("h"), hovered, 0.18, |v| v);
        if selected {
            rp.rect_filled(r, Rounding::same(12.0), self.palette.sel);
            rp.rect_stroke(r.shrink(0.5), Rounding::same(12.0), Stroke::new(1.0_f32, if self.palette.bg == Palette::dark().bg { self.palette.line } else { hex("#D8E5F8") }));
        } else if hov > 0.0 {
            rp.rect_filled(r, Rounding::same(12.0), fade(self.palette.hover, hov));
        }

        let done = task.status == Status::Done;
        let cy = r.center().y;
        // ---- checkbox
        let chk_c = Pos2::new(r.left() + 12.0 + 10.0, cy);
        let chk_hit = Rect::from_center_size(chk_c, Vec2::splat(22.0));
        let chk = ui.interact(chk_hit, id.with("chk"), if live { Sense::click() } else { Sense::hover() });
        let chk_h = fx::tween(ctx, id.with("chkh"), chk.hovered() && live, 0.25, spring);
        let done_t = fx::tween(ctx, id.with("done"), done, 0.2, |v| v);
        let tick_t = fx::tween(ctx, id.with("tick"), done, 0.3, ease);
        let mut sc = 1.0 + 0.08 * chk_h;
        if let Some(t0) = self.pops.get(&id_s) {
            let q = ((t - t0) / 0.4) as f32;
            if (0.0..1.0).contains(&q) {
                sc *= if q < 0.4 { fx::lerp(1.0, 1.3, spring(q / 0.4)) } else { fx::lerp(1.3, 1.0, spring((q - 0.4) / 0.6)) };
            }
        }
        let box_r = Rect::from_center_size(chk_c, Vec2::splat(20.0 * sc));
        rp.rect_filled(box_r, Rounding::same(6.0 * sc), mix(self.palette.panel, self.palette.green, done_t));
        rp.rect_stroke(box_r.shrink(0.8), Rounding::same(6.0 * sc), Stroke::new(1.6_f32, if self.palette.bg == Palette::dark().bg {
            mix(mix(self.palette.line_soft, self.palette.green, chk_h.clamp(0.0, 1.0)), self.palette.green, done_t)
        } else {
            mix(mix(hex("#CFCBC2"), self.palette.green, chk_h.clamp(0.0, 1.0)), self.palette.green, done_t)
        }));
        draw_tick(&rp, chk_c, 13.0 * sc, tick_t, 1.7 * sc, Color32::WHITE);
        if let Some((t0, seed)) = self.bursts.get(&id_s).copied() {
            let q = ((t - t0) / 0.6) as f32;
            if (0.0..1.0).contains(&q) {
                let e = ease(q);
                let colors = ["#8CC79A", "#F2A7BB", "#F6C86B", "#9CC3F0", "#5DA271", "#C5A8F0"];
                for k in 0..8 {
                    let jitter = ((seed.wrapping_mul(2654435761).wrapping_add(k * 40503) >> 7) % 1000) as f32 / 1000.0 * 20.0;
                    let a = (k as f32 * 45.0 + jitter).to_radians();
                    let pos = chk_c + Vec2::new(a.sin(), -a.cos()) * 18.0 * e;
                    rp.circle_filled(pos, 2.5 * (1.0 - 0.7 * e), fade(hex(colors[k as usize % 6]), 1.0 - e));
                }
            }
        }

        // ---- right side: status pill (shifts left when the delete button slides in)
        let del_t = fx::tween(ctx, id.with("del"), hovered, 0.2, ease);
        let st = task.status;
        let (pbg, pfg, pdot) = status_colors(&self.palette, st);
        let pill_text = st.label(&self.locale);
        let pw = 8.0 + 7.0 + 6.0 + text_width(&rp, pill_text, f_reg(12.0)) + 9.0;
        let pill_right = r.right() - 12.0 - 32.0 * del_t;
        let pill = Rect::from_min_size(Pos2::new(pill_right - pw, cy - 12.0), Vec2::new(pw, 24.0));
        let pill_id = id.with("pill");
        let pill_resp = ui.interact(pill, pill_id, if live { Sense::click() } else { Sense::hover() });
        let ph = fx::tween(ctx, pill_id.with("h"), pill_resp.hovered() && live, 0.2, spring);
        let pd = fx::tween(ctx, pill_id.with("d"), pill_resp.is_pointer_button_down_on() && pill_resp.hovered(), 0.2, spring);
        let mut ps = 1.0 + 0.04 * ph - 0.09 * pd;
        if let Some(t0) = self.swaps.get(&id_s) {
            let q = ((t - t0) / 0.4) as f32;
            if (0.0..1.0).contains(&q) {
                ps *= if q < 0.4 { fx::lerp(1.0, 1.3, spring(q / 0.4)) } else { fx::lerp(1.3, 1.0, spring((q - 0.4) / 0.6)) };
            }
        }
        let mut pp = rp.clone();
        if done {
            pp.multiply_opacity(0.8);
        }
        let pr = Rect::from_center_size(pill.center(), pill.size() * ps);
        if ph > 0.0 {
            pp.rect_stroke(pr.expand(1.5 * ph), Rounding::same(8.5), Stroke::new(3.0 * ph, Color32::from_black_alpha(8)));
        }
        pp.rect_filled(pr, Rounding::same(7.0), pbg);
        let dot_c = Pos2::new(pr.left() + 8.0 + 3.5 * ps, pr.center().y);
        if st == Status::Progress {
            let q = fx::phase(t, 1.6, 0.0);
            let k = if q < 0.5 { q * 2.0 } else { (1.0 - q) * 2.0 };
            let k = fx::ease_in_out(k);
            pp.circle_filled(dot_c, 3.5 + 4.0 * k, fade(Color32::from_rgb(62, 123, 214), 0.45 * (1.0 - k)));
        }
        pp.circle_filled(dot_c, 3.5 * ps, pdot);
        txt(&pp, Pos2::new(pr.left() + (8.0 + 7.0 + 6.0) * ps, pr.center().y), Align2::LEFT_CENTER, pill_text, f_reg(12.0 * ps), pfg);

        // ---- delete button
        let del_r = Rect::from_min_size(Pos2::new(r.right() - 12.0 - 24.0, cy - 12.0), Vec2::splat(24.0));
        let del_resp = ui.interact(del_r, id.with("del-hit"), if live && del_t > 0.6 { Sense::click() } else { Sense::hover() }).on_hover_cursor(egui::CursorIcon::PointingHand);
        if del_t > 0.01 {
            let dh = fx::tween(ctx, id.with("delh"), del_resp.hovered() && live, 0.15, |v| v);
            let mut dp = rp.clone();
            dp.multiply_opacity(del_t);
            dp.rect_filled(del_r, Rounding::same(7.0), fade(self.palette.pink_soft, dh));
            draw_x(&dp, del_r.center(), 13.0, 1.1, mix(self.palette.muted, self.palette.ink, dh));
        }

        // ---- title and meta
        let tx = r.left() + 12.0 + 20.0 + 12.0;
        let max_w = (pill.left() - 12.0 - tx).max(20.0);
        let title_cy = if meta { r.top() + 21.0 } else { cy };
        let tcol = mix(self.palette.ink, self.palette.muted, fx::tween(ctx, id.with("tc"), done, 0.3, |v| v));
        let title = ellipsize(&rp, &task.title, f_reg(14.0), max_w);
        let tr = txt(&rp, Pos2::new(tx, title_cy), Align2::LEFT_CENTER, &title, f_reg(14.0), tcol);
        let strike = fx::tween(ctx, id.with("strike"), done, 0.35, ease);
        if strike > 0.001 {
            let y = title_cy + 1.0;
            rp.line_segment([Pos2::new(tx, y), Pos2::new(tx + tr.width() * strike, y)], Stroke::new(1.4_f32, self.palette.muted));
        }
        if meta {
            let my = r.top() + 42.0;
            let mut mx = tx;
            let mp = rp.with_clip_rect(rp.clip_rect().intersect(Rect::from_min_max(Pos2::new(tx, r.top()), Pos2::new(pill.left() - 8.0, r.bottom()))));
            // priority . subtasks . date . time, each separated by a grayed-out bullet
            let sep_col = hex("#CFCBC2");
            let mut first = true;
            let mut lead = |mx: &mut f32| {
                if !first {
                    *mx = txt(&mp, Pos2::new(*mx, my), Align2::LEFT_CENTER, " \u{2022} ", f_reg(11.5), sep_col).right();
                }
                first = false;
            };
            let pr_ = task.priority();
            if pr_ != Priority::None {
                lead(&mut mx);
                mp.circle_filled(Pos2::new(mx + 3.5, my), 3.5, rgb(pr_.color()));
                mx = txt(&mp, Pos2::new(mx + 7.0 + 4.0, my), Align2::LEFT_CENTER, pr_.label(&self.locale), f_reg(11.5), self.palette.muted).right();
            }
            if !task.subtasks.is_empty() {
                lead(&mut mx);
                draw_subtick(&mp, Pos2::new(mx + 6.0, my), 12.0, self.palette.muted);
                let st_ = format!("{}/{}", task.subtasks.iter().filter(|x| x.done).count(), task.subtasks.len());
                mx = txt(&mp, Pos2::new(mx + 12.0 + 4.0, my), Align2::LEFT_CENTER, &st_, f_reg(11.5), self.palette.muted).right();
            }
            if !task.date().is_empty() {
                lead(&mut mx);
                let ds = fmt_date_short(&self.date_fmt, &self.locale, task.date(), self.clock.date);
                mx = txt(&mp, Pos2::new(mx, my), Align2::LEFT_CENTER, &ds, f_reg(11.5), self.palette.muted).right();
            }
            if !task.time().is_empty() {
                lead(&mut mx);
                let ts = fmt_time(&self.date_fmt, &self.locale, task.time());
                txt(&mp, Pos2::new(mx, my), Align2::LEFT_CENTER, &ts, f_reg(11.5), self.palette.muted);
            }
        }

        if live {
            if del_resp.clicked() && del_t > 0.6 {
                self.acts.push(Act::Delete(id_s.clone()));
            } else if chk.clicked() {
                self.acts.push(Act::Toggle(id_s.clone()));
            } else if pill_resp.clicked() {
                self.popup = Some((Popup::Status(id_s.clone()), pill.left_bottom() + Vec2::new(0.0, 4.0)));
                self.popup_t0 = t;
            } else if resp.clicked() {
                self.acts.push(Act::Open(id_s.clone()));
            }
            if resp.secondary_clicked() {
                let pos = ctx.input(|i| i.pointer.interact_pos()).unwrap_or(r.center());
                self.popup = Some((Popup::Task(id_s.clone()), pos));
                self.popup_t0 = t;
            }
            pill_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            chk.on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    }

    fn glide_offset(&self, id: &str, t: f64) -> f32 {
        match self.glide.get(id) {
            Some((from, t0)) => from * (1.0 - ease(((t - t0) / 0.42) as f32)),
            None => 0.0,
        }
    }
}

// ------------------------------------------------------------------ drawing: add form, footer, toast
impl Ui {
    fn add_form(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &egui::Painter, r: Rect, _t: f64) {
        let id = ui.id().with("add-form");
        let f = fx::tween(ctx, id.with("f"), self.add_focus, 0.2, |v| v);
        let fs = fx::tween(ctx, id.with("fs"), self.add_focus, 0.3, spring);
        p.rect_filled(r, Rounding::same(12.0), self.palette.panel);
        if f > 0.0 {
            p.rect_stroke(r.expand(2.0), Rounding::same(14.0), Stroke::new(4.0_f32, fade(Color32::from_rgba_unmultiplied(93, 162, 113, 26), f)));
        }
        p.rect_stroke(r.shrink(0.5), Rounding::same(12.0), Stroke::new(1.0_f32, mix(self.palette.line, hex("#CFE0CF"), f)));
        draw_plus(p, Pos2::new(r.left() + 14.0 + 6.0, r.center().y), 5.2, 1.5, std::f32::consts::FRAC_PI_2 * fs, mix(self.palette.muted, self.palette.green, f));
        // ↵ hint, visible while typing
        let hint_w = 22.0;
        let hint = Rect::from_center_size(Pos2::new(r.right() - 14.0 - hint_w / 2.0, r.center().y), Vec2::new(hint_w, 18.0));
        let mut hp = p.clone();
        hp.multiply_opacity(f);
        hp.rect_stroke(hint, Rounding::same(5.0), Stroke::new(1.0_f32, self.palette.line));
        {
            // the return-key glyph, drawn so it never depends on a font
            let c = hint.center();
            let st = Stroke::new(1.2_f32, self.palette.muted);
            hp.add(Shape::line(vec![c + Vec2::new(4.0, -3.5), c + Vec2::new(4.0, 1.5), c + Vec2::new(-3.5, 1.5)], st));
            hp.add(Shape::line(vec![c + Vec2::new(-1.0, -1.2), c + Vec2::new(-3.8, 1.5), c + Vec2::new(-1.0, 4.2)], st));
        }
        let input = Rect::from_min_max(Pos2::new(r.left() + 14.0 + 12.0 + 10.0, r.top() + 4.0), Pos2::new(hint.left() - 8.0, r.bottom() - 4.0));
        let mut ed = ui.new_child(egui::UiBuilder::new().max_rect(input).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let resp = ed.add(
            egui::TextEdit::singleline(&mut self.add_input)
                .font(f_reg(14.0))
                .hint_text(RichText::new(lang_t(&self.locale, "dialog.add_task")).color(self.palette.muted))
                .frame(false)
                .desired_width(input.width())
                .char_limit(200),
        );
        if self.focus_add {
            resp.request_focus();
            self.focus_add = false;
        }
        self.add_focus = resp.has_focus();
        if resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            let v = todo_app::js::js_trim(&self.add_input).to_string();
            if !v.is_empty() {
                self.acts.push(Act::AddTask(v));
                self.add_input.clear();
            }
            resp.request_focus();
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &egui::Painter, r: Rect, all_done: bool, t: f64) {
        let idx = scene_index(local_day(self.clock.now_ms, self.clock.tz_offset_min), self.scene_offset);
        if idx != self.last_scene {
            self.scene_prev = self.last_scene;
            self.last_scene = idx;
            self.scene_swap_t = t;
        }
        let sc = &SCENES[idx];
        let id = ui.id().with("footer");
        let resp = ui.interact(r, id, Sense::click());
        gradient_round_rect(p, r, 14.0, rgb(sc.bg.0), rgb(sc.bg.1), 1.0, Vec2::new(1.0, 1.0));
        let clip = p.with_clip_rect(r.intersect(p.clip_rect()));

        // art: fades and pops in when the scene switches, otherwise sits still
        let swap = ((t - self.scene_swap_t) / 0.6) as f32;
        let (sw_alpha, sw_dy, sw_sc) = if (0.0..1.0).contains(&swap) {
            let e = spring(swap);
            (e.clamp(0.0, 1.0), (1.0 - e) * 6.0, fx::lerp(0.9, 1.0, e))
        } else {
            (1.0, 0.0, 1.0)
        };
        let art_rect = Rect::from_min_size(Pos2::new(r.left() + 16.0, r.top() + 10.0), Vec2::splat(54.0));
        let art_pivot = art_rect.min + Vec2::new(27.0, 48.6);
        let px = px_for(ctx, 54.0);
        let scene_name = art::SCENE_ART[idx];
        if let Some(tex) = svg_texture(ctx, scene_name, icons_svg(scene_name), px, egui::TextureOptions::NEAREST) {
            fx::paint_tex_pivot(&clip, tex.id(), art_rect, art_pivot, 0.0, Vec2::new(0.0, sw_dy), Vec2::splat(sw_sc), fade(Color32::WHITE, sw_alpha));
        }

        // text (hand-written, tilted)
        let lines = if all_done {
            [lang_t(&self.locale, "scene.all_done.title"), lang_t(&self.locale, "scene.all_done.subtitle")]
        } else {
            let (t_key, s_key) = match sc.name {
                "sprout" => ("scene.sprout.title", "scene.sprout.subtitle"),
                "sunny" => ("scene.sunny.title", "scene.sunny.subtitle"),
                "coffee" => ("scene.coffee.title", "scene.coffee.subtitle"),
                "night" => ("scene.night.title", "scene.night.subtitle"),
                "cactus" => ("scene.cactus.title", "scene.cactus.subtitle"),
                "peaks" => ("scene.peaks.title", "scene.peaks.subtitle"),
                "tulip" => ("scene.tulip.title", "scene.tulip.subtitle"),
                _ => ("scene.sprout.title", "scene.sprout.subtitle"),
            };
            [lang_t(&self.locale, t_key), lang_t(&self.locale, s_key)]
        };
        let ink = rgb(sc.ink);
        let tw = lines.iter().map(|l| text_width(p, l, f_hand(14.0))).fold(0.0, f32::max);
        let block_c = Pos2::new(art_rect.right() + 12.0 + tw / 2.0, r.center().y);
        let tq = (((t - self.scene_swap_t) - 0.06) / 0.6) as f32;
        let (t_alpha, t_dy) = if (0.0..1.0).contains(&tq) { (spring(tq).clamp(0.0, 1.0), (1.0 - spring(tq)) * 6.0) } else if tq < 0.0 { (0.0, 6.0) } else { (1.0, 0.0) };
        let ang = (-3.0f32).to_radians();
        let (sn, cs) = ang.sin_cos();
        for (k, line) in lines.iter().enumerate() {
            let lw = text_width(p, line, f_hand(14.0));
            let local = Vec2::new(-tw / 2.0 + lw / 2.0, (k as f32 - 0.5) * 21.0);
            let rot = Vec2::new(local.x * cs - local.y * sn, local.x * sn + local.y * cs);
            text_rotated(&clip, block_c + rot + Vec2::new(0.0, t_dy), line, f_hand(14.0), fade(ink, t_alpha), ang);
        }

        // the mark crossfades while the rest of the scene switches
        let mark_c = Pos2::new(r.right() - 16.0 - 9.0, r.center().y);
        let mark_q = ((t - self.scene_swap_t) / 0.6).clamp(0.0, 1.0) as f32;
        if mark_q < 1.0 && self.scene_prev != idx {
            icon_at(&clip, ctx, SCENES[self.scene_prev].mark, mark_c, 18.0, 0, 1.0, 0.0, 1.0 - mark_q, egui::TextureOptions::NEAREST);
        }
        icon_at(&clip, ctx, sc.mark, mark_c, 18.0, 0, 1.0, 0.0, mark_q, egui::TextureOptions::NEAREST);

        for h in &self.hearts {
            let q = ((t - h.t0) / 1.4) as f32;
            if (0.0..1.0).contains(&q) {
                let e = ease(q);
                icon_at(&clip, ctx, h.icon, Pos2::new(r.left() + h.x, r.bottom() - 8.0 - h.size / 2.0 - 50.0 * e), h.size, 0, 1.0 + 0.3 * e, 0.0, 1.0 - e, egui::TextureOptions::NEAREST);
            }
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.scene_offset += 1;
        }
    }

    fn toast_ui(&mut self, ctx: &egui::Context, card: Rect, t: f64) {
        if self.toast.as_ref().is_some_and(|x| Instant::now() > x.until) {
            self.toast = None;
        }
        let Some(tt) = &self.toast else { return };
        let q = ((t - tt.t0) / 0.3) as f32;
        let e = spring(q);
        let a = ((t - tt.t0) / 0.2).clamp(0.0, 1.0) as f32;
        let (text, has_undo) = (tt.text.clone(), tt.undo.is_some());
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("toast-layer"));
        let p = egui::Painter::new(ctx.clone(), layer, ctx.screen_rect());
        let tw = text_width(&p, &text, f_reg(12.5));
        let uw = if has_undo { 12.0 + text_width(&p, lang_t(&self.locale, "toast.undo"), f_semi(12.5)) } else { 0.0 };
        let w = 14.0 + tw + uw + 12.0;
        let r = Rect::from_center_size(Pos2::new(card.center().x, ctx.screen_rect().bottom() - 26.0 - 18.0 + (1.0 - e) * 20.0), Vec2::new(w, 36.0));
        let mut pp = p.clone();
        pp.set_opacity(a);
        pp.rect_filled(r, Rounding::same(10.0), hex("#1A1A1A"));
        txt(&pp, Pos2::new(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, &text, f_reg(12.5), Color32::WHITE);
        if has_undo {
            let ur = Rect::from_min_max(Pos2::new(r.right() - 12.0 - (uw - 12.0) - 4.0, r.top()), Pos2::new(r.right() - 8.0, r.bottom()));
            txt(&pp, Pos2::new(ur.left() + 4.0, r.center().y), Align2::LEFT_CENTER, lang_t(&self.locale, "toast.undo"), f_semi(12.5), hex("#9FD2AC"));
            let resp = egui::Area::new(egui::Id::new("toast-undo")).order(egui::Order::Tooltip).fixed_pos(ur.min).show(ctx, |ui| ui.allocate_exact_size(ur.size(), Sense::click()).1);
            if resp.inner.clicked() {
                self.acts.push(Act::UndoLast);
            }
        }
    }
}

// ------------------------------------------------------------------ drawing: detail panel
/// Distance from the glyph origin to the first inked pixel of `s` (the font's left side bearing).
/// Used to align the *visible* left edge of differently sized texts.
fn ink_bearing(ui: &egui::Ui, s: &str, font: FontId) -> f32 {
    let g = ui.fonts(|f| f.layout_no_wrap(s.to_string(), font, Color32::WHITE));
    g.rows.first().and_then(|r| r.glyphs.first()).filter(|gl| !gl.uv_rect.is_nothing()).map_or(0.0, |gl| gl.uv_rect.offset.x.max(0.0))
}

/// Left edge of a property icon's ink, in its 24-unit grid (includes half the stroke width).
fn prop_icon_ink_left(kind: u8) -> f32 {
    if kind == 3 { 4.2 } else { 2.7 }
}

fn prop_icon(p: &egui::Painter, kind: u8, c: Pos2, col: Color32) {
    let k = 17.0 / 24.0;
    let at = |x: f32, y: f32| c + Vec2::new((x - 12.0) * k, (y - 12.0) * k);
    let st = Stroke::new(1.6 * k, col);
    match kind {
        0 => {
            p.circle_stroke(at(12.0, 12.0), 8.5 * k, st);
            // right half filled at 35 %
            let mut pts = vec![];
            for i in 0..=16 {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 16.0;
                pts.push(at(12.0 + 8.5 * a.cos(), 12.0 + 8.5 * a.sin()));
            }
            p.add(Shape::convex_polygon(pts, fade(col, 0.35), Stroke::NONE));
        }
        1 => {
            p.rect_stroke(Rect::from_min_max(at(3.5, 5.0), at(20.5, 20.0)), Rounding::same(3.0 * k), st);
            p.line_segment([at(3.5, 10.0), at(20.5, 10.0)], st);
            p.line_segment([at(8.0, 3.0), at(8.0, 7.0)], st);
            p.line_segment([at(16.0, 3.0), at(16.0, 7.0)], st);
        }
        2 => {
            p.circle_stroke(at(12.0, 12.0), 8.5 * k, st);
            p.add(Shape::line(vec![at(12.0, 7.5), at(12.0, 12.0), at(15.0, 14.0)], st));
        }
        3 => {
            p.add(Shape::line(vec![at(5.0, 21.0), at(5.0, 4.0)], st));
            p.add(Shape::line(vec![at(5.0, 4.0), at(16.0, 4.0), at(14.0, 8.0), at(16.0, 12.0), at(5.0, 12.0)], st));
        }
        _ => {
            p.add(Shape::closed_line(vec![at(3.5, 12.5), at(3.5, 4.5), at(11.5, 4.5), at(20.5, 13.5), at(12.5, 21.5)], st));
            p.circle_filled(at(8.0, 9.0), 1.2 * k, col);
        }
    }
}

impl Ui {
    #[allow(clippy::too_many_arguments)]
    fn detail_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &egui::Painter, col: Rect, side: Side, state: &mut State, id: &str, open_p: f32, t: f64) {
        if state.task(id).is_none() {
            return;
        }
        let e = ease(open_p);
        let dx = (1.0 - e) * if side == Side::Left { 16.0 } else { -16.0 };
        let col = col.translate(Vec2::new(dx, 0.0));
        let mut dp = p.clone();
        dp.multiply_opacity(e);
        let round = if side == Side::Left { Rounding { nw: 0.0, ne: 14.0, sw: 17.0, se: 0.0 } } else { Rounding { nw: 14.0, ne: 0.0, sw: 0.0, se: 17.0 } };
        dp.rect_filled(col, round, self.palette.panel);
        {
            // inner edge + rounded top corner + top edge (the other edges sit on the card's own border)
            let r = 14.0_f32 - 0.5;
            let (ex, tx) = if side == Side::Left { (col.right() - 0.5, col.left()) } else { (col.left() + 0.5, col.right()) };
            let dir = if side == Side::Left { -1.0 } else { 1.0 };
            let top = col.top() + 0.5;
            let mut pts = vec![Pos2::new(ex, col.bottom())];
            let (cx, cy) = (ex + dir * r, top + r);
            for i in 0..=12 {
                let a = (i as f32 / 12.0) * std::f32::consts::FRAC_PI_2;
                // from the vertical edge (angle 0) around to the top edge
                pts.push(Pos2::new(cx - dir * r * a.cos(), cy - r * a.sin()));
            }
            pts.push(Pos2::new(tx, top));
            dp.add(Shape::line(pts, Stroke::new(1.0_f32, self.palette.line_soft)));
        }
        let today = self.clock.date;
        let today_iso = self.clock.today_iso();
        let style = self.date_style;

        // ---- head: title + more + close
        let left = col.left() + 22.0;
        let right = col.right() - 20.0;
        let btn_y = col.top() + 16.0;
        let close_r = Rect::from_min_size(Pos2::new(col.right() - 12.0 - 30.0, btn_y), Vec2::splat(30.0));
        let more_r = Rect::from_min_size(Pos2::new(close_r.left() - 2.0 - 30.0, btn_y), Vec2::splat(30.0));
        for (k, r) in [(0, more_r), (1, close_r)] {
            let bid = ui.id().with(("dbtn", k));
            let resp = ui.interact(r, bid, Sense::click());
            let hov = fx::tween(ctx, bid.with("h"), resp.hovered(), 0.15, |v| v);
            let down = fx::tween(ctx, bid.with("p"), pressed_in(ctx, r) && resp.hovered(), 0.15, spring);
            dp.rect_filled(r, Rounding::same(8.0), fade(self.palette.hover, hov));
            let c = mix(self.palette.ink2, self.palette.ink, hov);
            if k == 0 {
                draw_dots3(&dp, r.center(), 16.0 * (1.0 - 0.1 * down), c);
            } else {
                draw_x(&dp, r.center(), 16.0 * (1.0 - 0.1 * down), 1.35, c);
            }
            if resp.clicked() {
                if k == 0 {
                    self.popup = Some((Popup::Task(id.to_string()), r.left_bottom() + Vec2::new(0.0, 4.0)));
                    self.popup_t0 = t;
                } else {
                    self.acts.push(Act::CloseDetail);
                }
            }
            resp.on_hover_text(if k == 0 { lang_t(&self.locale, "dialog.more") } else { lang_t(&self.locale, "dialog.close") }).on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        let title_text = state.task(id).map(|x| x.title.clone()).unwrap_or_default();
        let title_probe = if title_text.is_empty() { lang_t(&self.locale, "dialog.untitled").to_string() } else { title_text };
        let title_b = ink_bearing(ui, &title_probe, f_bold(20.0));
        let title_r = Rect::from_min_max(Pos2::new(left - title_b, col.top() + 16.0), Pos2::new(more_r.left() - 4.0, col.top() + 16.0 + 40.0));
        let mut tui = ui.new_child(egui::UiBuilder::new().max_rect(title_r).layout(egui::Layout::top_down(egui::Align::Min)));
        let mut title_h = 28.0;
        {
            let task = state.task_mut(id).unwrap();
            let mut title = task.title.clone();
            let r = tui.add(egui::TextEdit::multiline(&mut title).font(f_bold(20.0)).text_color(self.palette.ink).hint_text(RichText::new(lang_t(&self.locale, "dialog.untitled")).color(self.palette.muted)).frame(false).desired_rows(1).desired_width(title_r.width()).char_limit(200).margin(egui::Margin::symmetric(0.0, 2.0)));
            title_h = r.rect.height().max(title_h);
            if r.changed() {
                let enter = title.contains('\n');
                task.title = title.replace('\n', " ");
                if enter {
                    r.surrender_focus();
                }
            }
        }
        let body_top = col.top() + 16.0 + title_h.max(30.0) + 6.0;
        let body = Rect::from_min_max(Pos2::new(col.left(), body_top), Pos2::new(col.right(), col.bottom()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(Pos2::new(left, body.top()), Pos2::new(right + 6.0, body.bottom()))).layout(egui::Layout::top_down(egui::Align::Min)));
        let cw = right - left;
        egui::ScrollArea::vertical().id_salt("detail").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.set_width(cw);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            // description
            {
                let task = state.task_mut(id).unwrap();
                let mut desc = task.desc().to_string();
                ui.add_space(4.0);
                let probe = if desc.is_empty() { lang_t(&self.locale, "dialog.description").to_string() } else { desc.clone() };
                let b = ink_bearing(ui, &probe, f_reg(13.5));
                let cur = ui.cursor().min;
                let dr = Rect::from_min_size(Pos2::new(cur.x - b, cur.y), Vec2::new(cw + b, 2000.0));
                let mut dui = ui.new_child(egui::UiBuilder::new().max_rect(dr).layout(egui::Layout::top_down(egui::Align::Min)));
                let r = dui.add(egui::TextEdit::multiline(&mut desc).font(f_reg(13.5)).text_color(self.palette.ink2).hint_text(RichText::new(lang_t(&self.locale, "dialog.description")).color(self.palette.muted)).frame(false).desired_rows(2).desired_width(cw + b).char_limit(2000).margin(egui::Margin::ZERO));
                let _ = ui.allocate_exact_size(Vec2::new(cw, r.rect.height()), Sense::hover());
                if r.changed() {
                    task.desc = Some(desc);
                }
            }
            // separator between description and properties
            ui.add_space(16.0);
            let sep_y = ui.cursor().min.y;
            ui.painter().line_segment([Pos2::new(left, sep_y), Pos2::new(right, sep_y)], Stroke::new(1.0_f32, self.palette.line_soft));
            // properties
            ui.add_space(14.0);
            let props_top = ui.cursor().min.y;
            let task_snapshot = state.task(id).unwrap().clone();
            // every property row is 38 tall, its icon's ink starts at the content edge and its label at +29
            let (chip_pad, chip_icon, chip_gap) = (11.0_f32, 10.0_f32, 6.0_f32);
            let label = |ui: &mut egui::Ui, kind: u8, name: &str, h: f32, _top_pad: f32| -> Rect {
                let (r, _) = ui.allocate_exact_size(Vec2::new(cw, h), Sense::hover());
                let cy = r.top() + 19.0;
                let k = 17.0 / 24.0;
                prop_icon(ui.painter(), kind, Pos2::new(r.left() + (12.0 - prop_icon_ink_left(kind)) * k, cy), self.palette.ink2);
                txt(ui.painter(), Pos2::new(r.left() + 29.0, cy), Align2::LEFT_CENTER, name, f_reg(13.5), self.palette.ink2);
                r
            };
            let vx = |r: Rect| r.left() + 112.0;
            // status
            let r = label(ui, 0, lang_t(&self.locale, "dialog.status"), 38.0, 0.0);
            {
                let (bg, fg, dot) = status_colors(&self.palette, task_snapshot.status);
                let text = task_snapshot.status.label(&self.locale);
                let w = chip_pad + chip_icon + chip_gap + text_width(ui.painter(), text, f_reg(12.5)) + chip_pad;
                let pr = Rect::from_min_size(Pos2::new(vx(r), r.center().y - 13.0), Vec2::new(w, 26.0));
                let resp = ui.interact(pr, ui.id().with("dstatus"), Sense::click());
                let ph = fx::tween(ctx, ui.id().with("dstatus-h"), resp.hovered(), 0.2, spring);
                let mut sc = 1.0 + 0.04 * ph;
                if let Some(t0) = self.swaps.get(id) {
                    let q = ((t - t0) / 0.4) as f32;
                    if (0.0..1.0).contains(&q) {
                        sc *= if q < 0.4 { fx::lerp(1.0, 1.3, spring(q / 0.4)) } else { fx::lerp(1.3, 1.0, spring((q - 0.4) / 0.6)) };
                    }
                }
                let rr = Rect::from_center_size(pr.center(), pr.size() * sc);
                ui.painter().rect_filled(rr, Rounding::same(7.0), bg);
                ui.painter().circle_filled(Pos2::new(rr.left() + chip_pad + 3.5, rr.center().y), 3.5, dot);
                txt(ui.painter(), Pos2::new(rr.left() + chip_pad + chip_icon + chip_gap, rr.center().y), Align2::LEFT_CENTER, text, f_reg(12.5), fg);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.popup = Some((Popup::Status(id.to_string()), pr.left_bottom() + Vec2::new(0.0, 4.0)));
                    self.popup_t0 = t;
                }
            }
            // priority chip
            let r = label(ui, 3, lang_t(&self.locale, "dialog.priority"), 38.0, 0.0);
            {
                let pr_ = task_snapshot.priority();
                let (bg, fg) = prio_colors(&self.palette, pr_);
                let text = pr_.label(&self.locale);
                let w = chip_pad + chip_icon + chip_gap + text_width(ui.painter(), text, f_semi(12.5)) + chip_pad;
                let cr = Rect::from_min_size(Pos2::new(vx(r), r.center().y - 13.0), Vec2::new(w, 26.0));
                let bid = ui.id().with("dprio");
                let resp = ui.interact(cr, bid, Sense::click());
                let ph = fx::tween(ctx, bid.with("h"), resp.hovered(), 0.2, spring);
                let rr = Rect::from_center_size(cr.center(), cr.size() * (1.0 + 0.04 * ph));
                ui.painter().rect_filled(rr, Rounding::same(13.0), bg);
                let k = 10.0 / 24.0;
                let fc = Pos2::new(rr.left() + chip_pad + 3.42, rr.center().y);
                let at = |x: f32, y: f32| fc + Vec2::new((x - 12.0) * k, (y - 12.0) * k);
                let st = Stroke::new(2.4 * k, fg);
                ui.painter().add(Shape::line(vec![at(5.0, 21.0), at(5.0, 4.0)], st));
                ui.painter().add(Shape::line(vec![at(5.0, 4.0), at(16.0, 4.0), at(14.0, 8.0), at(16.0, 12.0), at(5.0, 12.0)], st));
                txt(ui.painter(), Pos2::new(rr.left() + chip_pad + chip_icon + chip_gap, rr.center().y), Align2::LEFT_CENTER, text, f_semi(12.5), fg);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.popup = Some((Popup::Priority(id.to_string()), cr.left_bottom() + Vec2::new(0.0, 4.0)));
                    self.popup_t0 = t;
                }
            }
            // due date
            let r = label(ui, 1, lang_t(&self.locale, "dialog.due_date"), 38.0, 0.0);
            {
                let val = task_snapshot.date();
                let empty = val.is_empty();
                let shown = if empty { lang_t(&self.locale, "dialog.empty").to_string() } else { fmt_date_style(&self.date_fmt, &self.locale, val, today, style) };
                let overdue = !empty && Date::parse_iso(val).is_some_and(|d| d < today) && task_snapshot.status != Status::Done;
                let col = if empty { self.palette.muted } else if overdue { self.palette.ink } else { self.palette.accent };
                let font = if empty { f_reg(13.5) } else { f_semi(13.5) };
                let w = text_width(ui.painter(), &shown, font.clone()) + chip_pad * 2.0;
                let br = Rect::from_min_size(Pos2::new(vx(r), r.center().y - 13.0), Vec2::new(w, 26.0));
                let bid = ui.id().with("dprop_date");
                let resp = ui.interact(br, bid, Sense::click());
                let hov = fx::tween(ctx, bid.with("h"), resp.hovered(), 0.15, |v| v);
                ui.painter().rect_filled(br, Rounding::same(7.0), fade(self.palette.hover, hov));
                let bear = ink_bearing(ui, &shown, font.clone());
                txt(ui.painter(), Pos2::new(br.left() + chip_pad - bear, br.center().y), Align2::LEFT_CENTER, &shown, font, col);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    let view = Date::parse_iso(val).unwrap_or(today);
                    self.popup = Some((Popup::Date(id.to_string(), Date { d: 1, ..view }), br.left_bottom() + Vec2::new(0.0, 4.0)));
                    self.popup_t0 = t;
                }
            }
            // time
            let r = label(ui, 2, lang_t(&self.locale, "dialog.time"), 38.0, 0.0);
            {
                let val = task_snapshot.time();
                let empty = val.is_empty();
                let shown = if empty { lang_t(&self.locale, "dialog.empty").to_string() } else { fmt_time(&self.date_fmt, &self.locale, val) };
                let col = if empty { self.palette.muted } else { self.palette.accent };
                let font = if empty { f_reg(13.5) } else { f_semi(13.5) };
                let w = text_width(ui.painter(), &shown, font.clone()) + chip_pad * 2.0;
                let br = Rect::from_min_size(Pos2::new(vx(r), r.center().y - 13.0), Vec2::new(w, 26.0));
                let bid = ui.id().with("dprop_time");
                let resp = ui.interact(br, bid, Sense::click());
                let hov = fx::tween(ctx, bid.with("h"), resp.hovered(), 0.15, |v| v);
                ui.painter().rect_filled(br, Rounding::same(7.0), fade(self.palette.hover, hov));
                let bear = ink_bearing(ui, &shown, font.clone());
                txt(ui.painter(), Pos2::new(br.left() + chip_pad - bear, br.center().y), Align2::LEFT_CENTER, &shown, font, col);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.popup = Some((Popup::Time(id.to_string()), br.left_bottom() + Vec2::new(0.0, 4.0)));
                    self.popup_t0 = t;
                }
            }
            // tags
            {
                let tags = task_snapshot.tags.clone();
                let row_top = ui.cursor().min.y;
                // measure chips first (they wrap)
                let avail = cw - 112.0;
                let mut lines = 1;
                let mut x = 0.0f32;
                let chip_w: Vec<f32> = tags.iter().map(|tg| text_width(ui.painter(), tg, f_semi(12.5)) + chip_pad * 2.0).collect();
                for w in chip_w.iter().chain(std::iter::once(&70.0)) {
                    if x > 0.0 && x + w > avail {
                        lines += 1;
                        x = 0.0;
                    }
                    x += w + 6.0;
                }
                let h = (lines as f32 * 32.0 + 6.0).max(38.0);
                let (r, _) = ui.allocate_exact_size(Vec2::new(cw, h), Sense::hover());
                prop_icon(ui.painter(), 4, Pos2::new(r.left() + (12.0 - prop_icon_ink_left(4)) * (17.0 / 24.0), r.top() + 19.0), self.palette.ink2);
                txt(ui.painter(), Pos2::new(r.left() + 29.0, r.top() + 19.0), Align2::LEFT_CENTER, lang_t(&self.locale, "dialog.tags"), f_reg(13.5), self.palette.ink2);
                let _ = row_top;
                let (mut x, mut y) = (vx(r), r.top() + 6.0);
                let mut remove: Option<usize> = None;
                for (i, tg) in tags.iter().enumerate() {
                    let w = chip_w[i];
                    if x > vx(r) && x + w > vx(r) + avail {
                        x = vx(r);
                        y += 32.0;
                    }
                    let cr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 26.0));
                    let bid = ui.id().with(("tag", tg));
                    let resp = ui.interact(cr, bid, Sense::click());
                    let seen = *self.tag_pops.entry(tg.clone()).or_insert(t);
                    let q = ((t - seen) / 0.35) as f32;
                    let sc = if q < 1.0 { spring(q).max(0.01) } else { 1.0 };
                    let (bg, fg) = tag_color(tg);
                    let rr = Rect::from_center_size(cr.center(), cr.size() * sc);
                    ui.painter().rect_filled(rr, Rounding::same(13.0), hex(bg));
                    let bear = ink_bearing(ui, tg, f_semi(12.5));
                    txt(ui.painter(), Pos2::new(rr.left() + (chip_pad - bear) * sc, rr.center().y), Align2::LEFT_CENTER, tg, f_semi(12.5 * sc), hex(fg));
                    if resp.on_hover_text(lang_t(&self.locale, "dialog.click_to_remove")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        remove = Some(i);
                    }
                    x += w + 6.0;
                }
                if x > vx(r) && x + 70.0 > vx(r) + avail {
                    x = vx(r);
                    y += 32.0;
                }
                let ir = Rect::from_min_size(Pos2::new(x, y), Vec2::new(140.0, 26.0));
                let mut ed = ui.new_child(egui::UiBuilder::new().max_rect(ir).layout(egui::Layout::left_to_right(egui::Align::Center)));
                let resp = ed.add(egui::TextEdit::singleline(&mut self.tag_input).font(f_reg(12.5)).hint_text(RichText::new(lang_t(&self.locale, "dialog.add_tag")).color(self.palette.muted)).frame(false).desired_width(140.0).char_limit(24).margin(egui::Margin::symmetric(chip_pad, 0.0)));
                if resp.changed() && self.tag_input.chars().any(char::is_whitespace) {
                    // a tag never contains spaces: whitespace commits what was typed (trimmed)
                    let raw = std::mem::take(&mut self.tag_input);
                    let ends_ws = raw.chars().last().is_some_and(char::is_whitespace);
                    let mut words: Vec<&str> = raw.split_whitespace().collect();
                    let rest = if ends_ws { "" } else { words.pop().unwrap_or("") };
                    for wd in words {
                        state.add_tag(id, wd);
                    }
                    self.tag_input = rest.to_string();
                    resp.request_focus();
                }
                let enter = resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter));
                let comma = resp.has_focus() && self.tag_input.ends_with(',');
                if (enter || comma) && !todo_app::js::js_trim(&self.tag_input).is_empty() {
                    let v = std::mem::take(&mut self.tag_input);
                    state.add_tag(id, &v);
                    resp.request_focus();
                } else if resp.has_focus() && self.tag_input.is_empty() && ctx.input(|i| i.key_pressed(Key::Backspace)) && !tags.is_empty() {
                    remove = Some(tags.len() - 1);
                }
                if let Some(i) = remove {
                    if let Some(tk) = state.task_mut(id) {
                        let gone = tk.tags.remove(i);
                        self.tag_pops.remove(&gone);
                    }
                }
            }
            let props_bottom = ui.cursor().min.y + 14.0;
            ui.add_space(14.0);
            ui.painter().line_segment([Pos2::new(left, props_bottom), Pos2::new(right, props_bottom)], Stroke::new(1.0_f32, self.palette.line_soft));
            let _ = props_top;

            // subtasks
            let task_now = state.task(id).unwrap().clone();
            let n_done = task_now.subtasks.iter().filter(|s| s.done).count();
            ui.add_space(16.0);
            let (hr, _) = ui.allocate_exact_size(Vec2::new(cw, 22.0), Sense::hover());
            txt(ui.painter(), Pos2::new(hr.left(), hr.center().y), Align2::LEFT_CENTER, lang_t(&self.locale, "dialog.subtasks"), f_semi(14.5), self.palette.ink);
            txt(ui.painter(), Pos2::new(hr.right(), hr.center().y), Align2::RIGHT_CENTER, &format!("{} / {}", n_done, task_now.subtasks.len()), f_reg(12.5), self.palette.muted);
            ui.add_space(6.0);
            let mut del_sub: Option<usize> = None;
            let mut toggle_sub: Option<usize> = None;
            for (i, s) in task_now.subtasks.iter().enumerate() {
                let (rr, _) = ui.allocate_exact_size(Vec2::new(cw + 12.0, 32.0), Sense::hover());
                let rr = rr.translate(Vec2::new(-6.0, 0.0));
                let seen = *self.sub_seen.entry(s.id.clone()).or_insert(t);
                let en = ease(((t - seen) / 0.3).clamp(0.0, 1.0) as f32);
                let mut sp = ui.painter().clone();
                sp.set_opacity(en);
                let rr = rr.translate(Vec2::new(0.0, (1.0 - en) * 8.0));
                let rid = ui.id().with(("sub", &s.id));
                let hov = fx::tween(ctx, rid.with("h"), pointer_in(ctx, rr), 0.15, |v| v);
                sp.rect_filled(rr, Rounding::same(8.0), fade(self.palette.hover, hov));
                let cc = Pos2::new(rr.left() + 6.0 + 9.0, rr.center().y);
                let chk = ui.interact(Rect::from_center_size(cc, Vec2::splat(22.0)), rid.with("c"), Sense::click());
                let dt = fx::tween(ctx, rid.with("d"), s.done, 0.2, |v| v);
                let tk = fx::tween(ctx, rid.with("t"), s.done, 0.3, ease);
                let br = Rect::from_center_size(cc, Vec2::splat(18.0));
                sp.rect_filled(br, Rounding::same(5.0), mix(self.palette.panel, self.palette.green, dt));
                sp.rect_stroke(br.shrink(0.8), Rounding::same(5.0), Stroke::new(1.6_f32, mix(hex("#CFCBC2"), self.palette.green, dt.max(if chk.hovered() { 1.0 } else { 0.0 }))));
                draw_tick(&sp, cc, 11.0, tk, 1.4, Color32::WHITE);
                let tx = cc.x + 9.0 + 11.0;
                let col = mix(self.palette.ink, self.palette.muted, dt);
                let text_max = rr.right() - 6.0 - 22.0 - 6.0 - tx;
                let shown = ellipsize(&sp, &s.text, f_reg(13.5), text_max);
                // editable text: a borderless field over the label
                let er = Rect::from_min_max(Pos2::new(tx, rr.top() + 4.0), Pos2::new(tx + text_max, rr.bottom() - 4.0));
                let mut text = s.text.clone();
                let mut ed = ui.new_child(egui::UiBuilder::new().max_rect(er).layout(egui::Layout::left_to_right(egui::Align::Center)));
                let r_ed = ed.add(egui::TextEdit::singleline(&mut text).font(f_reg(13.5)).text_color(col).frame(false).desired_width(text_max).margin(egui::Margin::ZERO));
                if r_ed.changed() {
                    if let Some(tk2) = state.task_mut(id) {
                        tk2.subtasks[i].text = text;
                    }
                }
                let _ = shown;
                if dt > 0.01 {
                    let wdt = text_width(&sp, &s.text, f_reg(13.5)).min(text_max);
                    sp.line_segment([Pos2::new(tx, rr.center().y), Pos2::new(tx + wdt * dt, rr.center().y)], Stroke::new(1.0_f32, fade(self.palette.muted, 1.0)));
                }
                let dr = Rect::from_center_size(Pos2::new(rr.right() - 6.0 - 11.0, rr.center().y), Vec2::splat(22.0));
                let dresp = ui.interact(dr, rid.with("x"), Sense::click());
                if hov > 0.0 {
                    let dh = fx::tween(ctx, rid.with("xh"), dresp.hovered(), 0.15, |v| v);
                    let mut xp = sp.clone();
                    xp.multiply_opacity(hov);
                    xp.rect_filled(dr, Rounding::same(7.0), fade(self.palette.pink_soft, dh));
                    draw_x(&xp, dr.center(), 13.0, 1.1, mix(self.palette.muted, self.palette.ink, dh));
                }
                if dresp.clicked() && hov > 0.5 {
                    del_sub = Some(i);
                } else if chk.clicked() {
                    toggle_sub = Some(i);
                }
            }
            if let Some(i) = toggle_sub {
                if let Some(tk) = state.task_mut(id) {
                    tk.subtasks[i].done = !tk.subtasks[i].done;
                }
            }
            if let Some(i) = del_sub {
                if let Some(tk) = state.task_mut(id) {
                    tk.subtasks.remove(i);
                }
            }
            // add subtask
            let (ar, _) = ui.allocate_exact_size(Vec2::new(cw, 36.0), Sense::hover());
            draw_plus(ui.painter(), Pos2::new(ar.left() + 9.0, ar.center().y), 5.0, 1.4, 0.0, self.palette.muted);
            let er = Rect::from_min_max(Pos2::new(ar.left() + 29.0, ar.top() + 5.0), Pos2::new(ar.right(), ar.bottom() - 5.0));
            let mut ed = ui.new_child(egui::UiBuilder::new().max_rect(er).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let r_in = ed.add(egui::TextEdit::singleline(&mut self.sub_input).id(ui.id().with("sub_input")).font(f_reg(13.5)).hint_text(RichText::new(lang_t(&self.locale, "dialog.add_subtask")).color(self.palette.muted)).frame(false).desired_width(er.width()).char_limit(200).margin(egui::Margin::ZERO));
            if r_in.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                let v = std::mem::take(&mut self.sub_input);
                state.add_subtask(id, &v);
                r_in.request_focus();
            }

            // notes
            ui.add_space(16.0);
            let (nh, _) = ui.allocate_exact_size(Vec2::new(cw, 22.0), Sense::hover());
            txt(ui.painter(), Pos2::new(nh.left(), nh.center().y), Align2::LEFT_CENTER, lang_t(&self.locale, "dialog.notes"), f_semi(14.5), self.palette.ink);
            ui.add_space(6.0);
            let nid = ui.id().with("notes");
            let nf = fx::tween(ctx, nid.with("f"), ctx.memory(|m| m.has_focus(nid)), 0.2, |v| v);
            let box_top = ui.cursor().min.y;
            let mut notes = state.task(id).map(|x| x.notes().to_string()).unwrap_or_default();
            let inner_w = cw - 28.0;
            let frame_resp = egui::Frame::none().inner_margin(egui::Margin::symmetric(14.0, 12.0)).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut notes).id(nid).font(f_reg(13.5)).text_color(self.palette.ink2).hint_text(RichText::new(lang_t(&self.locale, "dialog.write_anything")).color(self.palette.muted)).frame(false).desired_rows(3).desired_width(inner_w).char_limit(5000).margin(egui::Margin::ZERO))
            });
            let box_r = Rect::from_min_size(Pos2::new(left, box_top), Vec2::new(cw, frame_resp.response.rect.height().max(80.0)));
            // paint the box behind the field
            let bg_p = ui.painter().clone();
            let layer_shape = bg_p.add(Shape::Noop);
            if nf > 0.0 {
                bg_p.set(layer_shape, Shape::rect_stroke(box_r.expand(2.0), Rounding::same(14.0), Stroke::new(4.0_f32, fade(Color32::from_rgba_unmultiplied(62, 123, 214, 18), nf))));
            }
            bg_p.rect_stroke(box_r, Rounding::same(12.0), Stroke::new(1.0_f32, mix(self.palette.line_soft, hex("#DCE7F5"), nf)));
            if frame_resp.inner.changed() {
                if let Some(tk) = state.task_mut(id) {
                    tk.notes = Some(notes);
                }
            }
            ui.add_space((box_r.height() - frame_resp.response.rect.height()).max(0.0));
            ui.add_space(14.0);
            if task_now.modified_at > 0 {
                use chrono::{DateTime, Local};
                if let Some(dt) = DateTime::from_timestamp_millis(task_now.modified_at) {
                    let l = dt.with_timezone(&Local);
                    let fmt = match style {
                        DateStyle::MonthFirst => l.format("%b %-d, %-I:%M %p").to_string(),
                        DateStyle::DayFirstNoComma => l.format("%-d %b, %H:%M").to_string(),
                        DateStyle::DayFirst => l.format("%-d %b, %-I:%M %P").to_string(),
                    };
                    let (cr, _) = ui.allocate_exact_size(Vec2::new(cw, 18.0), Sense::hover());
                    txt(ui.painter(), Pos2::new(cr.left(), cr.center().y), Align2::LEFT_CENTER, &lang_tr(&self.locale, "dialog.modified", &[("fmt", &fmt)]), f_reg(11.5), self.palette.muted);
                }
            }
            if task_now.created_at > 0 {
                use chrono::{DateTime, Local};
                if let Some(dt) = DateTime::from_timestamp_millis(task_now.created_at) {
                    let l = dt.with_timezone(&Local);
                    let fmt = match style {
                        DateStyle::MonthFirst => l.format("%b %-d, %-I:%M %p").to_string(),
                        DateStyle::DayFirstNoComma => l.format("%-d %b, %H:%M").to_string(),
                        DateStyle::DayFirst => l.format("%-d %b, %-I:%M %P").to_string(),
                    };
                    let (cr, _) = ui.allocate_exact_size(Vec2::new(cw, 18.0), Sense::hover());
                    txt(ui.painter(), Pos2::new(cr.left(), cr.center().y), Align2::LEFT_CENTER, &lang_tr(&self.locale, "dialog.created", &[("fmt", &fmt)]), f_reg(11.5), self.palette.muted);
                }
            }
            ui.add_space(20.0);
        });
        let _ = today_iso;
    }
}

// ------------------------------------------------------------------ menus and pickers
impl Ui {
    #[allow(clippy::too_many_arguments)]
    fn m_item(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, icon: Option<&str>, dot: Option<Color32>, label: &str, tick: bool, danger: bool, enabled: bool) -> bool {
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 31.0), Sense::hover());
        let id = ui.id().with(("mi", label));
        let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
        let hov = fx::tween(ctx, id.with("h"), resp.hovered() && enabled, 0.12, |v| v);
        let p = ui.painter();
        p.rect_filled(r, Rounding::same(8.0), fade(if danger { self.palette.pink_soft } else { self.palette.hover }, hov));
        let col = if !enabled { fade(self.palette.muted, 0.7) } else if danger { self.palette.ink } else { self.palette.ink };
        if let Some(ic) = icon {
            icon_at(p, ctx, ic, Pos2::new(r.left() + 10.0 + 9.0, r.center().y), 18.0, 0, 1.0, 0.0, if enabled { 1.0 } else { 0.4 }, egui::TextureOptions::NEAREST);
        } else if let Some(d) = dot {
            p.circle_filled(Pos2::new(r.left() + 10.0 + 9.0, r.center().y), 4.0, d);
        }
        txt(p, Pos2::new(r.left() + 10.0 + 18.0 + 10.0, r.center().y), Align2::LEFT_CENTER, label, f_reg(13.5), col);
        if tick {
            draw_tick(p, Pos2::new(r.right() - 14.0, r.center().y), 14.0, 1.0, 1.9, self.palette.green);
        }
        resp.on_hover_cursor(if enabled { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Default }).clicked() && enabled
    }

    fn m_sep(&self, ui: &mut egui::Ui) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
        ui.painter().line_segment([Pos2::new(r.left() + 4.0, r.center().y), Pos2::new(r.right() - 4.0, r.center().y)], Stroke::new(1.0_f32, self.palette.line_soft));
    }

    fn m_label(&self, ui: &mut egui::Ui, text: &str) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
        ui.painter().text(Pos2::new(r.left() + 10.0, r.center().y + 2.0), Align2::LEFT_CENTER, text, f_semi(11.0), self.palette.muted);
    }

    fn popup_impl(&mut self, ctx: &egui::Context, state: &mut State, sh: &Shared, t: f64) {
        let Some((popup, pos)) = self.popup.clone() else { return };
        let mut close = false;
        let mut next: Option<Popup> = None;
        let q = ((t - self.popup_t0) / 0.18) as f32;
        let e = ease(q.clamp(0.0, 1.0));
        let area = egui::Area::new(egui::Id::new("popup")).order(egui::Order::Foreground).fixed_pos(pos + Vec2::new(0.0, (1.0 - e) * -4.0)).constrain(true).show(ctx, |ui| {
            ui.set_opacity(e);
            egui::Frame::popup(ui.style())
                .fill(self.palette.panel)
                .stroke(Stroke::new(1.0_f32, self.palette.line))
                .rounding(Rounding::same(14.0))
                .shadow(egui::epaint::Shadow { offset: Vec2::new(0.0, 10.0), blur: 30.0, spread: 0.0, color: Color32::from_rgba_unmultiplied(40, 30, 10, 36) })
                .inner_margin(egui::Margin::same(5.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let menu_w = match &popup {
                        Popup::Settings => 250.0,
                        Popup::Cat(_) => 220.0,
                        Popup::Task(_) => 190.0,
                        Popup::Status(_) | Popup::Priority(_) => 160.0,
                        Popup::Date(..) => 252.0,
                        Popup::Time(_) => 200.0,
                        Popup::Language => 220.0,
                    };
                    ui.set_width(menu_w);
                    match &popup {
                        Popup::Settings => {
                            let auto = sh.autostart();
                            if self.m_item(ui, ctx, Some("command"), None, lang_t(&self.locale, "settings.autostart"), auto, false, true) {
                                self.acts.push(Act::AutoStart);
                                close = true;
                            }
                            self.m_sep(ui);
                            if self.m_item(ui, ctx, Some("folder"), None, lang_t(&self.locale, "settings.open_folder"), false, false, true) {
                                self.acts.push(Act::OpenData);
                                close = true;
                            }
                            self.m_sep(ui);
                            if self.m_item(ui, ctx, Some("quit"), None, lang_t(&self.locale, "settings.quit_app"), false, true, true) {
                                self.acts.push(Act::Quit);
                                close = true;
                            }
                        }
                        Popup::Cat(id) => {
                            let first = state.categories.first().is_some_and(|c| c.id == *id);
                            let last = state.categories.last().is_some_and(|c| c.id == *id);
                            let idx = state.categories.iter().position(|c| c.id == *id).unwrap_or(0) as isize;
                            if self.m_item(ui, ctx, Some("pen"), None, lang_t(&self.locale, "settings.rename"), false, false, true) {
                                let name = state.category(id).map(|c| c.name.clone()).unwrap_or_default();
                                self.rename = Some((id.clone(), name));
                                close = true;
                            }
                            if self.m_item(ui, ctx, Some("arrow-left"), None, lang_t(&self.locale, "settings.move_left"), false, false, !first) {
                                self.acts.push(Act::MoveCat(id.clone(), idx - 1));
                                close = true;
                            }
                            if self.m_item(ui, ctx, Some("arrow-right"), None, lang_t(&self.locale, "settings.move_right"), false, false, !last) {
                                self.acts.push(Act::MoveCat(id.clone(), idx + 1));
                                close = true;
                            }
                            self.m_sep(ui);
                            self.m_label(ui, lang_t(&self.locale, "section.icon"));
                            let cur = state.category(id).map(|c| c.icon.clone()).unwrap_or_default();
                            let cell = 32.0;
                            let cols = 6;
                            for row in ICONS.chunks(cols) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                    let row_w = row.len() as f32 * cell + (row.len().saturating_sub(1) as f32) * 2.0;
                                    let avail = ui.available_width();
                                    let left = ((avail - row_w) / 2.0).max(0.0);
                                    ui.add_space(left);
                                    for name in row {
                                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(cell), Sense::click());
                                        let hov = fx::tween(ctx, ui.id().with(("ic", *name)), resp.hovered(), 0.15, spring);
                                        if cur == *name {
                                            ui.painter().rect_filled(r, Rounding::same(8.0), self.palette.green_soft);
                                        } else if hov > 0.0 {
                                            ui.painter().rect_filled(r, Rounding::same(8.0), fade(self.palette.hover, hov.min(1.0)));
                                        }
                                        icon_at(ui.painter(), ctx, name, r.center(), 16.0, 0, 1.0 + 0.15 * hov, 0.0, 1.0, egui::TextureOptions::NEAREST);
                                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                            self.acts.push(Act::CatIcon(id.clone(), name.to_string()));
                                            close = true;
                                        }
                                    }
                                });
                            }
                            self.m_sep(ui);
                            if self.m_item(ui, ctx, Some("trash1"), None, lang_t(&self.locale, "settings.clear_completed"), false, false, true) {
                                self.acts.push(Act::ClearCompleted);
                                close = true;
                            }
                            self.m_sep(ui);
                            if self.m_item(ui, ctx, Some("trash2"), None, lang_t(&self.locale, "settings.delete_list"), false, true, state.categories.len() > 1) {
                                self.acts.push(Act::DeleteCat(id.clone()));
                                close = true;
                            }
                        }
                        Popup::Task(id) => {
                            let Some(t_) = state.task(id).cloned() else { return };
                            if self.m_item(ui, ctx, Some("paper1"), None, lang_t(&self.locale, "settings.open_details"), false, false, true) {
                                self.acts.push(Act::Open(id.clone()));
                                close = true;
                            }
                            self.m_sep(ui);
                            self.m_label(ui, lang_t(&self.locale, "section.status"));
                            for s in [Status::Todo, Status::Progress, Status::Done] {
                                if self.m_item(ui, ctx, None, Some(status_colors(&self.palette, s).2), s.label(&self.locale), t_.status == s, false, true) {
                                    self.acts.push(Act::SetStatus(id.clone(), s));
                                    close = true;
                                }
                            }
                            self.m_sep(ui);
                            self.m_label(ui, lang_t(&self.locale, "section.priority"));
                            for pr in Priority::ALL {
                                if self.m_item(ui, ctx, None, Some(rgb(pr.color())), pr.label(&self.locale), t_.priority.as_deref().unwrap_or("none") == pr.as_str(), false, true) {
                                    self.acts.push(Act::SetPriority(id.clone(), pr));
                                    close = true;
                                }
                            }
                            self.m_sep(ui);
                            if self.m_item(ui, ctx, Some("duplicate"), None, lang_t(&self.locale, "dialog.duplicate"), false, false, true) {
                                self.acts.push(Act::Duplicate(id.clone()));
                                close = true;
                            }
                            let others: Vec<(String, String, String)> = state.categories.iter().filter(|c| c.id != t_.cat_id).map(|c| (c.id.clone(), c.icon.clone(), c.name.clone())).collect();
                            if !others.is_empty() {
                                self.m_sep(ui);
                                self.m_label(ui, lang_t(&self.locale, "section.move_to"));
                                for (cid, icon, name) in others {
                                    if self.m_item(ui, ctx, Some(&icon), None, &name, false, false, true) {
                                        self.acts.push(Act::MoveTo(id.clone(), cid));
                                        close = true;
                                    }
                                }
                            }
                            self.m_sep(ui);
                            if self.m_item(ui, ctx, Some("trash2"), None, lang_t(&self.locale, "settings.delete"), false, true, true) {
                                self.acts.push(Act::Delete(id.clone()));
                                close = true;
                            }
                        }
                        Popup::Status(id) => {
                            let cur = state.task(id).map(|t| t.status).unwrap_or(Status::Todo);
                            for s in [Status::Todo, Status::Progress, Status::Done] {
                                if self.m_item(ui, ctx, None, Some(status_colors(&self.palette, s).2), s.label(&self.locale), cur == s, false, true) {
                                    self.acts.push(Act::SetStatus(id.clone(), s));
                                    close = true;
                                }
                            }
                        }
                        Popup::Priority(id) => {
                            let cur = state.task(id).and_then(|t| t.priority.clone()).unwrap_or_default();
                            for pr in Priority::ALL {
                                if self.m_item(ui, ctx, None, Some(rgb(pr.color())), pr.label(&self.locale), cur == pr.as_str(), false, true) {
                                    self.acts.push(Act::SetPriority(id.clone(), pr));
                                    close = true;
                                }
                            }
                        }
                        Popup::Date(id, view) => {
                            let today = self.clock.date;
                            let cur = state.task(id).and_then(|t| Date::parse_iso(t.date()));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                                let total_w: f32 = [
                                    lang_t(&self.locale, "date.today"),
                                    lang_t(&self.locale, "date.tomorrow"),
                                    lang_t(&self.locale, "date.next_week"),
                                ].iter().map(|l| text_width(ui.painter(), l, f_reg(12.5)) + 20.0).sum::<f32>() + 12.0;
                                let avail = ui.available_width();
                                let left = ((avail - total_w) / 2.0).max(0.0);
                                ui.add_space(left);
                                for (label, offset) in [(lang_t(&self.locale, "date.today"), 0), (lang_t(&self.locale, "date.tomorrow"), 1), (lang_t(&self.locale, "date.next_week"), 7)] {
                                    let w = text_width(ui.painter(), label, f_reg(12.5)) + 20.0;
                                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
                                    let hov = fx::tween(ctx, ui.id().with(("cq", label)), resp.hovered(), 0.15, |v| v);
                                    ui.painter().rect_filled(r.translate(Vec2::new(0.0, -hov)), Rounding::same(9.0), mix(self.palette.hover, hex("#EAE7E0"), hov));
                                    txt(ui.painter(), r.center() + Vec2::new(0.0, -hov), Align2::CENTER_CENTER, label, f_reg(12.5), self.palette.ink);
                                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        self.acts.push(Act::SetDate(id.clone(), today.add_days(offset).iso()));
                                        close = true;
                                    }
                                }
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                let nav = |ui: &mut egui::Ui, left: bool| -> bool {
                                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                                    if resp.hovered() {
                                        ui.painter().rect_filled(r, Rounding::same(8.0), self.palette.hover);
                                    }
                                    draw_chevron(ui.painter(), r.center(), 14.0, if left { std::f32::consts::PI } else { 0.0 }, 1.5, self.palette.ink2);
                                    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                                };
                                if nav(ui, true) {
                                    let (y, m) = if view.m == 1 { (view.y - 1, 12) } else { (view.y, view.m - 1) };
                                    next = Some(Popup::Date(id.clone(), Date { y, m, d: 1 }));
                                    self.cal_slide = (-1.0, t);
                                }
                                let (r, _) = ui.allocate_exact_size(Vec2::new(252.0 - 56.0, 28.0), Sense::hover());
                                let m_name = self.date_fmt.month_names[view.m.saturating_sub(1) as usize];
                                txt(ui.painter(), r.center(), Align2::CENTER_CENTER, &format!("{} {}", m_name, view.y), f_semi(13.5), self.palette.ink);
                                if nav(ui, false) {
                                    let (y, m) = if view.m == 12 { (view.y + 1, 1) } else { (view.y, view.m + 1) };
                                    next = Some(Popup::Date(id.clone(), Date { y, m, d: 1 }));
                                    self.cal_slide = (1.0, t);
                                }
                            });
                            // grid: weekday header, then 6 weeks including the neighbouring months
                            let cellw = 252.0 / 7.0;
                            let slide = {
                                let (dir, t0) = self.cal_slide;
                                let q = ((t - t0) / 0.28) as f32;
                                if q < 1.0 { dir * 16.0 * (1.0 - ease(q)) } else { 0.0 }
                            };
                            let (gr, _) = ui.allocate_exact_size(Vec2::new(252.0, 20.0 + 6.0 * 32.0 + 2.0), Sense::hover());
                            for (i, d) in self.date_fmt.abbreviated_weekday_names.iter().enumerate() {
                                let letter = d.chars().next().unwrap_or('S');
                                txt(ui.painter(), Pos2::new(gr.left() + cellw * (i as f32 + 0.5), gr.top() + 10.0), Align2::CENTER_CENTER, &letter.to_string(), f_semi(11.0), self.palette.muted);
                            }
                            let first = *view;
                            let start = first.add_days(-(first.weekday() as i64));
                            let gp = ui.painter().with_clip_rect(Rect::from_min_max(Pos2::new(gr.left(), gr.top() + 20.0), gr.right_bottom()));
                            for k in 0..42 {
                                let d = start.add_days(k);
                                let (row, c) = (k / 7, k % 7);
                                let r = Rect::from_center_size(Pos2::new(gr.left() + cellw * (c as f32 + 0.5) + slide, gr.top() + 20.0 + 16.0 + row as f32 * 32.0), Vec2::splat(30.0));
                                let in_month = d.m == view.m;
                                let is_today = d == today;
                                let sel = Some(d) == cur;
                                let cid = ui.id().with(("day", k));
                                let resp = ui.interact(r, cid, Sense::click());
                                let hov = fx::tween(ctx, cid.with("h"), resp.hovered(), 0.15, spring);
                                let rr = Rect::from_center_size(r.center(), r.size() * (1.0 + 0.08 * hov));
                                if sel {
                                    gp.rect_filled(rr, Rounding::same(9.0), self.palette.green);
                                } else if is_today {
                                    gp.rect_stroke(rr.shrink(0.5), Rounding::same(9.0), Stroke::new(1.5_f32, if self.palette.bg == Palette::dark().bg { self.palette.accent } else { hex("#CFE5D4") }));
                                } else if hov > 0.0 {
                                    gp.rect_filled(rr, Rounding::same(9.0), fade(self.palette.hover, hov.min(1.0)));
                                }
                                let col = if sel { Color32::WHITE } else if is_today { hex("#3F8454") } else if in_month { self.palette.ink } else { hex("#CAC7BF") };
                                txt(&gp, r.center(), Align2::CENTER_CENTER, &d.d.to_string(), if sel || is_today { f_semi(12.5) } else { f_reg(12.5) }, col);
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    self.acts.push(Act::SetDate(id.clone(), d.iso()));
                                    close = true;
                                }
                            }
                            ui.add_space(6.0);
                            if self.m_item(ui, ctx, Some("trash1"), None, lang_t(&self.locale, "date.clear_date"), false, false, true) {
                                self.acts.push(Act::SetDate(id.clone(), String::new()));
                                close = true;
                            }
                        }
                        Popup::Time(id) => {
                            let cur = state.task(id).map(|t| t.time().to_string()).unwrap_or_default();
                            let cur_h: u32 = cur.split(':').next().and_then(|v| v.parse().ok()).unwrap_or(0);
                            let cur_m: u32 = cur.split(':').nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
                            let gap = 8.0;
                            let col_w = ((ui.available_width() - gap) / 2.0).floor();
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                                    let (hr, _) = ui.allocate_exact_size(Vec2::new(col_w, 20.0), Sense::hover());
                                    txt(ui.painter(), hr.center(), Align2::CENTER_CENTER, lang_t(&self.locale, "dialog.hour"), f_semi(12.5), self.palette.ink);
                                    egui::ScrollArea::vertical().id_salt(("time_hour", id)).max_height(220.0).show(ui, |ui| {
                                        ui.set_width(col_w);
                                        for h in 0..24 {
                                            let v = format!("{:02}", h);
                                            let sel = h == cur_h;
                                            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
                                            let hov = fx::tween(ctx, ui.id().with(("th", h)), resp.hovered(), 0.15, |v| v);
                                            if sel {
                                                ui.painter().rect_filled(r, Rounding::same(8.0), self.palette.green_soft);
                                            } else {
                                                ui.painter().rect_filled(r, Rounding::same(8.0), fade(self.palette.hover, hov));
                                            }
                                            ui.painter().text(r.center(), Align2::CENTER_CENTER, &v, f_reg(13.0), if sel { hex("#3F8454") } else { self.palette.ink });
                                            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                                let new_time = format!("{:02}:{:02}", h, cur_m);
                                                self.acts.push(Act::SetTime(id.clone(), new_time));
                                                close = true;
                                            }
                                        }
                                    });
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                                    let (hr, _) = ui.allocate_exact_size(Vec2::new(col_w, 20.0), Sense::hover());
                                    txt(ui.painter(), hr.center(), Align2::CENTER_CENTER, lang_t(&self.locale, "dialog.minute"), f_semi(12.5), self.palette.ink);
                                    egui::ScrollArea::vertical().id_salt(("time_minute", id)).max_height(220.0).show(ui, |ui| {
                                        ui.set_width(col_w);
                                        for m in (0..60).step_by(5) {
                                            let v = format!("{:02}", m);
                                            let sel = m == cur_m;
                                            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
                                            let hov = fx::tween(ctx, ui.id().with(("tm", m)), resp.hovered(), 0.15, |v| v);
                                            if sel {
                                                ui.painter().rect_filled(r, Rounding::same(8.0), self.palette.green_soft);
                                            } else {
                                                ui.painter().rect_filled(r, Rounding::same(8.0), fade(self.palette.hover, hov));
                                            }
                                            ui.painter().text(r.center(), Align2::CENTER_CENTER, &v, f_reg(13.0), if sel { hex("#3F8454") } else { self.palette.ink });
                                            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                                let new_time = format!("{:02}:{:02}", cur_h, m);
                                                self.acts.push(Act::SetTime(id.clone(), new_time));
                                                close = true;
                                            }
                                        }
                                    });
                                });
                            });
                            ui.add_space(4.0);
                            if self.m_item(ui, ctx, Some("trash1"), None, lang_t(&self.locale, "dialog.clear_time"), false, false, true) {
                                self.acts.push(Act::SetTime(id.clone(), String::new()));
                                close = true;
                            }
                        }
                        Popup::Language => {
                            self.m_label(ui, lang_t(&self.locale, "settings.change_language"));
                            ui.centered_and_justified(|ui| {
                                ui.set_width(200.0);
                                for (lang, _, display) in todo_app::lang::LANGS {
                                    let sel = self.language == *lang;
                                    let display = if sel { format!("✓ {display}") } else { display.to_string() };
                                    if self.m_item(ui, ctx, None, None, &display, sel, false, true) {
                                        self.acts.push(Act::SetLanguage(lang.to_string()));
                                        close = true;
                                    }
                                }
                            });
                        }
                    }
                }
            );
        });
        let just_opened = t - self.popup_t0 < 0.15;
        let clicked_outside = !just_opened && ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !area.response.rect.contains(p));
        if let Some(n) = next {
            self.popup = Some((n, pos));
        } else if close || clicked_outside {
            self.popup = None;
        }
    }
}
