//! Where targets and labels go.
//!
//! Targets sit on a lattice counted in half pitches from the centre of the
//! space they share, so both sides are always equal. When something doesn't
//! fit, fewer whole targets are placed; nothing is ever made smaller.

use crate::model::{Config, GridExtent, Style, MOST_ROWS};
use crate::scene::{p, Anchor, Canvas, Rect, Role, Shape, P, WHITE};
use crate::text::{self, Font, PT};
use crate::units::{scaled, Nm, Size, IN};

/// The least space between two targets, labels included.
pub const GAP: Nm = IN / 10;
/// About the clear space between automatic targets, as on a Letter sheet.
pub const SPARE: Nm = IN;

/// Line weight (thousandths of a point) as a length.
pub fn wt(weight: u32) -> Nm {
    weight as Nm * PT / 1000
}

/// How far a target reaches from its centre, labels included.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reach {
    /// The same to the left and right.
    pub side: Nm,
    pub up: Nm,
    pub down: Nm,
}

impl Reach {
    pub fn all(r: Nm) -> Self {
        Self {
            side: r,
            up: r,
            down: r,
        }
    }

    /// What a target at `c` covers.
    pub fn around(&self, c: P) -> Rect {
        Rect {
            x0: c.x - self.side,
            y0: c.y - self.up,
            x1: c.x + self.side,
            y1: c.y + self.down,
        }
    }

    /// Far enough for both.
    pub fn max(self, o: Self) -> Self {
        Self {
            side: self.side.max(o.side),
            up: self.up.max(o.up),
            down: self.down.max(o.down),
        }
    }
}

/// Grid steps that automatic spacing lands on.
#[derive(Debug, Clone, Copy)]
pub struct Snap {
    pub square: Nm,
    pub divisions: i64,
}

impl Snap {
    pub fn of(cfg: &Config) -> Option<Self> {
        cfg.layout.snap.then(|| Self {
            square: cfg.grid.square.at(cfg.distance),
            divisions: cfg.grid.divisions,
        })
    }
}

/// Targets along one direction.
struct Line {
    /// Half pitches from the centre to the outermost target.
    steps: i64,
    /// Some targets are an odd number of half pitches out.
    odd: bool,
    room: Nm,
    before: Nm,
    after: Nm,
    /// The least pitch that keeps the targets apart.
    least: Nm,
    spacing: Option<Nm>,
    snap: Option<Snap>,
    /// The count was chosen to fill the room, so the pitch has to as well.
    fill: bool,
    /// Reach out toward the edges, instead of leaving as much space at the ends
    /// as between targets.
    wide: bool,
}

fn div_up(a: Nm, b: Nm) -> Nm {
    a.max(0).div_euclid(b) + i64::from(a.max(0) % b != 0)
}

impl Line {
    /// Pitch and shift of the whole line, or None if it can't fit.
    fn solve(&self) -> Option<(Nm, Nm)> {
        if let Some(pitch) = self.pitch(0) {
            return Some((pitch, 0));
        }
        // Labels under the targets make them bottom heavy: balance the block
        // instead, keeping to the grid if possible.
        let raw = (self.before - self.after) / 2;
        let snapped = self.snap.map(|s| {
            let k = (raw as i128 * s.divisions as i128 / s.square.max(1) as i128) as i64;
            scaled(k, s.square, s.divisions)
        });
        snapped
            .into_iter()
            .chain([raw])
            .find_map(|shift| Some((self.pitch(shift)?, shift)))
    }

