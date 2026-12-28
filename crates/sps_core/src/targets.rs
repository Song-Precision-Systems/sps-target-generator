//! Every target style. Each one fills the space it is given, centred on it.

use crate::card;
use crate::grid;
use crate::model::*;
use crate::parts;
use crate::place::{patches, wt, Cell, Label, Placer, Reach, GAP, SPARE};
use crate::scene::{p, Anchor, Canvas, Item, Rect, Role, Shape, P, WHITE};
use crate::text::{Font, PT};
use crate::units::{fmt_distance, fmt_measured, scaled, trim, Nm, Size, IN, MM};
use crate::zero;
use std::sync::Arc;

/// How many targets a sheet has room for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Count {
    /// Aim points, dots, bulls, plates or whole figures, as the style has them.
    pub drawn: i64,
    /// Rows and columns, for styles that have them. A rack's columns are the
    /// plates in each row.
    pub rows: i64,
    pub cols: i64,
    /// From one column to the next and one row to the next; 0 if there is one.
    pub apart: (Nm, Nm),
    /// Different simulated distances, for steel.
    pub distances: i64,
    /// Said when a typed number doesn't fit: "3 of 5 bulls fit".
    pub short: Option<String>,
    /// Each target, for styles whose targets can be placed by hand.
    pub targets: Vec<Target>,
    /// The width and height there are for targets.
    pub room: (Nm, Nm),
    /// The aim point with others all around it, for styles that have one.
    pub middle: Option<Middle>,
}

/// The aim point in the middle, which can look different from the others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Middle {
    /// Which target it is.
    pub at: usize,
    /// The largest it can be without touching another.
    pub most: Nm,
    /// Whether it is drawn with settings of its own.
    pub own: bool,
}

/// One target that can be placed by hand, and how far it can be changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    /// From what positions are measured from.
    pub x: Nm,
    pub y: Nm,
    pub size: Nm,
    /// Everything it covers, labels included.
    pub covers: Rect,
    /// Whether it is on the sheet. One that would be cut off is left out.
    pub fits: bool,
    /// The least and most `x` and `y` that keep it on the sheet.
    pub across: (Nm, Nm),
    pub down: (Nm, Nm),
    /// The largest size that stays on the sheet where it is.
    pub most: Nm,
}

/// How much of a target to work out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    /// All of it, to draw.
    Sheet,
    /// What there is and where.
    Count,
    /// Only how many there are. Targets placed by hand still say where.
    Number,
}

/// The targets that [`draw`] puts in `area`.
pub fn count(cfg: &Config, area: Rect, want: Want) -> Count {
    let mut d = Draw::new(cfg, grid::fitted(cfg, area));
    d.want = want;
    d.placed(0);
    d.count
}

/// Draw the grid and targets in `area`, and say how many, and how many squares
/// apart the marks of a grid of dots or crosses are. `page` counts load
/// development sheets.
pub fn draw(cv: &mut Canvas, cfg: &Config, area: Rect, page: i64) -> (Count, i64) {
    if area.w() <= 0 || area.h() <= 0 {
        return (Count::default(), 1);
    }
    let area = grid::fitted(cfg, area);
    let own_grids = cfg.grid.extent == GridExtent::Target;
    let mut d = Draw::new(cfg, area);
    let (cells, reach) = d.placed(page);
    let grids: Vec<Rect> = if own_grids {
        cells.iter().map(|c| own_grid(cfg, c, reach)).collect()
    } else {
        vec![area]
    };
    // The same on all of them, so that one note is true of every grid.
    let every = grid::every(cfg, &grids);
    for r in &grids {
        grid::draw(cv, cfg, *r, every);
        if cfg.grid.style != GridStyle::None {
            cv.mark("/grid/square", *r);
        }
    }
    if cfg.style == Style::SightIn && cfg.options.sight.cross {
        let labels: Vec<Rect> = patches(&d.cv).collect();
        for r in &grids {
            centre_cross(cv, *r, cfg.options.sight.cross_weight, &labels);
        }
    }
    parts::mark(cv, cfg, &d.count, &d.cv.items);
    cv.items.append(&mut d.cv.items);
    (d.count, every as i64)
}

/// A grid around one target: whole squares if they hold the target, or else
/// all the space there is, with equal part-squares.
fn own_grid(cfg: &Config, cell: &Cell, reach: Reach) -> Rect {
    let square = cfg.grid.square.at(cfg.distance).max(1);
    let half = |room: Nm, need: Nm| {
        let whole = room / square * square;
        if whole > 0 && whole >= need {
            whole
        } else {
            room
        }
    };
    Rect::around(
        cell.c,
        half(cell.room.w() / 2, reach.side),
        half(cell.room.h() / 2, reach.up.max(reach.down)),
    )
}

const CROSS: &str = "/options/sight/cross";

/// Two lines through the middle of `r`, broken where a label is.
fn centre_cross(cv: &mut Canvas, r: Rect, weight: u32, labels: &[Rect]) {
    let c = r.centre();
    let gaps = |from: Nm, to: Nm, mut hits: Vec<(Nm, Nm)>| {
        hits.sort();
        let (mut at, mut out) = (from, Vec::new());
        for (a, b) in hits {
            if a > at {
                out.push((at, a.min(to)));
            }
            at = at.max(b);
        }
        if at < to {
            out.push((at, to));
        }
        out
    };
    let on = |l: &&Rect| l.touches(&r);
    let hits = labels
        .iter()
        .filter(on)
        .filter(|l| l.x0 <= c.x && l.x1 >= c.x);
    for (a, b) in gaps(r.y0, r.y1, hits.map(|l| (l.y0, l.y1)).collect()) {
        cv.line(Role::CentreCross, p(c.x, a), p(c.x, b), weight);
        cv.mark(
            CROSS,
            Rect {
                x0: c.x,
                y0: a,
                x1: c.x,
                y1: b,
            },
        );
    }
    let hits = labels
        .iter()
        .filter(on)
        .filter(|l| l.y0 <= c.y && l.y1 >= c.y);
    for (a, b) in gaps(r.x0, r.x1, hits.map(|l| (l.x0, l.x1)).collect()) {
        cv.line(Role::CentreCross, p(a, c.y), p(b, c.y), weight);
        cv.mark(
            CROSS,
            Rect {
                x0: a,
                y0: c.y,
                x1: b,
                y1: c.y,
            },
        );
    }
}

struct Draw<'a> {
    cfg: &'a Config,
    place: Placer<'a>,
    cv: Canvas,
    text: Nm,
    line: u32,
    count: Count,
    /// What follows the part that is wanted can be left out.
    want: Want,
}

/// Whether all of `boxes` are in `room`, clear of what is there and each other.
fn is_clear(boxes: &[Rect], room: &Rect, taken: &[Rect]) -> bool {
    boxes.iter().enumerate().all(|(n, b)| {
        let others = taken.iter().chain(&boxes[n + 1..]);
        room.contains(b) && !others.into_iter().any(|t| t.touches(b))
    })
}

type Placed = (Vec<Cell>, Reach);

/// The target uses all the room it is given.
const FILLS: Reach = Reach {
    side: Nm::MAX,
    up: Nm::MAX,
    down: Nm::MAX,
};

fn many(one: &str) -> String {
    format!("{one}{}", if one.ends_with('x') { "es" } else { "s" })
}

/// "1 dot", "9 dots".
pub fn some(n: i64, one: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        _ => format!("{n} {}", many(one)),
    }
}

impl<'a> Draw<'a> {
    fn new(cfg: &'a Config, area: Rect) -> Self {
        let mut pad = IN / 20 + wt(cfg.grid.border_weight) / 4 * 2;
        if cfg.grid.style == GridStyle::EdgeTicks && cfg.grid.extent == GridExtent::Sheet {
            pad += grid::EDGE;
        }
        let room = Rect {
            x0: area.x0 + pad,
            y0: area.y0 + pad,
            x1: area.x1 - pad,
            y1: area.y1 - pad,
        };
        Self {
            cfg,
            place: Placer::new(cfg, room),
            cv: Canvas::new(&cfg.ink),
            text: wt(cfg.layout.text_size),
            line: cfg.layout.line_weight,
            count: Count {
                room: (room.w().max(0), room.h().max(0)),
                ..Count::default()
            },
            want: Want::Sheet,
        }
    }

