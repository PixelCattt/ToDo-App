//! Widget window geometry: docking, the detail panel growing left or right, mini mode, and the
//! "restore only if still on a connected screen" rule. Pure arithmetic over work areas, so it can
//! be replayed against the original `main.js` without a window system.

pub const COLLAPSED_W: i32 = 400; // list only (includes a 10 px shadow gutter each side)
pub const EXPANDED_W: i32 = 780; // list + detail
pub const MINI_H: i32 = 78; // header-only "mini" mode
pub const MARGIN: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }
    fn intersection_area(&self, o: &Rect) -> i64 {
        let w = (self.x + self.w).min(o.x + o.w) - self.x.max(o.x);
        let h = (self.y + self.h).min(o.y + o.h) - self.y.max(o.y);
        if w > 0 && h > 0 {
            i64::from(w) * i64::from(h)
        } else {
            0
        }
    }
    fn distance_sq_to(&self, o: &Rect) -> i64 {
        let dx = (o.x - (self.x + self.w)).max(self.x - (o.x + o.w)).max(0);
        let dy = (o.y - (self.y + self.h)).max(self.y - (o.y + o.h)).max(0);
        i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// The display whose work area most overlaps `r`, else the nearest one.
pub fn display_matching(work_areas: &[Rect], r: &Rect) -> Rect {
    let mut best = work_areas[0];
    let mut best_area = r.intersection_area(&best);
    for a in &work_areas[1..] {
        let area = r.intersection_area(a);
        if area > best_area {
            best = *a;
            best_area = area;
        }
    }
    if best_area > 0 {
        return best;
    }
    *work_areas.iter().min_by_key(|a| r.distance_sq_to(a)).unwrap()
}

#[derive(Debug, Clone)]
pub struct Layout {
    /// Work areas of every connected display. `primary` indexes into it.
    pub work_areas: Vec<Rect>,
    pub primary: usize,
    pub bounds: Rect,
    pub expanded: bool,
    pub side: Side,
    pub mini: bool,
    pub full_height: i32,
}

impl Layout {
    /// `createWindow()`: dock top-right of the primary display, or restore the saved position.
    pub fn create(work_areas: Vec<Rect>, primary: usize, saved: Option<(i32, i32)>) -> Layout {
        let wa = work_areas[primary];
        let full_height = 860.min(wa.h - MARGIN * 2);
        let mut x = wa.x + wa.w - COLLAPSED_W - MARGIN + 10;
        let mut y = wa.y + MARGIN;
        if let Some((sx, sy)) = saved {
            let on_screen = work_areas.iter().any(|a| sx >= a.x - 50 && sx < a.x + a.w - 50 && sy >= a.y - 50 && sy < a.y + a.h - 50);
            if on_screen {
                x = sx;
                y = sy;
            }
            let a = display_matching(&work_areas, &Rect::new(x, y, COLLAPSED_W, full_height));
            y = a.y.max(y.min(a.y + a.h - full_height));
        }
        Layout {
            work_areas,
            primary,
            bounds: Rect::new(x, y, COLLAPSED_W, full_height),
            expanded: false,
            side: Side::Right,
            mini: false,
            full_height,
        }
    }

    fn work_area_for(&self, b: &Rect) -> Rect {
        display_matching(&self.work_areas, b)
    }

    fn side_for(&self, b: &Rect) -> Side {
        let wa = self.work_area_for(b);
        if b.x + EXPANDED_W <= wa.x + wa.w {
            Side::Right
        } else {
            Side::Left
        }
    }

    /// `win:expand-side`
    pub fn expand_side(&self) -> Side {
        self.side_for(&self.bounds)
    }

    /// `win:set-expanded`. Returns the side the panel opens on.
    pub fn set_expanded(&mut self, on: bool) -> Side {
        let b = self.bounds;
        if on && !self.expanded {
            self.side = self.side_for(&b);
            self.expanded = true;
            let x = if self.side == Side::Left { b.x - (EXPANDED_W - COLLAPSED_W) } else { b.x };
            self.bounds = Rect::new(x, b.y, EXPANDED_W, b.h);
        } else if !on && self.expanded {
            self.expanded = false;
            let x = if self.side == Side::Left { b.x + (EXPANDED_W - COLLAPSED_W) } else { b.x };
            self.bounds = Rect::new(x, b.y, COLLAPSED_W, b.h);
        }
        self.side
    }

    /// `win:set-mini`
    pub fn set_mini(&mut self, on: bool) -> bool {
        self.mini = on;
        let b = self.bounds;
        let mut y = b.y;
        if !on {
            // growing back to full height: keep it on screen
            let wa = self.work_area_for(&b);
            y = wa.y.max(y.min(wa.y + wa.h - self.full_height));
        }
        self.bounds = Rect::new(b.x, y, b.w, if on { MINI_H } else { self.full_height });
        self.mini
    }

    /// The position remembered after a move: always that of the *collapsed* window.
    pub fn remembered_position(&self) -> (i32, i32) {
        let b = self.bounds;
        let cx = if self.expanded && self.side == Side::Left { b.x + (EXPANDED_W - COLLAPSED_W) } else { b.x };
        (cx, b.y)
    }

    /// The user dragged the window to `(x, y)`.
    pub fn dragged_to(&mut self, x: i32, y: i32) -> (i32, i32) {
        self.bounds.x = x;
        self.bounds.y = y;
        self.remembered_position()
    }

    /// Tray: Reset position. Puts the widget back in the primary display's top-right corner.
    pub fn reset_position(&mut self) -> (i32, i32) {
        let wa = self.work_areas[self.primary];
        let b = self.bounds;
        self.bounds = Rect::new(wa.x + wa.w - b.w - MARGIN + 10, wa.y + MARGIN, b.w, b.h);
        self.side = Side::Left;
        self.remembered_position()
    }
}