    fn pitch(&self, shift: Nm) -> Option<Nm> {
        let half = self.room / 2;
        let out = (half + shift - self.before).min(half - shift - self.after);
        if out < 0 {
            return None;
        }
        if self.steps == 0 {
            return Some(self.room);
        }
        let lo = self.least;
        let hi = 2 * out / self.steps;
        if let Some(set) = self.spacing {
            // Too close together: use every second (third...) place.
            let pitch = set.max(2) * div_up(lo, set.max(2)).max(1);
            return (pitch <= hi).then_some(pitch);
        }
        if lo > hi {
            return None;
        }
        let even = self.room / (self.steps + 1);
        let ideal = match self.wide {
            true => even.max((even + hi) / 2),
            false => even,
        };
        let whole = if self.odd { 2 } else { 1 };
        for (unit, div) in self
            .snap
            .iter()
            .flat_map(|s| [(s.square * whole, 1), (s.square * whole, s.divisions)])
        {
            // One step is unit / div.
            let (first, last) = (div_up(lo * div, unit), hi * div / unit);
            if first <= last {
                let k = ((ideal * div + unit / 2) / unit).clamp(first, last);
                let pitch = scaled(k, unit, div) / 2 * 2;
                // Not if the grid would leave room for more at both ends.
                let used = self.steps * pitch + self.before + self.after;
                let wasted = self.room - used > 2 * pitch && ideal <= hi;
                if (lo..=hi).contains(&pitch) && !(self.fill && wasted) {
                    return Some(pitch);
                }
            }
        }
        Some(ideal.clamp(lo, hi) / 2 * 2)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Cell {
    pub c: P,
    /// The space this target may use, centred on it.
    pub room: Rect,
    /// Whether it is in the middle of the others.
    pub middle: bool,
}

/// How many half pitches out the furthest of `at` is, and whether any is an odd
/// number out.
fn far(at: impl Iterator<Item = i64>) -> (i64, bool) {
    at.fold((0, false), |(m, odd), h| {
        (m.max(h.abs()), odd | (h % 2 != 0))
    })
}

/// The pitch nearest `ideal` that keeps targets on grid lines, however many
/// there are: with an even number, half a pitch has to be on one too.
fn natural(ideal: Nm, least: Nm, snap: Option<Snap>) -> Nm {
    let ideal = ideal.max(least);
    let near = |(unit, div): (Nm, i64)| {
        let k = ((ideal * div + unit / 2) / unit.max(1)).max(div_up(least * div, unit.max(1)));
        Some(scaled(k, unit, div)).filter(|p| (ideal * 7 / 10..=ideal * 27 / 20).contains(p))
    };
    snap.and_then(|s| near((2 * s.square, 1)).or_else(|| near((2 * s.square, s.divisions))))
        .unwrap_or(ideal)
        .max(2)
}

/// Half-pitch positions of `n` targets about the middle.
fn spread(n: i64) -> impl Iterator<Item = i64> {
    (0..n).map(move |i| 2 * i - (n - 1))
}

pub struct Placer<'a> {
    pub cfg: &'a Config,
    /// Where targets and labels may go.
    pub room: Rect,
    pub spacing: (Option<Nm>, Option<Nm>),
}

impl<'a> Placer<'a> {
    pub fn new(cfg: &'a Config, room: Rect) -> Self {
        let at = |s: Option<Size>| s.map(|s| s.at(cfg.distance));
        Self {
            cfg,
            room,
            spacing: (at(cfg.layout.spacing_x), at(cfg.layout.spacing_y)),
        }
    }

    fn across(&self, steps: i64, odd: bool, r: Reach) -> Line {
        Line {
            steps,
            odd,
            room: self.room.w(),
            before: r.side,
            after: r.side,
            least: 2 * r.side + GAP,
            spacing: self.spacing.0,
            snap: Snap::of(self.cfg),
            fill: false,
            wide: self.cfg.style == Style::SightIn,
        }
    }

    fn down(&self, steps: i64, odd: bool, r: Reach) -> Line {
        Line {
            room: self.room.h(),
            before: r.up,
            after: r.down,
            least: r.up + r.down + GAP,
            spacing: self.spacing.1,
            ..self.across(steps, odd, r)
        }
    }

    /// How many targets suit `line`, and about how far apart they are. The
    /// distance doesn't depend on the room, so more room never means fewer.
    fn suits(line: &Line, spare: Nm) -> (i64, Nm) {
        let need = line.before + line.after;
        let pitch = match line.spacing {
            Some(set) => set.max(2) * div_up(line.least, set.max(2)).max(1),
            None => natural(need + spare, line.least, line.snap),
        };
        // Centred, whatever the labels under the targets need.
        let ends = line.room - 2 * line.before.max(line.after);
        let fit = if ends < 0 { 1 } else { 1 + ends / pitch };
        let n = match line.spacing {
            Some(_) => fit,
            None => fit.min(line.room / pitch),
        };
        (n.clamp(1, MOST_ROWS), pitch)
    }

    /// Rows and columns that suit the sheet, and the least space each column
    /// will get. `r` is how far a target reaches with any label.
    pub fn suited(&self, r: Reach) -> (i64, i64, Nm) {
        let r = self.balanced(r);
        let (cols, pitch) = Self::suits(&self.across(1, false, r), SPARE);
        let (rows, _) = Self::suits(&self.down(1, false, r), SPARE);
        (rows, cols, pitch)
    }