    /// To draw one target here that looks as `cfg` says.
    fn like<'b>(&self, cfg: &'b Config) -> Draw<'b> {
        Draw {
            cfg,
            place: Placer::new(cfg, self.place.room),
            cv: Canvas::new(&cfg.ink),
            text: self.text,
            line: cfg.layout.line_weight,
            count: Count::default(),
            want: self.want,
        }
    }

    fn counting(&self) -> bool {
        self.want != Want::Sheet
    }

    fn placed(&mut self, page: i64) -> Placed {
        let room = self.place.room;
        if room.w() <= 0 || room.h() <= 0 {
            return Default::default();
        }
        self.style(page)
    }

    /// Note how many targets there are, and how many were asked for if someone
    /// typed a number.
    fn counted(&mut self, drawn: i64, asked: Option<i64>, one: &str) {
        self.count.drawn = drawn;
        match asked {
            Some(asked) => self.fits(drawn, asked, one),
            None if drawn == 0 => self.count.short = Some(format!("No {} fit", many(one))),
            None => {}
        }
    }

    /// Say so if only some of what was asked for fits. The first to say so is
    /// the most important.
    fn fits(&mut self, fit: i64, asked: i64, one: &str) {
        if fit < asked && self.count.short.is_none() {
            self.count.short = Some(format!("{fit} of {} fit", some(asked, one)));
        }
    }

    /// Rows and columns: as typed, or else whatever `suits` the sheet.
    fn asked(&self, suits: (i64, i64)) -> (i64, i64) {
        let l = &self.cfg.layout;
        let pick = |typed: i64, suits: i64| if typed > 0 { typed } else { suits };
        (pick(l.rows, suits.0), pick(l.cols, suits.1))
    }

    /// Count rows and columns of targets.
    fn counted_grid(&mut self, cells: &[Cell], (rows, cols): (i64, i64), one: &str) {
        let l = &self.cfg.layout;
        let typed = l.rows > 0 || l.cols > 0;
        let row = cells.iter().take_while(|c| c.c.y == cells[0].c.y).count();
        self.count.cols = row as i64;
        self.count.rows = (cells.len() / row.max(1)) as i64;
        let from_first = |i: usize| {
            cells
                .get(i)
                .map(|c| (c.c.x - cells[0].c.x, c.c.y - cells[0].c.y))
        };
        self.count.apart = (
            from_first(1).filter(|_| row > 1).map_or(0, |d| d.0),
            from_first(row).map_or(0, |d| d.1),
        );
        self.counted(cells.len() as i64, typed.then_some(rows * cols), one);
    }

    /// Room for a target of radius `r` with any number on one side.
    fn numbered(&self, r: Nm, side: LabelSide) -> Reach {
        let any = Label::new(vec!["8888".into()], self.text, self.place.room.w());
        let on = self.cfg.layout.numbering;
        self.labelled(r, &[any.filter(|_| on)], side)
    }

    fn style(&mut self, page: i64) -> Placed {
        if self.cfg.by_hand() {
            return self.by_hand(page);
        }
        match self.cfg.style {
            Style::SightIn | Style::AimGrid => self.aims(),
            Style::DotDrill => self.dots(),
            Style::LoadDev => self.loads(page),
            Style::TallTarget => self.tall(),
            Style::BoxTest => self.box_test(),
            Style::MultiBull => self.bulls(),
            Style::Ladder => self.figures(Reach::all(self.aim_reach()), "ladder", Self::ladder),
            Style::Steel | Style::PlateRack => {
                // Spacing is between plates here, not between racks.
                let spacing = std::mem::take(&mut self.place.spacing);
                let least = Reach::all(MM);
                let (rows, cols) = self.asked((1, 1));
                let cells = self.place.grid(rows, cols, least);
                self.place.spacing = spacing;
                self.fits(cells.len() as i64, rows * cols, "rack");
                let mut last = None;
                for c in &cells {
                    let (room, before) = ((c.room.w(), c.room.h()), self.count.drawn);
                    match last {
                        // As many plates as the one before it.
                        Some((same, plates)) if same == room && self.counting() => {
                            self.count.drawn += plates;
                        }
                        _ => {
                            self.plates(c);
                            last = Some((room, self.count.drawn - before));
                        }
                    }
                }
                if self.count.drawn == 0 {
                    self.counted(0, None, "plate");
                }
                (cells, FILLS)
            }
            Style::Blank => {
                let (rows, cols) = self.asked((1, 1));
                let cells = self.place.grid(rows, cols, Reach::default());
                if self.cfg.grid.extent == GridExtent::Target {
                    self.counted_grid(&cells, (rows, cols), "grid");
                }
                (cells, Reach::default())
            }
        }
    }

    /// Rows and columns of targets that each fill the space they get.
    fn figures(&mut self, least: Reach, one: &str, draw: fn(&mut Self, &Cell)) -> Placed {
        let (rows, cols) = self.asked((1, 1));
        let cells = self.place.grid(rows, cols, least);
        self.counted_grid(&cells, (rows, cols), one);
        // Centred, the first is in a corner with the least room: what fits there
        // fits everywhere, so it is enough to count.
        let one = self.counting() && self.cfg.layout.auto_centre;
        let some = if one { 1 } else { cells.len() };
        cells.iter().take(some).for_each(|c| draw(self, c));
        (cells, FILLS)
    }

    fn at(&self, s: Size) -> Nm {
        s.at(self.cfg.distance)
    }

    // ---- Shared parts ----

    fn aim_reach(&self) -> Nm {
        let a = &self.cfg.aim;
        let shape = match a.shape {
            AimShape::None => 0,
            _ => self.at(a.size) / 2 + self.aim_stroke(),
        };
        shape.max(self.at(a.dot) / 2)
    }

    /// How far the aim shape's outline reaches past its size. A dot has none.
    fn aim_stroke(&self) -> Nm {
        match self.cfg.aim.shape {
            AimShape::Dot | AimShape::None => 0,
            _ => wt(self.cfg.aim.weight) / 2,
        }
    }

    fn aim(&mut self, c: P) {
        self.shape(Role::Aim, c, self.at(self.cfg.aim.size));
    }

    /// The aim point's shape, `size` across, with its centre dot.
    fn shape(&mut self, role: Role, c: P, size: Nm) {
        let a = &self.cfg.aim;
        let (h, w) = (size / 2, a.weight);
        let ink = self.cv.ink.clone();
        if h > 0 {
            match a.shape {
                AimShape::Diamond => self.cv.poly(role, diamond(c, h), w, a.filled),
                AimShape::Dot => self.cv.disc(role, c, h),
                AimShape::Square => self.cv.rect(role, Rect::around(c, h, h), w),
                AimShape::Ring => self.cv.circle(role, c, h, w),
                AimShape::Cross => {
                    self.cv.line(role, p(c.x - h, c.y), p(c.x + h, c.y), w);
                    self.cv.line(role, p(c.x, c.y - h), p(c.x, c.y + h), w);
                }
                AimShape::None => {}
            }
            if a.filled && matches!(a.shape, AimShape::Square | AimShape::Ring) {
                if let Some(i) = self.cv.items.last_mut() {
                    i.fill = Some(ink.clone());
                }
            }
        }
        let dot = self.at(a.dot) / 2;
        if dot > 0 {
            let solid = match a.shape {
                AimShape::Dot => true,
                AimShape::None | AimShape::Cross => false,
                _ => a.filled,
            };
            // On a solid shape the dot has to be white to show.
            let white = solid && dot < h;
            self.cv.ink = if white { WHITE.into() } else { ink.clone() };
            self.cv.disc(role, c, dot);
            self.cv.ink = ink;
        }
    }

    /// The longest of the numbers up to `n`, which decides the room they need.
    fn longest(&self, n: i64) -> Option<Label> {
        if !self.cfg.layout.numbering {
            return None;
        }
        let each_length = std::iter::successors(Some(1), |v| Some(10 * v));
        let texts = each_length.take_while(|v| *v <= n).map(|v| v.to_string());
        Label::longest(texts, self.text, self.place.room.w())
    }

    /// "1", "2"... or nothing if numbering is off.
    fn numbers(&self, n: i64) -> Vec<Option<Label>> {
        let mut all: Vec<_> = (1..=n)
            .map(|i| {
                let on = self.cfg.layout.numbering;
                on.then(|| Label::new(vec![i.to_string()], self.text, self.place.room.w()))?
            })
            .collect();
        Label::even_out(&mut all);
        all
    }

    /// Space from a target to its label.
    fn near(&self) -> Nm {
        self.text / 2
    }

    /// Room for a target of radius `r` with the largest of `labels` on one side.
    fn labelled(&self, r: Nm, labels: &[Option<Label>], side: LabelSide) -> Reach {
        let mut out = Reach::all(r);
        for l in labels.iter().flatten() {
            out.side = out.side.max(l.half_w);
            let far = r + self.near() + 2 * l.half_h();
            match side {
                LabelSide::Below => out.down = out.down.max(far),
                LabelSide::Above => out.up = out.up.max(far),
            }
        }
        out
    }

    fn label(&mut self, l: &Option<Label>, c: P, r: Nm, side: LabelSide) {
        if let Some(l) = l {
            let d = r + self.near() + l.half_h();
            let y = match side {
                LabelSide::Below => c.y + d,
                LabelSide::Above => c.y - d,
            };
            l.draw(&mut self.cv, p(c.x, y));
        }
    }

    // ---- Targets placed by hand ----

    /// The width of one target, and how far its outline reaches past that.
    fn one(&self) -> (Nm, Nm) {
        let o = &self.cfg.options;
        match self.cfg.style {
            Style::DotDrill => (self.at(o.dots.largest) / 2 * 2, self.aim_stroke()),
            Style::LoadDev => (self.at(o.load.bull), wt(self.line) / 2),
            Style::MultiBull => {
                let size = self.at(o.bull.outer).max(self.at(o.bull.inner));
                (size, wt(self.line) / 2)
            }
            _ => (self.at(self.cfg.aim.size), self.aim_stroke()),
        }
    }

    /// How far one target reaches without labels.
    fn radius(&self, (size, stroke): (Nm, Nm)) -> Nm {
        match self.cfg.style {
            Style::DotDrill => (size / 2 + stroke).max(self.at(self.cfg.aim.dot) / 2),
            Style::LoadDev | Style::MultiBull => (size / 2 + stroke).max(self.aim_reach()),
            _ => self.aim_reach(),
        }
    }

    fn label_side(&self) -> LabelSide {
        match self.cfg.style {
            Style::DotDrill => self.cfg.options.dots.number_side,
            Style::LoadDev => self.cfg.options.load.label_side,
            _ => LabelSide::Below,
        }
    }

    /// Remember a target of radius `r` that covers `reach`.
    fn note(&mut self, c: P, (size, stroke): (Nm, Nm), r: Nm, reach: Reach) {
        let (u, o) = (self.place.room, self.place.origin());
        let slack = (c.x - u.x0)
            .min(u.x1 - c.x)
            .min(c.y - u.y0 - (reach.up - r))
            .min(u.y1 - c.y - (reach.down - r));
        let covers = reach.around(c);
        self.count.targets.push(Target {
            x: c.x - o.x,
            y: c.y - o.y,
            size,
            covers,
            fits: u.contains(&covers),
            across: (u.x0 + reach.side - o.x, u.x1 - reach.side - o.x),
            down: (u.y0 + reach.up - o.y, u.y1 - reach.down - o.y),
            most: 2 * (slack - stroke),
        });
    }

    /// Every target exactly where it was put, drawn as rows and columns of them
    /// are. One that would be cut off by the edge is left out.
    fn by_hand(&mut self, page: i64) -> Placed {
        let low = self.zeroing();
        if low.is_some() {
            // Better a sheet without the dot than one without a target.
            let fit = |d: &Self| d.count.targets.iter().filter(|t| t.fits).count();
            let want = std::mem::replace(&mut self.want, Want::Count);
            self.spots(page, None);
            let most = fit(self);
            self.spots(page, low);
            self.want = want;
            if fit(self) < most {
                self.count.short = Some("The zeroing dot doesn't fit".into());
                return self.drawn_by_hand(page, None);
            }
        }
        self.drawn_by_hand(page, low)
    }

    fn drawn_by_hand(&mut self, page: i64, low: Option<Nm>) -> Placed {
        let placed = self.spots(page, low);
        let all = &self.count.targets;
        let gone: Vec<usize> = (1..=all.len()).filter(|n| !all[n - 1].fits).collect();
        self.count.drawn = placed.0.len() as i64;
        match gone[..] {
            [] => {}
            [n] => self.count.short = Some(format!("Target {n} doesn't fit there")),
            _ => {
                let (fit, all) = (placed.0.len(), some(all.len() as i64, "target"));
                self.count.short = Some(format!("{fit} of {all} fit"));
            }
        }
        placed
    }

    fn spots(&mut self, page: i64, low: Option<Nm>) -> Placed {
        let cfg = self.cfg;
        let n = cfg.layout.spots.len() as i64;
        let load = cfg.style == Style::LoadDev;
        let fields = if load {
            card::per_load(cfg)
        } else {
            Vec::new()
        };
        let share = match load {
            true => self.load_share(self.radius(self.one()), fields.len()),
            false => 0,
        };
        let labels = match load {
            true => self.load_labels(page, n, share),
            false => self.numbers(n),
        };
        let block = Self::block(fields.len(), share);
        let origin = self.place.origin();
        self.count.targets.clear();
        let (mut at, mut far) = (Vec::new(), Reach::default());
        // One target needs neither the places of the others nor other styles.
        let mut plain = cfg.clone();
        plain.layout.spots.clear();
        plain.stash.clear();
        plain.angle_was.clear();
        for (s, label) in cfg.layout.spots.iter().zip(&labels) {
            let own = plain.look(s);
            let mut one = self.like(&own);
            let c = p(origin.x + s.x, origin.y + s.y);
            let size = one.one();
            let r = one.radius(size);
            let side = self.label_side();
            let reach = one.under(r, low, one.labelled(r, std::slice::from_ref(label), side));
            let reach = self.with_fields(reach, block);
            self.note(c, size, r, reach);
            if !self.place.room.contains(&reach.around(c)) {
                continue;
            }
            at.push(c);
            far = far.max(reach);
            if self.counting() {
                continue;
            }
            match cfg.style {
                Style::DotDrill => one.dot(c, size.0, label),
                Style::LoadDev => one.load(c, r, label, reach.down, (block, &fields)),
                Style::MultiBull => one.bull(c, r, label),
                _ => one.aim_point(c, r, low, label),
            }
            self.cv.items.append(&mut one.cv.items);
        }
        (self.place.share(&at, far), far)
    }

    // ---- Styles ----

    /// Numbered targets of radius `r` in rows and columns, and the rows and
    /// columns that were asked for.
    /// `low` is how far under each target its zeroing dot is, if it has one.
    fn rows(&self, r: Nm, side: LabelSide, low: Option<Nm>) -> (Vec<Cell>, Reach, (i64, i64)) {
        let bare = self.with_zero(r, low);
        let numbered = self.under(r, low, self.numbered(r, side));
        let suits = match self.cfg.style {
            Style::SightIn if !self.cfg.options.sight.fill => (1, 1),
            // Odd, so that one is always on the centre cross.
            Style::SightIn => {
                let column = [(0, -2), (0, 0), (0, 2)];
                let (rows, cols) = self.place.suited_odd(numbered, &column);
                let odd = |n: i64| (n - 1) / 2 * 2 + 1;
                // Spacing that was typed may suit two better than one.
                let (any_rows, any_cols, _) = self.place.suited(numbered);
                let (across, down) = self.place.spacing;
                (
                    down.map_or(odd(rows), |_| any_rows),
                    across.map_or(odd(cols), |_| any_cols),
                )
            }
            _ => {
                let (rows, cols, _) = self.place.suited(numbered);
                (rows, cols)
            }
        };
        let asked = self.asked(suits);
        let (rows, cols) = self.place.most(asked.0, asked.1, bare);
        let need = |n: i64| self.under(r, low, self.labelled(r, &[self.longest(n)], side));
        let cells = self.place.grid(rows, cols, need(rows * cols));
        // Only as wide as the numbers that are there.
        let reach = need(cells.len() as i64);
        (cells, reach, asked)
    }

    fn aims(&mut self) -> Placed {
        let r = self.aim_reach();
        let mut low = self.zeroing();
        let mut placed = self.rows(r, LabelSide::Below, low);
        if low.is_some() && placed.0.is_empty() {
            // Better a sheet without the dot than an empty one.
            low = None;
            placed = self.rows(r, LabelSide::Below, low);
            self.count.short = Some("The zeroing dot doesn't fit".into());
        }
        let (cells, reach, asked) = placed;
        self.counted_grid(&cells, asked, "aim point");
        if self.want == Want::Number {
            return (cells, reach);
        }
        let one = self.one();
        let own = self.middle(&cells, reach, low);
        let number = [self.longest(cells.len() as i64)];
        for (i, c) in cells.iter().enumerate() {
            match &own {
                Some((at, look)) if *at == i => {
                    let d = self.like(look);
                    let (one, r) = (d.one(), d.aim_reach());
                    let reach = d.under(r, low, d.labelled(r, &number, LabelSide::Below));
                    self.note(c.c, one, r, reach);
                }
                _ => self.note(c.c, one, r, reach),
            }
        }
        if self.counting() {
            return (cells, reach);
        }
        // Grids around each target make room for the one in the middle too, just
        // as they do when all of them are placed by hand.
        let grids = own.as_ref().map(|(at, look)| {
            let d = self.like(look);
            let r = d.aim_reach();
            let its = d.under(r, low, d.labelled(r, &number, LabelSide::Below));
            let far = match cells.len() {
                1 => its,
                _ => reach.max(its),
            };
            let places: Vec<P> = cells.iter().map(|c| c.c).collect();
            let mut shared = self.place.share(&places, far);
            shared[*at].middle = true;
            (shared, far)
        });
        for (i, (c, n)) in cells
            .iter()
            .zip(&self.numbers(cells.len() as i64))
            .enumerate()
        {
            match &own {
                Some((at, look)) if *at == i => {
                    let mut d = self.like(look);
                    d.aim_point(c.c, d.aim_reach(), low, n);
                    self.cv.items.append(&mut d.cv.items);
                }
                _ => self.aim_point(c.c, r, low, n),
            }
        }
        grids.unwrap_or((cells, reach))
    }

    /// Find the aim point in the middle of the others, which reach `reach`. If
    /// it has settings of its own, says which one it is and how it looks. The
    /// others never move for it: one that would touch them is drawn like them.
    fn middle(&mut self, cells: &[Cell], reach: Reach, low: Option<Nm>) -> Option<(usize, Config)> {
        let set = &self.cfg.aim.centre;
        let own = *set != Spot::default();
        let Some(at) = cells.iter().position(|c| c.middle) else {
            if own && self.count.short.is_none() {
                self.count.short = Some("No aim point is in the center".into());
            }
            return None;
        };
        let look = self.cfg.look(set);
        let d = self.like(&look);
        let number = [self.longest(cells.len() as i64)];
        let (stroke, dot) = (d.aim_stroke(), self.at(look.aim.dot) / 2);
        let room = match self.cfg.grid.extent {
            GridExtent::Target => own_grid(self.cfg, &cells[at], reach),
            GridExtent::Sheet => self.place.room,
        };
        let others: Vec<Rect> = cells
            .iter()
            .filter(|c| !c.middle)
            .map(|c| reach.around(c.c))
            .collect();
        let fits = |size: Nm| {
            let r = match look.aim.shape {
                AimShape::None => dot,
                _ => (size / 2 + stroke).max(dot),
            };
            let all = d.under(r, low, d.labelled(r, &number, LabelSide::Below));
            is_clear(&[all.around(cells[at].c)], &room, &others)
        };
        let (mut most, mut over) = (0, room.w().min(room.h()).max(0) + 1);
        while over - most > 1 {
            let half = most + (over - most) / 2;
            match fits(half) {
                true => most = half,
                false => over = half,
            }
        }
        let own = own && {
            let fit = fits(self.at(look.aim.size));
            if !fit && self.count.short.is_none() {
                self.count.short = Some("The center aim point doesn't fit".into());
            }
            fit
        };
        self.count.middle = Some(Middle { at, most, own });
        own.then_some((at, look))
    }

    fn aim_point(&mut self, c: P, r: Nm, low: Option<Nm>, number: &Option<Label>) {
        self.aim(c);
        if let Some(low) = low {
            self.zero_dot(c, low);
        }
        self.label(number, c, self.with_zero(r, low).down, LabelSide::Below);
    }

    /// Room for a target of radius `r` that needs `l` with its label. A zeroing
    /// dot pushes the label under it farther down.
    fn under(&self, r: Nm, low: Option<Nm>, l: Reach) -> Reach {
        let bare = self.with_zero(r, low);
        Reach {
            side: l.side.max(bare.side),
            up: l.up.max(bare.up),
            down: l.down + bare.down - r,
        }
    }

    /// How far under the aim point to put the zeroing dot, if there is one.
    fn zeroing(&mut self) -> Option<Nm> {
        let (o, distance) = (&self.cfg.options.sight, self.cfg.distance);
        if self.cfg.style != Style::SightIn || !o.zero {
            return None;
        }
        let low = zero::low(o.scope_height, o.speed, o.zero_distance, distance);
        if low.abs() < IN / 20 {
            let at = fmt_distance(distance, self.cfg.units.distance);
            self.count.short = Some(format!("No zeroing dot needed at {at}"));
            return None;
        }
        Some(low)
    }

    /// Room for a target of radius `r` and its zeroing dot.
    fn with_zero(&self, r: Nm, low: Option<Nm>) -> Reach {
        let dot = self.at(self.cfg.options.sight.zero_dot) / 2 + CLEAR;
        low.map_or(Reach::all(r), |low| Reach {
            side: r.max(dot),
            up: r.max(dot - low),
            down: r.max(dot + low),
        })
    }

    /// How far straight up or down a solid aim point is black, if it is solid.
    fn solid_reach(&self) -> Option<Nm> {
        let a = &self.cfg.aim;
        let (half, line) = (self.at(a.size) / 2, self.aim_stroke());
        match a.shape {
            AimShape::Dot => Some(half.max(self.at(a.dot) / 2)),
            AimShape::None | AimShape::Cross => None,
            _ if !a.filled => None,
            // The outline comes to a point, root two times as far out.
            AimShape::Diamond => Some(half + scaled(line, 1_414_214, 1_000_000)),
            AimShape::Square | AimShape::Ring => Some(half + line),
        }
    }

    /// A solid dot that the grid lines run right up to. It has a white edge only
    /// where it overlaps a solid aim point, or the two would look like one shape.
    fn zero_dot(&mut self, aim: P, low: Nm) {
        let (c, r) = (
            p(aim.x, aim.y + low),
            self.at(self.cfg.options.sight.zero_dot) / 2,
        );
        if self.solid_reach().is_some_and(|s| low.abs() < s + r) {
            let ink = std::mem::replace(&mut self.cv.ink, WHITE.into());
            self.cv.disc(Role::Knockout, c, r + CLEAR);
            self.cv.ink = ink;
        }
        self.cv.disc(Role::ZeroDot, c, r);
    }

    fn dots(&mut self) -> Placed {
        let o = &self.cfg.options.dots;
        let (large, small) = (self.at(o.largest), self.at(o.smallest));
        let stroke = self.aim_stroke();
        let r = (large.max(small) / 2 + stroke).max(self.at(self.cfg.aim.dot) / 2);
        let (cells, _, asked) = self.rows(r, o.number_side, None);
        self.counted_grid(&cells, asked, "dot");
        if self.want == Want::Number {
            return (cells, Reach::all(r));
        }
        let mut ys: Vec<Nm> = cells.iter().map(|c| c.c.y).collect();
        ys.dedup();
        let per_row = (cells.len() / ys.len().max(1)).max(1) as i64;
        let by_row = matches!(o.order, DotOrder::EachRow | DotOrder::EachRowUp);
        let sizes = self.dot_sizes(cells.len() as i64, per_row, by_row);
        let sizes_of = |i: i64| {
            // With more sizes than a row holds, whole rows repeat; with fewer,
            // each row starts again.
            let k = match by_row {
                true => i / per_row,
                false if sizes < per_row => i % per_row,
                false => i,
            } % sizes;
            let k = match o.order {
                DotOrder::EachRow | DotOrder::EachDot => k,
                _ => sizes - 1 - k,
            };
            let size = match o.step {
                // From the largest toward the smallest, whichever is larger.
                Some(s) => {
                    let range = small - large;
                    large + (k * self.at(s)).min(range.abs()) * range.signum()
                }
                None => large - scaled(k, large - small, (sizes - 1).max(1)),
            };
            size / 2 * 2
        };
        let each: Vec<Nm> = (0..cells.len() as i64).map(sizes_of).collect();
        let mut far = Reach::default();
        let number = [self.longest(cells.len() as i64)];
        for (c, size) in cells.iter().zip(&each) {
            let one = (*size, stroke);
            let r = self.radius(one);
            let reach = self.labelled(r, &number, o.number_side);
            self.note(c.c, one, r, reach);
            far = far.max(reach);
        }
        if self.counting() {
            return (cells, far);
        }
        let numbers = self.numbers(cells.len() as i64);
        for ((c, n), size) in cells.iter().zip(&numbers).zip(&each) {
            self.dot(c.c, *size, n);
        }
        (cells, far)
    }

    fn dot(&mut self, c: P, size: Nm, number: &Option<Label>) {
        self.shape(Role::Dot, c, size);
        let edge = self.radius((size, self.aim_stroke()));
        self.label(number, c, edge, self.cfg.options.dots.number_side);
    }

    /// How many sizes run from the largest dot to the smallest before they
    /// start again. Steps too small to see are of no use.
    fn dot_sizes(&self, dots: i64, per_row: i64, by_row: bool) -> i64 {
        let o = &self.cfg.options.dots;
        let range = (self.at(o.largest) - self.at(o.smallest)).abs();
        let rows = (dots / per_row).max(1);
        let most = match o.step.map(|s| self.at(s)) {
            // A typed number of rows keeps to the smallest size once there.
            Some(_) if self.cfg.layout.rows > 0 => Nm::MAX,
            Some(step) if step > 0 => (range + step - 1) / step + 1,
            Some(_) => 1,
            // All the same size, so there is no run to repeat.
            None if range == 0 => Nm::MAX,
            None => range / LEAST_STEP + 1,
        }
        .max(2);
        // Runs as long as each other, but for the last.
        let up = |a: i64, b: i64| a / b + i64::from(a % b != 0);
        let run = |all: i64, most: i64| up(all, up(all, most));
        match by_row {
            true => run(rows, most),
            false if per_row > most => run(per_row, most),
            false => run(rows, most / per_row) * per_row,
        }
    }

    fn rings(&mut self, c: P, radii: impl Iterator<Item = Nm>) {
        for r in radii.filter(|r| *r > 0) {
            self.cv.circle(Role::Ring, c, r, self.line);
        }
    }

    fn loads(&mut self, page: i64) -> Placed {
        let (l, o) = (&self.cfg.layout, &self.cfg.options.load);
        let r = self.radius(self.one());
        let fields = card::per_load(self.cfg);
        let share = self.load_share(r, fields.len());
        let block = Self::block(fields.len(), share);
        let beside = self.with_fields(Reach::all(r), Self::block(fields.len(), 0));
        let cols = self.place.suited(beside).1;
        let lines = vec!["8".into(); 1 + usize::from(o.shots > 0)];
        let tallest = [Label::new(lines, self.text, share)];
        let nominal = self.with_fields(self.labelled(r, &tallest, o.label_side), block);
        let rows = self.place.suited(nominal).0;
        let asked = self.asked(few_loads((l.rows, l.cols), (rows, cols)));
        // How many loads fit depends on the labels, and what the labels say on
        // how many loads there are: go again with fewer until they agree.
        let (rows, cols) = self.place.most(asked.0, asked.1, Reach::all(r));
        let mut n = rows * cols;
        let mut need = Reach::default();
        let (labels, reach, cells) = loop {
            let labels = self.load_labels(page, n, share);
            let reach = self.labelled(r, &labels, o.label_side);
            let reach = self.with_fields(reach, block);
            need = need.max(reach);
            let cells = self.place.grid(rows, cols, need);
            if cells.len() as i64 == n || cells.is_empty() {
                break (labels, reach, cells);
            }
            n = cells.len() as i64;
        };
        self.counted_grid(&cells, asked, "bull");
        if self.want == Want::Number {
            return (cells, reach);
        }
        let one = self.one();
        cells.iter().for_each(|c| self.note(c.c, one, r, reach));
        if self.counting() {
            return (cells, reach);
        }
        for (c, label) in cells.iter().zip(&labels) {
            self.load(c.c, r, label, reach.down, (block, &fields));
        }
        (cells, reach)
    }

    /// The width each load has for its label and boxes. It doesn't depend on
    /// what is under the load, and decides how wide that can be.
    fn load_share(&self, r: Nm, fields: usize) -> Nm {
        let beside = self.with_fields(Reach::all(r), Self::block(fields, 0));
        let (_, cols, pitch) = self.place.suited(beside);
        let room = self.place.room.w();
        match self.cfg.layout.cols {
            0 if cols == 1 => pitch.max(room) - GAP,
            0 => pitch - GAP,
            n => room / n - GAP,
        }
    }

    /// Size of the boxes under a load, if it has any.
    fn block(fields: usize, share: Nm) -> (Nm, Nm) {
        match fields {
            0 => (0, 0),
            n => Self::field_block(n, share),
        }
    }

    fn with_fields(&self, mut reach: Reach, (w, h): (Nm, Nm)) -> Reach {
        if h > 0 {
            reach.side = reach.side.max(w / 2);
            reach.down += self.near() + h;
        }
        reach
    }

    /// One load, with its boxes ending `down` from its centre.
    fn load(
        &mut self,
        c: P,
        r: Nm,
        label: &Option<Label>,
        down: Nm,
        ((w, h), fields): ((Nm, Nm), &[FieldId]),
    ) {
        let o = &self.cfg.options.load;
        let bull = self.at(o.bull) / 2;
        self.rings(c, (1..=o.rings).map(|k| scaled(k, bull, o.rings)));
        self.aim(c);
        self.label(label, c, r, o.label_side);
        if !fields.is_empty() {
            self.fields(p(c.x, c.y + down - h), w, fields);
        }
    }

    /// Labels for one sheet of `n` loads. What doesn't fit under every load is
    /// left off all of them.
    fn load_labels(&self, page: i64, n: i64, share: Nm) -> Vec<Option<Label>> {
        let make = |lines: usize| -> Vec<Option<Label>> {
            (0..n)
                .map(|i| {
                    let mut text = self.load_text(page * n + i, i, n);
                    text.truncate(lines);
                    Label::new(text, self.text, share)
                })
                .collect()
        };
        let mut labels = make(2);
        if labels.iter().any(Option::is_none) {
            labels = make(1);
        }
        if labels.iter().any(Option::is_none) {
            labels.fill(None);
        }
        Label::even_out(&mut labels);
        labels
    }

    fn load_text(&self, load: i64, i: i64, n: i64) -> Vec<String> {
        let o = &self.cfg.options.load;
        let u = self.cfg.units.length;
        let value = match o.kind {
            LadderKind::Charge => {
                let v = o.charge_start + load * o.charge_step;
                let t = even_places(v, o.charge_start, o.charge_step, 1000, 3);
                // A ladder can't go below nothing.
                Some(if v < 0 {
                    "--".into()
                } else {
                    format!("{t} {}", o.unit.label())
                })
            }
            LadderKind::Seating => {
                let v = o.seat_start + load * o.seat_step;
                let most = match u.label() {
                    "in" => 4,
                    "cm" => 3,
                    _ => 2,
                };
                let t = even_places(v, o.seat_start, o.seat_step, u.nm(), most);
                Some(format!("{t} {}", u.label()))
            }
        };
        let number = self.cfg.layout.numbering.then(|| (load + 1).to_string());
        let name: Vec<String> = number.into_iter().chain(value).collect();
        let shots: Vec<String> = (0..o.shots)
            .map(|s| {
                if o.round_robin {
                    s * n + i
                } else {
                    i * o.shots + s
                }
            })
            .map(|s| (s + 1).to_string())
            .collect();
        let mut lines = vec![name.join(": ").to_uppercase()];
        if !shots.is_empty() {
            lines.push(format!("SHOT {}", shots.join(", ")));
        }
        lines
    }

    /// Size of the boxes to fill in under a load with `share` across.
    fn field_block(n: usize, share: Nm) -> (Nm, Nm) {
        let w = share.clamp(FIELD_W, IN * 9 / 5) / 2 * 2;
        (w, n.div_ceil(Self::per_row(n, w)) as Nm * FIELD_H)
    }

    /// How many of `n` boxes go side by side in `w`.
    fn per_row(n: usize, w: Nm) -> usize {
        ((w / FIELD_W) as usize).clamp(1, n.clamp(1, 3))
    }

    fn fields(&mut self, top: P, w: Nm, fields: &[FieldId]) {
        let per_row = Self::per_row(fields.len(), w);
        let weight = self.cfg.card.weight;
        for (j, row) in fields.chunks(per_row).enumerate() {
            let y = top.y + j as Nm * FIELD_H;
            for (i, id) in row.iter().enumerate() {
                let x = |i: usize| top.x - w / 2 + scaled(i as i64, w, row.len() as i64);
                let r = Rect {
                    x0: x(i),
                    y0: y,
                    x1: x(i + 1),
                    y1: y + FIELD_H,
                };
                self.cv.fill_rect(Role::Knockout, r, WHITE);
                self.cv.rect(Role::Card, r, weight);
                let size = 5 * PT;
                let name = id.label().to_uppercase();
                let name = card::fit(Font::Label, size, &name, r.w() - 6 * PT);
                let at = p(r.x0 + 3 * PT, r.y0 + 3 * PT + Font::Label.cap(size));
                self.cv
                    .text(Role::Card, at, Anchor::Start, Font::Label, size, 0, &name);
                let value = card::prefill(self.cfg, *id, "");
                let size = 7 * PT;
                let value = card::fit(Font::Label, size, &value, r.w() - 6 * PT);
                if !value.is_empty() {
                    let at = p(r.x0 + 3 * PT, r.y1 - 3 * PT);
                    self.cv
                        .text(Role::Card, at, Anchor::Start, Font::Label, size, 0, &value);
                }
            }
        }
    }

    fn bulls(&mut self) -> Placed {
        let (l, o) = (&self.cfg.layout, &self.cfg.options.bull);
        let r = self.radius(self.one());
        if let Some(s) = o.spacing {
            let s = Some(self.at(s));
            self.place.spacing.0 = self.place.spacing.0.or(s);
            self.place.spacing.1 = self.place.spacing.1.or(s);
        }
        let below = LabelSide::Below;
        let cells = if o.count > 0 {
            let reach = self.labelled(r, &[self.longest(o.count)], below);
            let room = self.place.room;
            let one = |n: i64| {
                let at = match o.pattern {
                    Pattern::Row => rows_of(n, n),
                    Pattern::X => cross_pattern(n),
                    Pattern::Diamond => diamond_pattern(n),
                    Pattern::Grid => rows_of(n, columns(n, l.rows, l.cols, room)),
                };
                self.place.pattern(&at, reach, false)
            };
            let cells = one(o.count).or_else(|| {
                // Too many for one pattern: repeat it, unless one holds more.
                let again = self.repeated_up_to(o.count, reach).unwrap_or_default();
                let most = self.place.holds_at_most(reach).min(o.count - 1);
                let fewer = again.len() as i64 + 1..=most;
                Some(fewer.rev().find_map(one).unwrap_or(again))
            });
            cells.unwrap_or_default()
        } else {
            let any = self.numbered(r, below);
            let (mut rows, cols) = match o.pattern {
                Pattern::X => self.place.suited_odd(any, &cross_pattern(5)),
                Pattern::Diamond => self.place.suited_odd(any, &diamond_pattern(5)),
                Pattern::Row | Pattern::Grid => {
                    let (rows, cols, _) = self.place.suited(any);
                    let asked = match o.pattern {
                        Pattern::Grid => self.asked((rows, cols)),
                        _ => (rows, cols),
                    };
                    self.place.most(asked.0, asked.1, any)
                }
            };
            loop {
                let at = repeated(o.pattern, rows, cols);
                let reach = self.labelled(r, &[self.longest(at.len() as i64)], below);
                let cells = self.place.pattern(&at, reach, true);
                if cells.is_some() || rows <= 1 {
                    break cells.unwrap_or_default();
                }
                rows -= 1;
            }
        };
        let reach = self.labelled(r, &[self.longest(cells.len() as i64)], below);
        let at: Vec<P> = cells.iter().map(|c| c.c).collect();
        let cells = self.place.share(&at, reach);
        let typed = o.pattern == Pattern::Grid && l.rows > 0 && l.cols > 0;
        let asked = match o.count {
            0 => typed.then_some(l.rows * l.cols),
            n => Some(n),
        };
        self.counted(cells.len() as i64, asked, "bull");
        if self.want == Want::Number {
            return (cells, reach);
        }
        let one = self.one();
        cells.iter().for_each(|c| self.note(c.c, one, r, reach));
        if self.counting() {
            return (cells, reach);
        }
        for (c, label) in cells.iter().zip(&self.numbers(cells.len() as i64)) {
            self.bull(c.c, r, label);
        }
        (cells, reach)
    }

    fn bull(&mut self, c: P, r: Nm, label: &Option<Label>) {
        let o = &self.cfg.options.bull;
        let (outer, inner) = (self.at(o.outer) / 2, self.at(o.inner) / 2);
        let gaps = (o.rings - 1).max(1);
        self.rings(
            c,
            (0..o.rings).map(|k| outer - scaled(k, outer - inner, gaps)),
        );
        self.aim(c);
        self.label(label, c, r, LabelSide::Below);
    }

    /// At most `n` bulls with the pattern repeated over the sheet.
    fn repeated_up_to(&self, n: i64, r: Reach) -> Option<Vec<Cell>> {
        let pattern = self.cfg.options.bull.pattern;
        let at = match pattern {
            Pattern::Grid => return None,
            Pattern::Row => {
                let (rows, cols, _) = self.place.suited(r);
                rows_of(n.min(rows * cols), cols)
            }
            Pattern::X | Pattern::Diamond => {
                let motif = match pattern {
                    Pattern::X => cross_pattern(5),
                    _ => diamond_pattern(5),
                };
                let (rows, cols) = self.place.suited_odd(r, &motif);
                let odd = |most: i64| (3..=most).step_by(2);
                let (rows, cols) = odd(rows)
                    .flat_map(|j| odd(cols).map(move |i| (j, i)))
                    .filter(|&(j, i)| repeated_count(pattern, j, i) <= n)
                    .max_by_key(|&(j, i)| repeated_count(pattern, j, i))?;
                repeated(pattern, rows, cols)
            }
        };
        self.place.pattern(&at, r, false)
    }

    /// Ticks `n` from the aim point outwards, as far as `reach`. An angle past
    /// 90 degrees has no place on the sheet, so the ticks stop there.
    fn ticks(&self, tick: Size, most: i64, reach: Nm) -> Vec<(i64, Nm)> {
        let mut last = 0;
        (1..=if most > 0 { most } else { i64::MAX })
            .map(|n| (n, tick.offset(n, self.cfg.distance)))
            .take_while(|&(_, at)| {
                let on = at > last && at <= reach;
                last = at;
                on
            })
            .collect()
    }

    fn step_text(&self, tick: Size, n: i64) -> String {
        let u = self.cfg.units.length;
        format!("{} {}", tick.step_label(n, u), tick.unit_label(u)).to_uppercase()
    }

    fn step_labels(&self, tick: Size, ticks: &[(i64, Nm)], every: i64) -> Vec<Option<Label>> {
        let mut all: Vec<_> = ticks
            .iter()
            .map(|(n, _)| {
                (n % every == 0).then(|| {
                    let text = self.step_text(tick, *n);
                    Label::new(vec![text], self.text, self.place.room.w() / 4)
                })?
            })
            .collect();
        Label::even_out(&mut all);
        all
    }

    fn tall(&mut self) -> Placed {
        let o = &self.cfg.options.tall;
        let half = self.at(o.tick_width).max(self.at(o.major_width)) / 2;
        let aim = self.aim_reach();
        // Enough width for the labels if there is any, or else just the aim.
        let all = self.ticks(o.tick, o.range, self.place.room.h());
        let labelled = all.iter().filter(|(n, _)| n % o.label_every == 0);
        let texts = labelled.map(|(n, _)| self.step_text(o.tick, *n));
        let label = Label::longest(texts, self.text, self.place.room.w() / 4);
        let label = label.map_or(0, |l| 2 * l.half_w);
        let want = |side: Nm| Reach {
            side: side.max(aim),
            up: aim,
            down: aim,
        };
        let full = want(half + self.near() + label);
        if 2 * full.side <= self.place.room.w() {
            self.figures(full, "target", Self::tall_one)
        } else {
            self.figures(want(half), "target", Self::tall_one)
        }
    }

    /// The aim point sits low, on a grid line; tick `n` is exactly where `n`
    /// steps dialled up should land.
    fn tall_one(&mut self, cell: &Cell) {
        let o = &self.cfg.options.tall;
        let (room, c) = (cell.room, cell.c);
        let aim = self.aim_reach();
        let text = Label::new(vec!["0".into()], self.text, room.w()).map_or(0, |l| l.half_h());
        let end = text.max(wt(self.line) / 2);
        // The highest tick, and the highest and lowest place for the aim point.
        let high = room.y0 + end;
        let (top_aim, low) = (high.max(room.y0 + aim), room.y1 - aim);
        if low < top_aim {
            return;
        }
        let snap = |y: Nm, down: bool| {
            let s = self.cfg.grid.square.at(self.cfg.distance).max(1);
            let k = match down {
                true => (y - c.y).div_euclid(s),
                false => scaled(1, y - c.y, s),
            };
            Some(c.y + k * s).filter(|y| self.cfg.layout.snap && (top_aim..=low).contains(y))
        };
        let lowest = snap(low, true).unwrap_or(low);
        let set = o.line_height.map(|h| self.at(h)).filter(|h| *h > 0);
        let wanted = match (set, o.range) {
            (Some(h), _) => h,
            (None, 0) => Nm::MAX,
            (None, _) => self
                .ticks(o.tick, o.range, low - high)
                .last()
                .map_or(0, |t| t.1),
        };
        let y0 = if wanted > lowest - high {
            // Everything the sheet holds. The very bottom may gain a tick
            // that the lowest grid line would lose.
            let more = |y: Nm| self.ticks(o.tick, o.range, wanted.min(y - high)).len();
            if o.range > 0 && more(low) > more(lowest) {
                low
            } else {
                lowest
            }
        } else {
            // Shorter than the sheet: centred, on the nearest grid line.
            let y = (c.y + (wanted + end - aim) / 2).clamp((high + wanted).max(top_aim), low);
            snap(y, false).filter(|y| *y >= high + wanted).unwrap_or(y)
        };
        let ticks = self.ticks(o.tick, o.range, wanted.min(y0 - high));
        self.fits(ticks.len() as i64, o.range, "tick");
        if self.counting() {
            return;
        }
        let top = match set {
            Some(h) if h <= y0 - high => h,
            _ => ticks.last().map_or(0, |t| t.1),
        };
        let edge = match self.cfg.aim.shape {
            AimShape::None => 0,
            _ => self.at(self.cfg.aim.size) / 2,
        };
        if top > edge {
            let (a, b) = (p(c.x, y0 - edge), p(c.x, y0 - top));
            self.cv.line(Role::TrackLine, a, b, o.line_weight);
        }
        let labels = self.step_labels(o.tick, &ticks, o.label_every);
        let (minor, major) = (self.at(o.tick_width) / 2, self.at(o.major_width) / 2);
        let side = room.w() / 2;
        let mut last = Nm::MAX;
        for ((n, at), label) in ticks.iter().zip(&labels) {
            // A tick inside the aim point couldn't be read.
            if *at <= aim + wt(self.line) {
                continue;
            }
            let y = y0 - at;
            let half = if n % o.label_every == 0 { major } else { minor };
            if half > 0 && half <= side {
                self.cv
                    .line(Role::Tick, p(c.x - half, y), p(c.x + half, y), self.line);
            }
            if let Some(l) = label {
                let x = minor.max(major) + self.near() + l.half_w;
                let clear = y + l.half_h() < last.min(y0 - aim);
                if clear && x + l.half_w <= side {
                    l.draw(&mut self.cv, p(c.x - x, y));
                    l.draw(&mut self.cv, p(c.x + x, y));
                    last = y - l.half_h();
                }
            }
        }
        self.aim(p(c.x, y0));
    }

    fn ladder(&mut self, cell: &Cell) {
        let o = &self.cfg.options.ladder;
        let (c, room) = (cell.c, cell.room);
        let half = self.at(o.tick_width) / 2;
        let aim = self.aim_reach();
        let end = wt(self.line) / 2;
        let axes = [
            (o.horizontal, room.w() / 2 - end, room.h() / 2),
            (o.vertical, room.h() / 2 - end, room.w() / 2),
        ];
        // Each axis as it is drawn, kept clear of labels.
        let mut taken = vec![Rect::around(c, aim, aim)];
        let mut drawn = Vec::new();
        let mut fewest = o.range;
        for (across, &(on, reach, side)) in [true, false].into_iter().zip(&axes) {
            let ticks = self.ticks(o.tick, o.range, reach);
            let Some(&(count, far)) = ticks.last().filter(|_| on && half <= side) else {
                continue;
            };
            fewest = fewest.min(count);
            let at = |along: Nm, out: Nm| match across {
                true => p(c.x + along, c.y + out),
                false => p(c.x + out, c.y + along),
            };
            self.cv
                .line(Role::TrackLine, at(-far, 0), at(far, 0), self.line);
            let mut mark = |d: Nm, half: Nm| {
                if d > aim && half > 0 {
                    for d in [-d, d] {
                        self.cv
                            .line(Role::Tick, at(d, -half), at(d, half), self.line);
                    }
                }
            };
            ticks.iter().for_each(|t| mark(t.1, half));
            if o.halves {
                let raw = o.tick.raw();
                for n in 1..=count {
                    let d = o.tick.with_raw(raw * (2 * n - 1) / 2);
                    mark(d.at(self.cfg.distance), half / 2);
                }
            }
            taken.push(match across {
                true => Rect::around(c, far, half.max(end)),
                false => Rect::around(c, half.max(end), far),
            });
            drawn.push((across, ticks));
        }
        self.fits(fewest, o.range, "tick");
        if self.counting() {
            return;
        }
        for (across, ticks) in drawn {
            let labels = self.step_labels(o.tick, &ticks, o.label_every);
            for ((_, d), l) in ticks.iter().zip(&labels) {
                let Some(l) = l else { continue };
                let near = half + self.near();
                let at = if across {
                    (*d, near + l.half_h())
                } else {
                    (near + l.half_w, *d)
                };
                // On both sides of each axis, so the sheet is even.
                let at = [(-1, -1), (1, -1), (-1, 1), (1, 1)]
                    .map(|(i, j)| p(c.x + i * at.0, c.y + j * at.1));
                self.draw_clear(l, &at, &room, &mut taken);
            }
        }
        self.aim(c);
    }

    /// Draw a label at all of `at`, or at none if any would be in the way.
    fn draw_clear(&mut self, l: &Label, at: &[P], room: &Rect, taken: &mut Vec<Rect>) -> bool {
        let boxes: Vec<Rect> = at.iter().map(|q| l.at(*q)).collect();
        let clear = is_clear(&boxes, room, taken);
        if clear {
            at.iter().for_each(|q| l.draw(&mut self.cv, *q));
            taken.extend(boxes);
        }
        clear
    }

    /// The radius of the ring at each corner of a box. It goes if it would meet
    /// the next one.
    fn corner_ring(&self) -> Nm {
        let o = &self.cfg.options.box_test;
        let (ring, half) = (self.at(o.ring) / 2, self.at(o.size) / 2);
        match ring + wt(self.line) / 2 < half {
            true => ring,
            false => 0,
        }
    }

    fn box_test(&mut self) -> Placed {
        let half = self.at(self.cfg.options.box_test.size) / 2;
        let edge = self.corner_ring() + wt(self.line) / 2;
        self.figures(
            Reach::all((half + edge).max(self.aim_reach())),
            "box",
            Self::box_one,
        )
    }

    /// Aim at the middle for every shot. Dialling moves the impact from corner
    /// to corner, then back to zero.
    fn box_one(&mut self, cell: &Cell) {
        if self.counting() {
            return;
        }
        let o = &self.cfg.options.box_test;
        let (c, room) = (cell.c, cell.room);
        let half = self.at(o.size) / 2;
        let ring = self.corner_ring();
        let edge = ring + wt(self.line) / 2;
        self.cv
            .rect(Role::BoxSide, Rect::around(c, half, half), self.line);

        // Corners in firing order as (right, down).
        let round = [(-1, 1), (-1, -1), (1, -1), (1, 1)];
        let start = match o.start {
            Corner::BottomLeft => 0,
            Corner::TopLeft => 1,
            Corner::TopRight => 2,
            Corner::BottomRight => 3,
        };
        let order = [0, 1, 2, 3].map(|i| match o.turn {
            Turn::Clockwise => round[(start + i) % 4],
            Turn::Counter => round[(start + 4 - i) % 4],
        });
        let mut taken = vec![];
        for (i, j) in order {
            let q = p(c.x + i * half, c.y + j * half);
            self.rings(q, [ring].into_iter());
            taken.push(Rect::around(q, edge, edge));
        }
        // The middle ring only if it clears the ones at the corners.
        let middle = o.zero_mark && 2 * (edge as i128).pow(2) < (half as i128).pow(2);
        let zero = self.aim_reach().max(if middle { edge } else { 0 });
        if middle {
            self.rings(c, [ring].into_iter());
        }
        self.aim(c);
        taken.push(Rect::around(c, zero, zero));
        // Labels may not cross the sides either.
        for d in [-half, half] {
            let w = wt(self.line) / 2;
            taken.push(Rect::around(p(c.x, c.y + d), half, w));
            taken.push(Rect::around(p(c.x + d, c.y), w, half));
        }
        if !o.labels {
            return;
        }

        let typed = [&o.text_1, &o.text_2, &o.text_3, &o.text_4];
        let mut from = (0, 0);
        let mut steps: Vec<Vec<String>> = Vec::new();
        for (n, to) in order.into_iter().enumerate() {
            let mut lines = vec![(n + 1).to_string()];
            match typed[n].trim() {
                "" => lines.extend(self.dial(from, to)),
                t => lines.push(t.into()),
            }
            steps.push(lines);
            from = to;
        }
        // Above and below the box, or inside it if the sheet is too short.
        // The corners are all labelled the same way, so the sheet stays even.
        let outer = 2 * (room.w() / 2 - half).min(half - GAP / 2);
        let inner = half - GAP;
        for (outside, wide) in [(true, outer), (false, inner)] {
            let mut labels: Vec<_> = steps
                .iter()
                .map(|s| Label::new(s.clone(), self.text, wide))
                .collect();
            Label::even_out(&mut labels);
            let mut labels: Vec<Label> = labels.into_iter().flatten().collect();
            if labels.len() < 4 {
                continue;
            }
            for side in [-1, 1] {
                let corners = labels.iter_mut().zip(&order);
                let mut row: Vec<&mut Label> = corners
                    .filter(|(_, corner)| corner.1 == side)
                    .map(|(l, _)| l)
                    .collect();
                Label::level(&mut row);
            }
            let at: Vec<P> = order
                .iter()
                .zip(&labels)
                .map(|(&(i, j), l)| {
                    let up = edge + self.near() + l.half_h();
                    match outside {
                        true => p(c.x + i * half, c.y + j * (half + up)),
                        false => {
                            let x = half - self.near() - l.half_w;
                            p(c.x + i * x, c.y + j * (half - up))
                        }
                    }
                })
                .collect();
            let boxes: Vec<Rect> = labels.iter().zip(&at).map(|(l, q)| l.at(*q)).collect();
            if is_clear(&boxes, &room, &taken) {
                for (l, q) in labels.iter().zip(&at) {
                    l.draw(&mut self.cv, *q);
                }
                taken.extend(boxes);
                break;
            }
        }
        if o.zero_mark {
            let mut lines = vec!["5: RETURN TO ZERO".into()];
            lines.extend(self.dial(from, (0, 0)));
            // Whatever part of it fits under the mark.
            while !lines.is_empty() {
                if let Some(l) = Label::new(lines.clone(), self.text, 2 * half - GAP) {
                    let q = p(c.x, c.y + zero + self.near() + l.half_h());
                    if self.draw_clear(&l, &[q], &room, &mut taken) {
                        break;
                    }
                }
                lines.pop();
            }
        }
    }

    /// Turret instructions between two points, in half box sizes.
    fn dial(&self, from: (i64, i64), to: (i64, i64)) -> Vec<String> {
        let o = &self.cfg.options.box_test;
        let (across, down) = (to.0 - from.0, to.1 - from.1);
        let line = |n: i64, names: [&str; 2]| {
            let size = o.size.with_raw(o.size.raw() * n.abs() / 2);
            let d = self.cfg.distance;
            let angle = match size {
                Size::Angle { .. } => size.format(self.cfg.units.length),
                Size::Length { nm } => fmt_measured(nm, d, self.cfg.units.angle),
            };
            let mut s = format!("{} {angle}", names[usize::from(n > 0)]);
            if o.clicks {
                let clicks = match (size, o.click) {
                    (Size::Angle { micro: a, unit: u }, Size::Angle { micro: b, unit: v })
                        if u == v =>
                    {
                        a as f64 / b.max(1) as f64
                    }
                    (Size::Length { .. }, Size::Angle { micro, unit }) => {
                        unit.measure(self.at(size), d) * 1e6 / micro.max(1) as f64
                    }
                    _ => self.at(size) as f64 / self.at(o.click).max(1) as f64,
                };
                let clicks = trim(clicks, 1);
                let s_or = if clicks == "1" { "" } else { "S" };
                s += &format!(", {clicks} CLICK{s_or}");
            }
            s
        };
        let up = (down != 0).then(|| line(down, ["UP", "DOWN"]));
        let side = (across != 0).then(|| line(across, ["LEFT", "RIGHT"]));
        up.into_iter().chain(side).collect()
    }

    /// Steel at several simulated distances, one row for each.
    fn plates(&mut self, cell: &Cell) {
        let rack = self.cfg.style == Style::PlateRack;
        let (s, r) = (&self.cfg.options.steel, &self.cfg.options.rack);
        // Steel is a rack without a beam.
        let RackOpts {
            shape,
            plate,
            sim_start: start,
            sim_step: step,
            sims,
            per_row,
            beam,
            filled,
            labels,
        } = match rack {
            true => r.clone(),
            false => RackOpts {
                shape: s.shape,
                plate: s.plate,
                sim_start: s.sim_start,
                sim_step: s.sim_step,
                sims: s.sims,
                per_row: s.per_row,
                beam: false,
                filled: s.filled,
                labels: s.labels,
            },
        };
        let room = cell.room;
        let stroke = wt(self.line) / 2;
        let width = |size: Nm| match shape {
            PlateShape::Torso => scaled(3, size, 5) / 2 * 2,
            _ => size,
        };
        // What the plate at `far` looks like from where the target hangs.
        let printed = |far: Nm| {
            let real = plate.at(far);
            scaled(self.cfg.distance, real, far) / 2 * 2
        };
        #[derive(Clone)]
        struct Row {
            size: Nm,
            label: Option<Label>,
            count: i64,
            above: Nm,
            below: Nm,
        }
        let wanted: Vec<Row> = (0..sims)
            .map(|i| {
                let far = start + i * step;
                let size = printed(far);
                let text = fmt_distance(far, self.cfg.units.distance).to_uppercase();
                let label = labels
                    .then(|| Label::new(vec![text], self.text, room.w()))
                    .flatten();
                let hang = if beam { size / 4 } else { 0 };
                Row {
                    size,
                    count: match per_row {
                        0 if rack => 1,
                        0 => i + 1,
                        n => n,
                    },
                    above: size / 2 + hang + stroke,
                    below: size / 2
                        + stroke
                        + label.as_ref().map_or(0, |l| self.near() + 2 * l.half_h()),
                    label,
                }
            })
            // Too small to print.
            .filter(|r| r.size >= MM / 4)
            .collect();
        let heights =
            |rows: &[Row]| -> Vec<(Nm, Nm)> { rows.iter().map(|r| (r.above, r.below)).collect() };
        // What doesn't fit goes, largest plates first, so that more room always
        // adds a row and never takes any away.
        let mut rows = wanted.clone();
        rows.retain(|r| width(r.size) + 2 * stroke <= room.w());
        while !rows.is_empty() && self.row_places(&room, &heights(&rows)).is_none() {
            rows.remove(0);
        }
        self.count.distances = rows.len() as i64;
        self.fits(rows.len() as i64, sims, "distance");
        if rows.is_empty() {
            return;
        }
        // The whole set again and again, as long as there is room.
        let set = rows.len() as i64;
        let used: Nm = rows.iter().map(|r| r.above + r.below + PLATE_GAP).sum();
        let roomy = |n: &i64| match self.place.spacing.1 {
            Some(_) => {
                let all = heights(&rows).repeat(*n as usize);
                self.row_places(&room, &all).is_some()
            }
            None => n * used - PLATE_GAP <= room.h(),
        };
        let whole = set == sims;
        let most = if whole { MOST_ROWS / set } else { 1 };
        let sets = (2..=most).take_while(roomy).last().unwrap_or(1);
        let mut rows = vec![rows; sets as usize].concat();
        let Some(ys) = self.row_places(&room, &heights(&rows)) else {
            return;
        };
        let widest = rows.iter().map(|r| width(r.size)).max().unwrap_or(0);
        let place = Placer {
            cfg: self.cfg,
            room,
            spacing: self.place.spacing,
        };
        if per_row == 0 {
            // A rack is full; steel has its rows of 1, 2, 3... side by side.
            // Plates that were left out count too, for the reason above.
            let largest = wanted.iter().map(|r| width(r.size)).max().unwrap_or(0);
            let times = |r: &Row, spare: Nm| {
                let side = if rack { largest } else { width(r.size) } / 2 + stroke;
                place.suited_row(side, spare) / r.count
            };
            let n = match (rack, place.spacing.0) {
                (true, _) => times(&rows[0], PLATE_GAP),
                (false, None) => place.suited_row(largest / 2 + stroke, 2 * SPARE),
                (false, Some(_)) => wanted.iter().map(|r| times(r, 0)).min().unwrap_or(1),
            };
            rows.iter_mut().for_each(|r| r.count *= n.max(1));
        }
        let (mut drawn, mut asked) = (0, 0);
        for (row, y) in rows.iter().zip(ys) {
            let own = width(row.size);
            // Equal rows line up in columns.
            let side = if per_row > 0 || rack { widest } else { own } / 2 + stroke;
            let xs = place.row(row.count, side, per_row == 0);
            (drawn, asked) = (drawn + xs.len() as i64, asked + row.count);
            if self.counting() {
                continue;
            }
            let h = row.size / 2;
            if let (true, Some(a), Some(b)) = (beam, xs.first(), xs.last()) {
                let top = y - h - row.size / 4;
                let (a, b) = (p(a - own / 2, top), p(b + own / 2, top));
                self.cv.line(Role::TrackLine, a, b, self.line);
                for x in &xs {
                    self.cv
                        .line(Role::TrackLine, p(*x, top), p(*x, y - h), self.line);
                }
            }
            for x in xs {
                self.plate(shape, p(x, y), row.size, filled);
                // An aim point only where it leaves plate around it.
                if 2 * self.aim_reach() < own / 2 {
                    let ink = self.cv.ink.clone();
                    if filled {
                        self.cv.ink = WHITE.into();
                    }
                    self.aim(p(x, y));
                    self.cv.ink = ink;
                }
            }
            if let Some(l) = &row.label {
                let y = y + h + stroke + self.near() + l.half_h();
                l.draw(&mut self.cv, p(cell.c.x, y));
            }
        }
        self.count.drawn += drawn;
        if rack {
            self.count.cols = rows[0].count;
        }
        if per_row > 0 {
            self.fits(drawn, asked, "plate");
        }
    }

    /// Centre heights for rows of different sizes, or None if they don't fit.
    fn row_places(&self, room: &Rect, rows: &[(Nm, Nm)]) -> Option<Vec<Nm>> {
        let n = rows.len() as Nm;
        if let Some(pitch) = self.place.spacing.1.filter(|_| n > 1) {
            let mid = room.centre().y;
            let ys: Vec<Nm> = (0..n)
                .map(|i| mid + (2 * i - (n - 1)) * (pitch / 2))
                .collect();
            let apart = rows.windows(2).all(|r| r[0].1 + r[1].0 + GAP <= pitch);
            let inside = ys[0] - rows[0].0 >= room.y0
                && ys[ys.len() - 1] + rows[rows.len() - 1].1 <= room.y1;
            return (apart && inside).then_some(ys);
        }
        let used: Nm = rows.iter().map(|r| r.0 + r.1).sum();
        let free = room.h() - used;
        if free < (n - 1) * GAP {
            return None;
        }
        // Equal space between rows and, where there is room, at both ends.
        let gap = (free / (n + 1)).max(if n > 1 { GAP } else { 0 });
        let mut y = room.y0 + (free - (n - 1) * gap) / 2;
        let place = |r: &(Nm, Nm)| {
            let at = y + r.0;
            y = at + r.1 + gap;
            at
        };
        Some(rows.iter().map(place).collect())
    }

    fn plate(&mut self, shape: PlateShape, c: P, size: Nm, filled: bool) {
        let h = size / 2;
        let shape = match shape {
            PlateShape::Gong => Shape::Circle(c, h),
            PlateShape::Square => Shape::Rect(Rect::around(c, h, h)),
            PlateShape::Diamond => Shape::Poly(diamond(c, h)),
            PlateShape::Torso => Shape::Poly(torso(c, size)),
        };
        self.cv.items.push(Item {
            role: Role::Plate,
            shape,
            weight: self.line,
            stroke: self.cv.ink.clone(),
            fill: filled.then(|| Arc::clone(&self.cv.ink)),
            dotted: false,
            dash: None,
        });
    }
}

