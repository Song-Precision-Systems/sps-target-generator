//! The drawing: shapes at exact nanometre positions, each tagged with a role.
//!
//! Positions are centrelines. Line weight never moves anything.

use crate::parts::Part;
use crate::text::{self, Font, Outline};
use crate::units::{Nm, IN};
use std::fmt::Write;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct P {
    pub x: Nm,
    pub y: Nm,
}

pub const fn p(x: Nm, y: Nm) -> P {
    P { x, y }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x0: Nm,
    pub y0: Nm,
    pub x1: Nm,
    pub y1: Nm,
}

impl Rect {
    pub fn w(&self) -> Nm {
        self.x1 - self.x0
    }
    pub fn h(&self) -> Nm {
        self.y1 - self.y0
    }
    pub fn centre(&self) -> P {
        p((self.x0 + self.x1) / 2, (self.y0 + self.y1) / 2)
    }
    pub fn around(c: P, half_w: Nm, half_h: Nm) -> Self {
        Self {
            x0: c.x - half_w,
            y0: c.y - half_h,
            x1: c.x + half_w,
            y1: c.y + half_h,
        }
    }
    pub fn union(self, o: Self) -> Self {
        Self {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
    pub fn contains(&self, o: &Self) -> bool {
        self.x0 <= o.x0 && self.y0 <= o.y0 && self.x1 >= o.x1 && self.y1 >= o.y1
    }
    pub fn touches(&self, o: &Self) -> bool {
        self.x0 <= o.x1 && o.x0 <= self.x1 && self.y0 <= o.y1 && o.y0 <= self.y1
    }
}

/// What a shape is for. Tests select shapes by role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    GridMinor,
    GridSquare,
    GridMajor,
    GridBorder,
    GridMark,
    EdgeTick,
    CentreCross,
    Aim,
    /// Where to hit up close to be zeroed farther out.
    ZeroDot,
    Dot,
    Ring,
    TrackLine,
    Tick,
    BoxSide,
    Plate,
    Knockout,
    Label,
    Card,
    Header,
    Logo,
    ScaleIn,
    ScaleMm,
    Crop,
    Align,
    /// Bare paper inside a shape, to save ink.
    Gap,
}

impl Role {
    pub fn is_grid(self) -> bool {
        use Role::*;
        matches!(
            self,
            GridMinor | GridSquare | GridMajor | GridBorder | GridMark | EdgeTick
        )
    }
    pub fn is_target(self) -> bool {
        use Role::*;
        matches!(
            self,
            CentreCross | Aim | ZeroDot | Dot | Ring | TrackLine | Tick | BoxSide | Plate
        )
    }
}

#[derive(Debug, Clone)]
pub enum Shape {
    Line(P, P),
    Rect(Rect),
    Circle(P, Nm),
    Poly(Vec<P>),
    Text {
        at: P,
        outline: Arc<Outline>,
        text: String,
        size: Nm,
    },
    /// The site's logo mark, `size` across, centred on the point.
    Logo(P, Nm),
}

#[derive(Debug, Clone)]
pub struct Item {
    pub role: Role,
    pub shape: Shape,
    /// Line weight in thousandths of a point; 0 = no stroke.
    pub weight: u32,
    pub stroke: Arc<str>,
    pub fill: Option<Arc<str>>,
    pub dotted: bool,
    pub dash: Option<Dash>,
}

/// Along a line: drawn, then not, over and over. It starts `skip` in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dash {
    pub on: Nm,
    pub off: Nm,
    pub skip: Nm,
}