    /// How many targets suit one row, about `spare` apart.
    pub fn suited_row(&self, side: Nm, spare: Nm) -> i64 {
        let line = Line {
            snap: None,
            ..self.across(1, false, Reach::all(side))
        };
        Self::suits(&line, spare).0
    }

    /// Rows and columns for a pattern that repeats every second one, so it
    /// needs an odd number of both, three at the least. A single row or column
    /// is any length. `motif` is the pattern at its smallest.
    pub fn suited_odd(&self, r: Reach, motif: &[(i64, i64)]) -> (i64, i64) {
        let (rows, cols, _) = self.suited(r);
        let r = self.balanced(r);
        let odd = |n: i64| ((n - 1) / 2 * 2 + 1).max(3);
        // Three may still fit closer together.
        let wide = cols >= 3 || self.across(2, false, r).pitch(0).is_some();
        let tall = rows >= 3 || self.pitch_down(motif, r, false).is_some();
        match (wide, tall) {
            (true, true) => (odd(rows), odd(cols)),
            (true, false) => (1, cols.max(3)),
            (false, _) if rows > 1 => (rows, 1),
            (false, _) => (1, cols),
        }
    }

    /// Centres across the sheet, with fewer than `n` if they don't fit.
    pub fn row(&self, n: i64, side: Nm, fill: bool) -> Vec<Nm> {
        let mid = self.room.centre().x;
        (1..=n)
            .rev()
            .find_map(|n| {
                let line = self.across(n - 1, n % 2 == 0, Reach::all(side));
                let (pitch, _) = Line { fill, ..line }.solve()?;
                Some(spread(n).map(|h| mid + h * (pitch / 2)).collect())
            })
            .unwrap_or_default()
    }

    /// The most of `rows` and `cols` that fit, with their pitch and shift.
    fn fit(&self, rows: i64, cols: i64, r: Reach) -> Option<[(i64, (Nm, Nm)); 2]> {
        let own = &self.cfg.layout;
        // Loads are counted by the powder and sight-in rows are kept odd, not to
        // fill the room.
        let fills = !matches!(self.cfg.style, Style::LoadDev | Style::SightIn);
        let most = |n: i64, fill: bool, line: &dyn Fn(i64, bool) -> Line| {
            (1..=n).rev().find_map(|n| {
                let line = line(n - 1, n % 2 == 0);
                Some((n, Line { fill, ..line }.solve()?))
            })
        };
        Some([
            most(rows, fills && own.rows == 0, &|n, odd| self.down(n, odd, r))?,
            most(cols, fills && own.cols == 0, &|n, odd| {
                self.across(n, odd, r)
            })?,
        ])
    }

    /// How many of `rows` and `cols` fit.
    pub fn most(&self, rows: i64, cols: i64, r: Reach) -> (i64, i64) {
        let fit = self.fit(rows, cols, self.balanced(r));
        fit.map_or((0, 0), |[rows, cols]| (rows.0, cols.0))
    }

    /// Rows and columns, row by row from the top left. Rows or columns that
    /// don't fit are left out.
    pub fn grid(&self, rows: i64, cols: i64, r: Reach) -> Vec<Cell> {
        let r = self.balanced(r);
        let Some([(rows, y), (cols, x)]) = self.fit(rows, cols, r) else {
            return Vec::new();
        };
        let at: Vec<_> = spread(rows)
            .flat_map(|j| spread(cols).map(move |i| (i, j)))
            .collect();
        self.cells(&at, x, y, r)
    }

    /// The pitch down the sheet for a pattern centred on it. When rows have to
    /// be closer than two targets above each other, targets in one column
    /// still keep their distance, and other columns are clear anyway.
    fn pitch_down(&self, at: &[(i64, i64)], r: Reach, fill: bool) -> Option<Nm> {
        let (steps, odd) = far(at.iter().map(|a| a.1));
        let line = Line {
            fill,
            ..self.down(steps, odd, r)
        };
        let own = self.cfg.grid.extent == GridExtent::Target;
        line.pitch(0).or_else(|| {
            let mut all = at.to_vec();
            all.sort();
            let above = all.windows(2).filter(|w| w[0].0 == w[1].0);
            let apart = above.map(|w| w[1].1 - w[0].1).min().unwrap_or(2 * steps);
            if own || apart <= 2 {
                return None;
            }
            // As far apart as there is room for, near enough.
            let most = (self.room.h() - 2 * r.up.max(r.down)).max(0) / steps;
            let least = div_up(2 * line.least, apart).max(most * 3 / 4);
            Line { least, ..line }.pitch(0)
        })
    }