/// Loads on a load development sheet unless more are typed.
const LOADS: i64 = 9;
/// White around a zeroing dot.
const CLEAR: Nm = IN / 32;

/// Rows and columns of loads, of the most that suit the sheet. Each load is a
/// step up in powder, so more paper never means more than LOADS of them: past
/// that, someone has to type the number.
fn few_loads(typed: (i64, i64), (rows, cols): (i64, i64)) -> (i64, i64) {
    let beside = |n: i64| (LOADS / n).max(3);
    match typed {
        // As many as there can be, in the squarest shape.
        (0, 0) => (1..=rows.min(LOADS))
            .map(|r| (r, cols.min(LOADS / r)))
            .max_by_key(|(r, c)| (r * c, -(r - c).abs()))
            .unwrap_or((1, 1)),
        (0, c) => (rows.min(beside(c)), c),
        (r, _) => (r, cols.min(beside(r))),
    }
}
/// The least clear space between automatic plates on a rack, and between rows.
const PLATE_GAP: Nm = IN * 2 / 5;
/// Dots that differ by less than this look the same size.
const LEAST_STEP: Nm = IN / 16;
const FIELD_W: Nm = IN * 3 / 5;
const FIELD_H: Nm = IN * 3 / 10;

fn diamond(c: P, h: Nm) -> Vec<P> {
    vec![
        p(c.x, c.y - h),
        p(c.x + h, c.y),
        p(c.x, c.y + h),
        p(c.x - h, c.y),
    ]
}