impl Item {
    pub fn bounds(&self) -> Rect {
        match &self.shape {
            Shape::Line(a, b) => Rect {
                x0: a.x.min(b.x),
                y0: a.y.min(b.y),
                x1: a.x.max(b.x),
                y1: a.y.max(b.y),
            },
            Shape::Rect(r) => *r,
            Shape::Circle(c, r) => Rect::around(*c, *r, *r),
            Shape::Poly(v) => v
                .iter()
                .map(|q| Rect::around(*q, 0, 0))
                .reduce(Rect::union)
                .unwrap_or(Rect::around(p(0, 0), 0, 0)),
            Shape::Text {
                at, outline, size, ..
            } => Rect {
                x0: at.x + outline.blank.0,
                y0: at.y - size,
                x1: at.x + outline.width - outline.blank.1,
                y1: at.y + size / 4,
            },
            Shape::Logo(c, s) => Rect::around(*c, s / 2, s / 2),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// A set of shapes, moved by (`dx`, `dy`) and optionally clipped (page coordinates).
#[derive(Debug, Clone)]
pub struct Group {
    pub dx: Nm,
    pub dy: Nm,
    pub clip: Option<Rect>,
    pub items: Vec<Item>,
}

/// One printed page.
#[derive(Debug, Clone)]
pub struct Scene {
    pub w: Nm,
    pub h: Nm,
    pub groups: Vec<Group>,
    /// What on it can be clicked to change it. Never printed.
    pub parts: Vec<Part>,
}

/// Collects shapes while a sheet is laid out.
#[derive(Debug, Clone)]
pub struct Canvas {
    pub items: Vec<Item>,
    pub ink: Arc<str>,
    pub parts: Vec<Part>,
}

pub const WHITE: &str = "#ffffff";

impl Canvas {
    pub fn new(ink: &str) -> Self {
        Self {
            items: Vec::new(),
            ink: ink.into(),
            parts: Vec::new(),
        }
    }
    /// Everything in `at` belongs to the setting `id`.
    pub fn mark(&mut self, id: &str, at: Rect) {
        self.parts.push(Part { id: id.into(), at });
    }
    /// Add all of another drawing on top.
    pub fn take(&mut self, mut o: Canvas) {
        self.items.append(&mut o.items);
        self.parts.append(&mut o.parts);
    }
    fn push(&mut self, role: Role, shape: Shape, weight: u32, fill: Option<Arc<str>>) {
        self.items.push(Item {
            role,
            shape,
            weight,
            stroke: self.ink.clone(),
            fill,
            dotted: false,
            dash: None,
        });
    }
    pub fn line(&mut self, role: Role, a: P, b: P, weight: u32) {
        self.push(role, Shape::Line(a, b), weight, None);
    }
    pub fn rect(&mut self, role: Role, r: Rect, weight: u32) {
        self.push(role, Shape::Rect(r), weight, None);
    }
    pub fn fill_rect(&mut self, role: Role, r: Rect, fill: &str) {
        self.push(role, Shape::Rect(r), 0, Some(fill.into()));
    }
    pub fn circle(&mut self, role: Role, c: P, r: Nm, weight: u32) {
        self.push(role, Shape::Circle(c, r), weight, None);
    }
    pub fn disc(&mut self, role: Role, c: P, r: Nm) {
        let ink = self.ink.clone();
        self.push(role, Shape::Circle(c, r), 0, Some(ink));
    }
    pub fn poly(&mut self, role: Role, pts: Vec<P>, weight: u32, filled: bool) {
        let fill = filled.then(|| self.ink.clone());
        self.push(role, Shape::Poly(pts), weight, fill);
    }
    pub fn logo(&mut self, c: P, size: Nm) {
        self.push(Role::Logo, Shape::Logo(c, size), 0, None);
    }
    /// Draw text with its baseline at `at.y`. Returns the width.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        role: Role,
        at: P,
        anchor: Anchor,
        font: Font,
        size: Nm,
        tracking: i64,
        s: &str,
    ) -> Nm {
        let o = text::outline(font, size, tracking, s);
        self.outlined(role, at, anchor, o, size, s)
    }
    /// The same with its ink, not the space around its letters, starting or
    /// ending exactly at `at.x`.
    #[allow(clippy::too_many_arguments)]
    pub fn flush_text(
        &mut self,
        role: Role,
        at: P,
        anchor: Anchor,
        font: Font,
        size: Nm,
        tracking: i64,
        s: &str,
    ) -> Nm {
        let mut o = text::outline(font, size, tracking, s);
        o.blank = text::sides(font, size, s);
        self.outlined(role, at, anchor, o, size, s)
    }
    fn outlined(&mut self, role: Role, at: P, anchor: Anchor, o: Outline, size: Nm, s: &str) -> Nm {
        let (before, after) = o.blank;
        let w = o.width - before - after;
        let x = match anchor {
            Anchor::Start => at.x,
            Anchor::Middle => at.x - w / 2,
            Anchor::End => at.x - w,
        };
        let ink = self.ink.clone();
        self.push(
            role,
            Shape::Text {
                at: p(x - before, at.y),
                outline: Arc::new(o),
                text: s.into(),
                size,
            },
            0,
            Some(ink),
        );
        w
    }
    /// Text centred on `c` both ways, on a white patch so grid lines never cross it.
    pub fn tag(&mut self, c: P, font: Font, size: Nm, s: &str) {
        if s.is_empty() {
            return;
        }
        let cap = font.cap(size);
        let w = text::width(font, size, 0, s);
        self.fill_rect(
            Role::Knockout,
            Rect::around(c, w / 2 + size * 2 / 5, cap / 2 + size * 3 / 10),
            WHITE,
        );
        self.text(
            Role::Label,
            p(c.x, c.y + cap / 2),
            Anchor::Middle,
            font,
            size,
            0,
            s,
        );
    }
}

/// Nanometres to user units (0.001 in).
fn u(nm: Nm) -> f64 {
    (nm as f64 / 25_400.0 * 100_000.0).round() / 100_000.0
}

/// The same number written without going through a float. Nothing is ever
/// exactly half way between two of them, so both always round alike.
fn put(out: &mut String, nm: Nm) {
    let v = ((1000 * nm.unsigned_abs() + 127) / 254) as i64;
    text::write_fixed(out, if nm < 0 { -v } else { v }, 100_000);
}

/// `x` and `y` after a command letter.
fn put_at(out: &mut String, command: char, x: Nm, y: Nm) {
    out.push(command);
    put(out, x);
    out.push(' ');
    put(out, y);
}

/// Line weight in user units: 1 pt = 1000/72 units.
fn weight_units(milli_pt: u32) -> f64 {
    (milli_pt as f64 / 72.0 * 10_000.0).round() / 10_000.0
}

/// The site's mark (src/assets/mark.svg) without its dark disc, in one ink.
fn logo_svg(out: &mut String, c: P, size: Nm, ink: &str) {
    // The ring's outer edge is 14 units from the centre of the 32-unit artboard.
    let k = u(size) / 28.0;
    let _ = write!(
        out,
        r#"<g transform="translate({} {}) scale({k:.6}) translate(-16 -16)"><circle cx="16" cy="16" r="13.2" fill="none" stroke="{ink}" stroke-width="1.6"/><path fill="{ink}" d="{LOGO_DASHES}"/><circle cx="16" cy="16" r="2.2" fill="{ink}"/></g>"#,
        u(c.x),
        u(c.y),
    );
}

const LOGO_DASHES: &str = "M13.126 7.155A9.3 9.3 0 0 1 18.874 7.155L18.07 9.628A6.7 6.7 0 0 0 13.93 9.628ZM22.223 9.089A9.3 9.3 0 0 1 25.097 14.066L22.554 14.607A6.7 6.7 0 0 0 20.483 11.021ZM25.097 17.934A9.3 9.3 0 0 1 22.223 22.911L20.483 20.979A6.7 6.7 0 0 0 22.554 17.393ZM18.874 24.845A9.3 9.3 0 0 1 13.126 24.845L13.93 22.372A6.7 6.7 0 0 0 18.07 22.372ZM9.777 22.911A9.3 9.3 0 0 1 6.903 17.934L9.446 17.393A6.7 6.7 0 0 0 11.517 20.979ZM6.903 14.066A9.3 9.3 0 0 1 9.777 9.089L11.517 11.021A6.7 6.7 0 0 0 9.446 14.607Z";

/// Same paint and same kind of shape: these can share one `<path>`.
fn mergeable(a: &Item, b: &Item) -> bool {
    a.role == b.role
        && a.weight == b.weight
        && a.stroke == b.stroke
        && a.fill == b.fill
        && a.dotted == b.dotted
        && a.dash == b.dash
        && !matches!(a.shape, Shape::Logo(..) | Shape::Circle(..))
        && std::mem::discriminant(&a.shape) == std::mem::discriminant(&b.shape)
}

/// Fill and stroke attributes.
fn write_paint(s: &mut String, it: &Item) {
    let _ = write!(s, r#" fill="{}""#, it.fill.as_deref().unwrap_or("none"));
    if it.weight > 0 {
        let w = weight_units(it.weight);
        let _ = write!(s, r#" stroke="{}" stroke-width="{w}""#, it.stroke);
        if it.dotted {
            let _ = write!(
                s,
                r#" stroke-linecap="round" stroke-dasharray="0 {}""#,
                (w * 5.0).max(20.0)
            );
        }
        if let Some(d) = it.dash {
            let _ = write!(s, r#" stroke-dasharray="{} {}""#, u(d.on), u(d.off));
            if d.skip != 0 {
                let _ = write!(s, r#" stroke-dashoffset="{}""#, u(d.skip));
            }
        }
    }
}

fn write_items(out: &mut String, items: &[Item]) {
    let mut paint = String::new();
    let mut painted: Option<&Item> = None;
    let mut i = 0;
    while i < items.len() {
        let it = &items[i];
        let mut j = i + 1;
        while j < items.len() && mergeable(it, &items[j]) {
            j += 1;
        }
        let same = |p: &Item| {
            p.weight == it.weight
                && p.stroke == it.stroke
                && p.fill == it.fill
                && p.dotted == it.dotted
                && p.dash == it.dash
        };
        if !painted.is_some_and(same) {
            paint.clear();
            write_paint(&mut paint, it);
        }
        painted = Some(it);
        match &it.shape {
            Shape::Circle(c, r) => {
                for (name, v) in [("<circle cx=\"", c.x), ("\" cy=\"", c.y), ("\" r=\"", *r)] {
                    out.push_str(name);
                    put(out, v);
                }
                out.push('"');
                out.push_str(&paint);
                out.push_str("/>");
            }
            Shape::Logo(c, s) => logo_svg(out, *c, *s, &it.stroke),
            _ => {
                out.push_str("<path d=\"");
                for it in &items[i..j] {
                    match &it.shape {
                        Shape::Line(a, b) => {
                            put_at(out, 'M', a.x, a.y);
                            put_at(out, 'L', b.x, b.y);
                        }
                        Shape::Rect(r) => {
                            put_at(out, 'M', r.x0, r.y0);
                            put_at(out, 'L', r.x1, r.y0);
                            put_at(out, 'L', r.x1, r.y1);
                            put_at(out, 'L', r.x0, r.y1);
                            out.push('Z');
                        }
                        Shape::Poly(v) => {
                            for (n, q) in v.iter().enumerate() {
                                put_at(out, if n == 0 { 'M' } else { 'L' }, q.x, q.y);
                            }
                            out.push('Z');
                        }
                        Shape::Text { at, outline, .. } => outline.write(out, at.x, at.y),
                        _ => {}
                    }
                }
                let _ = write!(out, "\"{paint}/>");
            }
        }
        i = j;
    }
}

impl Scene {
    pub fn single(w: Nm, h: Nm, items: Vec<Item>) -> Self {
        Self {
            w,
            h,
            groups: vec![Group {
                dx: 0,
                dy: 0,
                clip: None,
                items,
            }],
            parts: Vec::new(),
        }
    }

    pub fn drawn(w: Nm, h: Nm, cv: Canvas) -> Self {
        Self {
            parts: cv.parts,
            ..Self::single(w, h, cv.items)
        }
    }

    /// The part of the page the grid covers, if there is one.
    pub fn grid_box(&self) -> Option<Rect> {
        let page = Rect {
            x0: 0,
            y0: 0,
            x1: self.w,
            y1: self.h,
        };
        let parts = self.groups.iter().filter_map(|g| {
            let items = g.items.iter();
            let grid = items.filter(|i| i.role.is_grid() || i.role == Role::CentreCross);
            let b = grid.map(|i| i.bounds()).reduce(Rect::union)?;
            let clip = g.clip.unwrap_or(page);
            let seen = Rect {
                x0: (b.x0 + g.dx).max(clip.x0),
                y0: (b.y0 + g.dy).max(clip.y0),
                x1: (b.x1 + g.dx).min(clip.x1),
                y1: (b.y1 + g.dy).min(clip.y1),
            };
            (seen.w() > 0 && seen.h() > 0).then_some(seen)
        });
        parts.reduce(Rect::union)
    }

    /// The whole page as SVG. 1 user unit = 0.001 in, and the width and height
    /// attributes carry the real paper size.
    pub fn to_svg(&self) -> String {
        let mut s = String::with_capacity(64 * 1024);
        // Real inches, so every program that opens the file gets the true size.
        let inch = |nm: Nm| (nm as f64 / IN as f64 * 1e8).round() / 1e8;
        let _ = write!(
            s,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}in" height="{}in" viewBox="0 0 {} {}">"#,
            inch(self.w),
            inch(self.h),
            u(self.w),
            u(self.h)
        );
        let _ = write!(
            s,
            r##"<path d="M0 0L{w} 0L{w} {h}L0 {h}Z" fill="#ffffff"/>"##,
            w = u(self.w),
            h = u(self.h)
        );
        for (n, g) in self.groups.iter().enumerate() {
            if let Some(c) = &g.clip {
                let _ = write!(
                    s,
                    r#"<clipPath id="c{n}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath><g clip-path="url(#c{n})">"#,
                    u(c.x0),
                    u(c.y0),
                    u(c.w()),
                    u(c.h())
                );
            }
            let moved = g.dx != 0 || g.dy != 0;
            if moved {
                let _ = write!(s, r#"<g transform="translate({} {})">"#, u(g.dx), u(g.dy));
            }
            write_items(&mut s, &g.items);
            if moved {
                s.push_str("</g>");
            }
            if g.clip.is_some() {
                s.push_str("</g>");
            }
        }
        s.push_str("</svg>");
        s
    }

    /// Every shape with this role, in its own group's coordinates.
    pub fn role(&self, role: Role) -> Vec<&Item> {
        self.groups
            .iter()
            .flat_map(|g| &g.items)
            .filter(|i| i.role == role)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_the_same_as_floats() {
        let same = |nm: Nm| {
            let mut s = String::new();
            put(&mut s, nm);
            assert_eq!(s, format!("{}", u(nm)), "{nm}");
        };
        // Every small one, then steps of all sizes out past the largest sheet.
        (-60_000..60_000).for_each(same);
        let mut nm = 1;
        for n in 0..200_000 {
            nm = (nm * 48_271 + n) % (200 * IN);
            same(nm);
            same(-nm);
        }
    }
}