    /// Targets at any half-pitch positions, centred on the sheet, or None if
    /// they don't all fit. `fill` = there are as many as the sheet suits.
    pub fn pattern(&self, at: &[(i64, i64)], r: Reach, fill: bool) -> Option<Vec<Cell>> {
        let r = self.balanced(r);
        let (steps, odd) = far(at.iter().map(|a| a.0));
        let across = self.across(steps, odd, r);
        let x = Line { fill, ..across }.pitch(0)?;
        let y = self.pitch_down(at, r, fill)?;
        Some(self.cells(at, (x, 0), (y, 0), r))
    }

    /// More targets than any [`pattern`](Self::pattern) could have here: at
    /// least a pitch apart in each column, and columns half a pitch apart.
    pub fn holds_at_most(&self, r: Reach) -> i64 {
        let (wide, tall) = (2 * r.side, r.up + r.down);
        let cols = 1 + 2 * (self.room.w() - wide).max(0) / (wide + GAP);
        let rows = 1 + (self.room.h() - tall).max(0) / (tall + GAP);
        cols * rows
    }

    /// A grid of its own is centred on its target, so it needs equal room
    /// above and below.
    fn balanced(&self, mut r: Reach) -> Reach {
        if self.cfg.grid.extent == GridExtent::Target {
            r.up = r.up.max(r.down);
            r.down = r.up;
        }
        r
    }

    /// What positions are measured from: the middle, or where that was moved.
    pub fn origin(&self) -> P {
        let (l, mid) = (&self.cfg.layout, self.room.centre());
        match l.auto_centre {
            true => mid,
            false => p(mid.x + l.offset_x, mid.y + l.offset_y),
        }
    }

    /// The space around each target placed by hand: even on both sides, and
    /// clear of the edges and the other targets. As between rows and columns, a
    /// target keeps to its half both ways if it still fits in that, or else
    /// only the way the other one is farther.
    pub fn share(&self, at: &[P], r: Reach) -> Vec<Cell> {
        let (u, tall) = (self.room, r.up.max(r.down));
        // Only a grid of its own needs to know.
        if self.cfg.grid.extent != GridExtent::Target {
            let one = |&c: &P| Cell {
                c,
                room: u,
                middle: false,
            };
            return at.iter().map(one).collect();
        }
        let room = |c: P| {
            let (mut hx, mut hy) = ((c.x - u.x0).min(u.x1 - c.x), (c.y - u.y0).min(u.y1 - c.y));
            for o in at.iter().filter(|o| **o != c) {
                let (dx, dy) = ((o.x - c.x).abs(), (o.y - c.y).abs());
                let (sx, sy) = ((dx - GAP) / 2, (dy - GAP) / 2);
                if dx >= dy || sx >= r.side {
                    hx = hx.min(sx);
                }
                if dx < dy || sy >= tall {
                    hy = hy.min(sy);
                }
            }
            Rect::around(c, hx.max(0), hy.max(0))
        };
        let one = |&c: &P| Cell {
            c,
            room: room(c),
            middle: false,
        };
        at.iter().map(one).collect()
    }

    fn cells(&self, at: &[(i64, i64)], x: (Nm, Nm), y: (Nm, Nm), r: Reach) -> Vec<Cell> {
        let (mid, u) = (self.origin(), self.room);
        let mut on: Vec<(P, bool)> = at
            .iter()
            .map(|&(i, j)| {
                let c = p(mid.x + i * (x.0 / 2), mid.y + j * (y.0 / 2) + y.1);
                (c, (i, j) == (0, 0))
            })
            .collect();
        on.retain(|(c, _)| u.contains(&r.around(*c)));
        // Those left off the sheet take no room from the ones on it.
        let one_col = on.iter().all(|(c, _)| c.x == on[0].0.x);
        let one_row = on.iter().all(|(c, _)| c.y == on[0].0.y);
        on.into_iter()
            .map(|(c, middle)| {
                let half = |pitch: Nm, single: bool| match single {
                    true => Nm::MAX,
                    false => (pitch - GAP) / 2,
                };
                let hx = half(x.0, one_col).min(c.x - u.x0).min(u.x1 - c.x);
                let hy = half(y.0, one_row).min(c.y - u.y0).min(u.y1 - c.y);
                Cell {
                    c,
                    room: Rect::around(c, hx, hy),
                    middle,
                }
            })
            .collect()
    }
}

/// Lines of text centred on one point, on a white patch.
#[derive(Debug, Clone)]
pub struct Label {
    lines: Vec<String>,
    size: Nm,
    pub half_w: Nm,
    half_h: Nm,
}

impl Label {
    /// Text gets smaller if it must to fit `room`; None if even 4 pt is too wide.
    pub fn new(lines: Vec<String>, size: Nm, room: Nm) -> Option<Self> {
        let lines: Vec<String> = lines.into_iter().filter(|l| !l.trim().is_empty()).collect();
        if lines.is_empty() {
            return None;
        }
        let full = Self::half_width(&lines, size);
        let (size, half_w) = if 2 * full <= room {
            (size, full)
        } else {
            // Width follows size; a hair less covers rounding.
            let size = (size as i128 * room.max(0) as i128 / (2 * full) as i128) as Nm * 99 / 100;
            (size, Self::half_width(&lines, size))
        };
        (size >= 4 * PT).then_some(Self {
            half_h: Self::half_height(&lines, size),
            lines,
            size,
            half_w,
        })
    }