/// A plain head-and-shoulders plate: `size` tall and three fifths as wide.
fn torso(c: P, size: Nm) -> Vec<P> {
    // Right half from the top down, in twentieths of the height.
    const RIGHT: [(i64, i64); 7] = [
        (2, -10),
        (3, -9),
        (3, -6),
        (5, -5),
        (6, -3),
        (6, 5),
        (4, 10),
    ];
    let at = |side: i64| {
        move |&(x, y): &(i64, i64)| p(c.x + scaled(side * x, size, 20), c.y + scaled(y, size, 20))
    };
    RIGHT
        .iter()
        .map(at(1))
        .chain(RIGHT.iter().rev().map(at(-1)))
        .collect()
}

/// `n` targets in rows of `cols`, with a short last row centred.
fn rows_of(n: i64, cols: i64) -> Vec<(i64, i64)> {
    let rows = (n + cols - 1) / cols;
    (0..n)
        .map(|k| {
            let (i, j) = (k % cols, k / cols);
            let here = cols.min(n - j * cols);
            (2 * i - (here - 1), 2 * j - (rows - 1))
        })
        .collect()
}

/// `rows` and `cols` of bulls with the pattern repeated over them. Copies share
/// the bulls where they meet, so the spacing is the same everywhere.
fn repeated(pattern: Pattern, rows: i64, cols: i64) -> Vec<(i64, i64)> {
    let whole = rows < 3 || cols < 3;
    (0..rows)
        .flat_map(|j| (0..cols).map(move |i| (i, j)))
        .filter(|(i, j)| match pattern {
            _ if whole => true,
            Pattern::X => i % 2 == j % 2,
            Pattern::Diamond => i % 2 == 1 || j % 2 == 1,
            Pattern::Row | Pattern::Grid => true,
        })
        .map(|(i, j)| (2 * i - (cols - 1), 2 * j - (rows - 1)))
        .collect()
}

