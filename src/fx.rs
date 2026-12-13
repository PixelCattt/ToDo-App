//! Small animation toolkit: CSS-style easing curves, tweens and rotated textures.
//!
//! `cubic-bezier(.2,.8,.2,1)` is used for most moves and a springy
//! `cubic-bezier(.34,1.56,.64,1)` for pops.

use eframe::egui::{self, epaint, Color32, Pos2, Rect, Vec2};

/// Solve a CSS `cubic-bezier(x1, y1, x2, y2)` timing function at progress `t` (0..=1).
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;
    let sample_x = |s: f32| ((ax * s + bx) * s + cx) * s;
    let sample_y = |s: f32| ((ay * s + by) * s + cy) * s;
    // binary search is plenty accurate for a 60 fps UI
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    let mut s = t;
    for _ in 0..24 {
        let x = sample_x(s);
        if (x - t).abs() < 1e-4 {
            break;
        }
        if x < t {
            lo = s;
        } else {
            hi = s;
        }
        s = (lo + hi) * 0.5;
    }
    sample_y(s)
}

/// `--ease`
pub fn ease(t: f32) -> f32 {
    bezier(0.2, 0.8, 0.2, 1.0, t)
}
/// `--spring` (overshoots)
pub fn spring(t: f32) -> f32 {
    bezier(0.34, 1.56, 0.64, 1.0, t)
}
/// CSS `ease-in-out`
pub fn ease_in_out(t: f32) -> f32 {
    bezier(0.42, 0.0, 0.58, 1.0, t)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A looping 0..1 phase with the given period in seconds, offset by `delay` seconds.
pub fn phase(time: f64, period: f32, delay: f32) -> f32 {
    let p = ((time as f32 - delay) / period).rem_euclid(1.0);
    p
}

/// A CSS-like `transition` toward `target`: returns a value moving 0..1 over `dur` seconds,
/// already shaped by `shape`.
pub fn tween(ctx: &egui::Context, id: egui::Id, target: bool, dur: f32, shape: fn(f32) -> f32) -> f32 {
    shape(ctx.animate_bool_with_time(id, target, dur))
}

pub fn fade(c: Color32, a: f32) -> Color32 {
    if a >= 0.999 {
        c
    } else {
        c.gamma_multiply(a.clamp(0.0, 1.0))
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

/// Paint a texture centred on `center`, scaled and rotated (radians, clockwise like CSS).
pub fn paint_tex(painter: &egui::Painter, tex: egui::TextureId, center: Pos2, size: Vec2, scale: f32, angle: f32, tint: Color32) {
    let (s, c) = angle.sin_cos();
    let h = size * 0.5 * scale;
    let corner = |dx: f32, dy: f32| Pos2::new(center.x + dx * c - dy * s, center.y + dx * s + dy * c);
    let pts = [corner(-h.x, -h.y), corner(h.x, -h.y), corner(h.x, h.y), corner(-h.x, h.y)];
    let uvs = [Pos2::new(0.0, 0.0), Pos2::new(1.0, 0.0), Pos2::new(1.0, 1.0), Pos2::new(0.0, 1.0)];
    let mut mesh = epaint::Mesh::with_texture(tex);
    for i in 0..4 {
        mesh.vertices.push(epaint::Vertex { pos: pts[i], uv: uvs[i], color: tint });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(epaint::Shape::mesh(mesh));
}

/// Like `paint_tex` but rotating about an arbitrary pivot (CSS `transform-origin`).
pub fn paint_tex_pivot(painter: &egui::Painter, tex: egui::TextureId, rect: Rect, pivot: Pos2, angle: f32, offset: Vec2, scale: Vec2, tint: Color32) {
    let (s, c) = angle.sin_cos();
    let rot = |p: Pos2| {
        let d = (p - pivot) * scale;
        Pos2::new(pivot.x + d.x * c - d.y * s, pivot.y + d.x * s + d.y * c) + offset
    };
    let pts = [rot(rect.left_top()), rot(rect.right_top()), rot(rect.right_bottom()), rot(rect.left_bottom())];
    let uvs = [Pos2::new(0.0, 0.0), Pos2::new(1.0, 0.0), Pos2::new(1.0, 1.0), Pos2::new(0.0, 1.0)];
    let mut mesh = epaint::Mesh::with_texture(tex);
    for i in 0..4 {
        mesh.vertices.push(epaint::Vertex { pos: pts[i], uv: uvs[i], color: tint });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(epaint::Shape::mesh(mesh));
}

/// A rounded rectangle outline as a polyline (for dashed borders).
pub fn rounded_rect_path(r: Rect, radius: f32) -> Vec<Pos2> {
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    let mut pts = Vec::new();
    let corners = [
        (Pos2::new(r.right() - rad, r.top() + rad), -std::f32::consts::FRAC_PI_2),
        (Pos2::new(r.right() - rad, r.bottom() - rad), 0.0),
        (Pos2::new(r.left() + rad, r.bottom() - rad), std::f32::consts::FRAC_PI_2),
        (Pos2::new(r.left() + rad, r.top() + rad), std::f32::consts::PI),
    ];
    for (c, start) in corners {
        for i in 0..=6 {
            let a = start + (i as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
            pts.push(Pos2::new(c.x + rad * a.cos(), c.y + rad * a.sin()));
        }
    }
    let first = pts[0];
    pts.push(first);
    pts
}