    /// The longest of `texts` that fits, as large as [`even_out`](Self::even_out)
    /// would make it. Every letter is as wide as the next in this font, so one of
    /// each length is enough to try.
    pub fn longest(texts: impl Iterator<Item = String>, size: Nm, room: Nm) -> Option<Self> {
        let mut each: Vec<String> = Vec::new();
        for t in texts {
            if !each.iter().any(|e| e.len() == t.len()) {
                each.push(t);
            }
        }
        each.sort_by_key(|t| std::cmp::Reverse(t.len()));
        each.into_iter()
            .find_map(|t| Self::new(vec![t], size, room))
    }

    fn half_width(lines: &[String], size: Nm) -> Nm {
        let w = lines.iter().map(|l| text::width(Font::Mono, size, 0, l));
        w.max().unwrap_or(0) / 2 + size * 2 / 5
    }

    fn half_height(lines: &[String], size: Nm) -> Nm {
        Self::step(size) * lines.len() as Nm / 2
    }

    /// Give every label the smallest one's type and the largest one's patch, so
    /// they read as a set and opposite patches match.
    pub fn even_out(all: &mut [Option<Self>]) {
        let size = all.iter().flatten().map(|l| l.size).min().unwrap_or(0);
        for l in all.iter_mut().flatten().filter(|l| l.size != size) {
            l.size = size;
            l.half_w = Self::half_width(&l.lines, size);
            l.half_h = Self::half_height(&l.lines, size);
        }
        let most = |f: fn(&Self) -> Nm| all.iter().flatten().map(f).max().unwrap_or(0);
        let (w, h) = (most(|l| l.half_w), most(|l| l.half_h));
        all.iter_mut()
            .flatten()
            .for_each(|l| (l.half_w, l.half_h) = (w, h));
    }

    /// From one line of text to the next.
    fn step(size: Nm) -> Nm {
        size * 27 / 20
    }

    /// Cut the patches of labels side by side to the tallest one's text.
    pub fn level(row: &mut [&mut Self]) {
        let own = row.iter().map(|l| Self::half_height(&l.lines, l.size));
        let h = own.max().unwrap_or(0);
        row.iter_mut().for_each(|l| l.half_h = h);
    }

    pub fn half_h(&self) -> Nm {
        self.half_h
    }

    pub fn at(&self, c: P) -> Rect {
        Rect::around(c, self.half_w, self.half_h())
    }

    /// Text starts at the top of the patch, so labels side by side have their
    /// first lines level.
    pub fn draw(&self, cv: &mut Canvas, c: P) {
        cv.fill_rect(Role::Knockout, self.at(c), WHITE);
        let top = c.y - self.half_h;
        for (i, s) in self.lines.iter().enumerate() {
            let y = top + (2 * i as Nm + 1) * Self::step(self.size) / 2 + self.size * 3 / 8;
            cv.text(
                Role::Label,
                p(c.x, y),
                Anchor::Middle,
                Font::Mono,
                self.size,
                0,
                s,
            );
        }
    }
}

/// Every label and patch already drawn, so nothing else is put there.
pub fn patches(cv: &Canvas) -> impl Iterator<Item = Rect> + '_ {
    cv.items
        .iter()
        .filter(|i| i.role == Role::Knockout && matches!(i.shape, Shape::Rect(_)))
        .map(|i| i.bounds())
}