/// How many bulls [`repeated`] gives for odd `rows` and `cols` from 3 up.
fn repeated_count(pattern: Pattern, rows: i64, cols: i64) -> i64 {
    match pattern {
        Pattern::X => (rows * cols + 1) / 2,
        Pattern::Diamond => rows * cols - (rows + 1) / 2 * ((cols + 1) / 2),
        Pattern::Row | Pattern::Grid => rows * cols,
    }
}

/// The set columns or rows, or else whatever suits the shape of the sheet.
fn columns(n: i64, rows: i64, cols: i64, room: Rect) -> i64 {
    if cols > 0 {
        cols.min(n)
    } else if rows > 0 {
        (n + rows - 1) / rows
    } else {
        let ideal = (n as f64 * room.w() as f64 / room.h().max(1) as f64).sqrt();
        (ideal.round() as i64).clamp(1, n)
    }
}

/// Two left over go level with the centre, so both sides stay the same.
fn with_spare(mut at: Vec<(i64, i64)>, n: i64, ring: i64) -> Vec<(i64, i64)> {
    if n % 2 == 1 {
        at.push((0, 0));
    }
    if n % 4 >= 2 {
        at.extend([(-2 * (ring + 1), 0), (2 * (ring + 1), 0)]);
    }
    // Numbered like reading: from the top, left to right.
    at.sort_by_key(|&(x, y)| (y, x));
    at
}

fn cross_pattern(n: i64) -> Vec<(i64, i64)> {
    let ring = n / 4;
    let at = (1..=ring).flat_map(|k| {
        [
            (-2 * k, -2 * k),
            (2 * k, -2 * k),
            (-2 * k, 2 * k),
            (2 * k, 2 * k),
        ]
    });
    with_spare(at.collect(), n, ring)
}

/// The outline of a diamond, which has `4 * ring` places.
fn diamond_pattern(n: i64) -> Vec<(i64, i64)> {
    let ring = n / 4;
    let at = (0..ring).flat_map(|k| {
        let (a, b) = (2 * k, 2 * (ring - k));
        [(a, -b), (b, a), (-a, b), (-b, -a)]
    });
    with_spare(at.collect(), n, ring)
}

/// `v` in units of `one`, with as many decimals as the whole ladder needs.
fn even_places(v: i64, start: i64, step: i64, one: i64, most: usize) -> String {
    let exact = |places: &usize| {
        let tenths = 10i128.pow(*places as u32);
        [start, step]
            .iter()
            .all(|v| *v as i128 * tenths % one as i128 == 0)
    };
    let places = (0..most).find(exact).unwrap_or(most);
    format!("{:.places$}", v as f64 / one as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_have_every_place_once_and_a_mirror_twin() {
        for n in 1..=60 {
            for at in [cross_pattern(n), diamond_pattern(n), rows_of(n, 7)] {
                assert_eq!(at.len() as i64, n);
                for (i, q) in at.iter().enumerate() {
                    assert!(!at[i + 1..].contains(q), "{n}: {q:?} twice");
                    assert!(at.contains(&(-q.0, q.1)), "{n}: {q:?} has no twin");
                }
            }
        }
    }

    #[test]
    fn a_ladder_keeps_its_decimals() {
        let at = |v| even_places(v, 41_000, 300, 1000, 3);
        assert_eq!([at(41_000), at(41_300)], ["41.0", "41.3"]);
        assert_eq!(even_places(50_000, 40_000, 5000, 1000, 3), "50");
        assert_eq!(even_places(71_196_200, 71_120_000, 76_200, IN, 4), "2.803");
    }
}
