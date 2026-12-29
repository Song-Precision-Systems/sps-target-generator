use crate::model::{ChargeUnit, Config, Style, LARGEST, MOST_ROWS};
use crate::page::{self, Fit};
use crate::place::wt;
use crate::targets::{Count, Target};
use crate::units::{scaled, AngleUnit, DistanceUnit, LengthUnit, Nm, Size, CM, IN, MM, YD};
use serde::Serialize;
use serde_json::Value;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Slide {
    pub min: i64,
    pub max: i64,
    pub at: f64,
    pub sheets: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slider {
    unit: i64,
    div: i64,
    min: i64,
    max: i64,
    from: i64,
    sheets: bool,
}

fn div_up(a: i128, b: i128) -> i64 {
    (a.div_euclid(b) + i128::from(a.rem_euclid(b) != 0)) as i64
}

pub fn length_step(nm: Nm, unit: LengthUnit) -> Nm {
    match unit {
        LengthUnit::In if nm.abs() < IN / 2 => IN / 100,
        LengthUnit::In => IN / 20,
        _ if nm.abs() < CM => MM / 2,
        _ => MM,
    }
}

pub fn angle_step(micro: i64, unit: AngleUnit) -> i64 {
    match unit {
        AngleUnit::Mil if micro < 1_000_000 => 10_000,
        AngleUnit::Mil => 100_000,
        _ if micro < 1_000_000 => 50_000,
        _ => 250_000,
    }
}

impl Slider {
    fn between(lo: i64, hi: i64, unit: i64, div: i64) -> Option<Self> {
        let wide = |v: i64| i128::from(v) * i128::from(div);
        let s = Self {
            unit,
            div,
            min: div_up(wide(lo), i128::from(unit)),
            max: -div_up(-wide(hi), i128::from(unit)),
            from: 0,
            sheets: false,
        };
        (s.min < s.max).then_some(s)
    }

    fn whole_sheets(fit: Fit) -> Option<Self> {
        let (min, max) = fit.range();
        let s = Self {
            unit: fit.step,
            div: 1,
            min,
            max,
            from: fit.over,
            sheets: true,
        };
        (min < max).then_some(s)
    }

    fn up_to(lo: i64, hi: i64, now: i64, step: i64) -> Option<Self> {
        Self::between(lo, hi.max(now), step, 1)
    }

    pub fn value(&self, k: i64) -> i64 {
        self.from + scaled(k.clamp(self.min, self.max), self.unit, self.div)
    }

    pub fn show(&self, raw: i64) -> Slide {
        let at = (raw - self.from) as f64 * self.div as f64 / self.unit as f64;
        Slide {
            min: self.min,
            max: self.max,
            at: at.clamp(self.min as f64, self.max as f64),
            sheets: self.sheets,
        }
    }
}

fn tried<'a>(cfg: &Config, with: impl Fn(&mut Config, i64) + 'a) -> impl FnMut(i64) -> Count + 'a {
    let mut c = cfg.clone();
    move |v| {
        with(&mut c, v);
        c.clean();
        page::number(&c)
    }
}

fn holds((lo, hi): (i64, i64), mut fits: impl FnMut(i64) -> bool) -> i64 {
    if lo >= hi || fits(hi) {
        return hi;
    }
    let some = std::iter::successors(Some(lo.max(1)), |v| Some(2 * v));
    match some.take_while(|v| *v < hi).find(|v| fits(*v)) {
        Some(v) => between(v, hi, fits),
        None => hi,
    }
}

fn between(mut yes: i64, mut no: i64, mut fits: impl FnMut(i64) -> bool) -> i64 {
    while no - yes > 1 {
        let mid = yes + (no - yes) / 2;
        match fits(mid) {
            true => yes = mid,
            false => no = mid,
        }
    }
    yes
}

fn size_of<'a>(cfg: &'a mut Config, id: &str) -> Option<&'a mut Size> {
    let o = &mut cfg.options;
    Some(match id {
        "/aim/size" => &mut cfg.aim.size,
        "/aim/dot" => &mut cfg.aim.dot,
        "/options/sight/zero_dot" => &mut o.sight.zero_dot,
        "/options/dots/largest" => &mut o.dots.largest,
        "/options/dots/smallest" => &mut o.dots.smallest,
        "/options/load/bull" => &mut o.load.bull,
        "/options/tall/tick_width" => &mut o.tall.tick_width,
        "/options/tall/major_width" => &mut o.tall.major_width,
        "/options/box/size" => &mut o.box_test.size,
        "/options/box/ring" => &mut o.box_test.ring,
        "/options/bull/outer" => &mut o.bull.outer,
        "/options/bull/inner" => &mut o.bull.inner,
        "/options/steel/plate" => &mut o.steel.plate,
        "/options/rack/plate" => &mut o.rack.plate,
        _ => return None,
    })
}

#[derive(Clone, Copy)]
pub enum Most {
    Exactly(Nm),
    Room((Nm, Nm)),
}

fn largest(cfg: &Config, id: &str, (w, h): (Nm, Nm), start: Size) -> Nm {
    let (o, at) = (&cfg.options, |s: Size| s.at(cfg.distance));
    let line = wt(cfg.layout.line_weight);
    match id {
        "/layout/spacing_x" => w,
        "/layout/spacing_y" | "/options/tall/line_height" => h,
        "/options/tall/tick" => h / 2,
        "/options/ladder/tick" => w.min(h) * 9 / 20,
        "/options/box/ring" => at(o.box_test.size) - line - MM / 10,
        "/options/dots/step" => at(o.dots.largest).max(at(o.dots.smallest)),
        "/options/box/click" => 4 * at(start),
        "/options/steel/plate" | "/options/rack/plate" => LARGEST,
        _ => w.min(h),
    }
}

pub fn size(cfg: &Config, id: &str, now: Size, start: Size, most: Most) -> Option<Slider> {
    let first = start;
    let d = cfg.distance;
    let start = match start.raw() {
        0 => Size::nm(IN / 8),
        _ => start,
    };
    let in_unit = |nm: Nm| match now {
        Size::Length { .. } => nm,
        Size::Angle { unit, .. } => (unit.measure(nm, d) * 1e6) as i64,
    };
    let step = match (now, start) {
        (Size::Length { .. }, _) => length_step(start.at(d), cfg.units.length),
        (Size::Angle { unit, .. }, Size::Angle { micro, unit: u }) if u == unit => {
            angle_step(micro, unit)
        }
        (Size::Angle { unit, .. }, _) => angle_step(in_unit(start.at(d)), unit),
    };
    let lo = if may_be_zero(id) {
        0
    } else {
        let least = if id == "/options/box/size" { CM } else { MM };
        in_unit(least).max(step)
    };
    let room = match most {
        Most::Exactly(m) => return Slider::between(lo, in_unit(m.max(0)), step, 1),
        Most::Room(room) => room,
    };
    let hi = in_unit(largest(cfg, id, room, first).max(MM));
    let mut own = cfg.clone();
    let hi = match size_of(&mut own, id) {
        None => hi,
        Some(_) => {
            let ends = (div_up(lo.into(), step.into()), hi / step);
            let with = |c: &mut Config, k: i64| {
                if let Some(s) = size_of(c, id) {
                    *s = now.with_raw(k * step);
                }
            };
            let zero = id == "/options/sight/zero_dot";
            let mut on = tried(cfg, with);
            step * holds(ends, |k| {
                let c = on(k);
                c.drawn > 0 && !(zero && c.short.is_some())
            })
        }
    };
    let first = div_up(lo.into(), step.into()) * step;
    Slider::between(first, hi.max(first + step), step, 1)
}

fn may_be_zero(id: &str) -> bool {
    id.ends_with("/dot")
        || matches!(
            id,
            "/options/box/ring"
                | "/options/bull/inner"
                | "/options/tall/tick_width"
                | "/options/tall/major_width"
                | "/options/ladder/tick_width"
        )
}

pub fn points(id: &str, now: i64) -> Option<Slider> {
    let (lo, hi, step) = match id {
        "/layout/text_size" => (4_000, 72_000, 500),
        _ if id.starts_with("/grid/") => (50, 20_000, 50),
        _ => (250, 20_000, 250),
    };
    Slider::up_to(lo, hi, now, step)
}

fn count_of<'a>(cfg: &'a mut Config, id: &str) -> Option<&'a mut i64> {
    let o = &mut cfg.options;
    Some(match id {
        "/layout/rows" => &mut cfg.layout.rows,
        "/layout/cols" => &mut cfg.layout.cols,
        "/options/bull/count" => &mut o.bull.count,
        "/options/steel/per_row" => &mut o.steel.per_row,
        "/options/rack/per_row" => &mut o.rack.per_row,
        "/options/tall/range" => &mut o.tall.range,
        "/options/ladder/range" => &mut o.ladder.range,
        _ => return None,
    })
}

pub fn count(cfg: &Config, id: &str, now: i64) -> Option<Slider> {
    let most = |least: i64, most: i64| {
        let with = |c: &mut Config, n: i64| {
            if let Some(v) = count_of(c, id) {
                *v = n;
            }
        };
        let racks = matches!(cfg.style, Style::Steel | Style::PlateRack);
        let all = |c: &Count, n: i64| match id {
            _ if racks => c.short.is_none(),
            "/layout/rows" => c.rows >= n,
            "/layout/cols" => c.cols >= n,
            "/options/bull/count" => c.drawn >= n,
            _ => c.short.is_none(),
        };
        let mut on = tried(cfg, with);
        let mut fits = |n: i64| all(&on(n), n);
        let mut n = 1;
        while n < most && fits(2 * n) {
            n *= 2;
        }
        between(n, 2 * n, fits).clamp(least, most)
    };
    let (lo, hi, step) = match id {
        "/grid/divisions" => (1, 20, 1),
        "/grid/major_every" => (1, 100, 1),
        "/options/load/rings" | "/options/bull/rings" => (1, 20, 1),
        "/options/load/shots" => (0, 20, 1),
        "/options/tall/label_every" | "/options/ladder/label_every" => (1, 100, 1),
        "/options/steel/sims" | "/options/rack/sims" => (1, 20, 1),
        "/layout/rows" | "/layout/cols" | "/options/rack/per_row" => (1, most(2, MOST_ROWS), 1),
        "/options/bull/count" => (1, most(2, 1_000), 1),
        "/options/steel/per_row" => (0, most(2, MOST_ROWS), 1),
        "/options/tall/range" | "/options/ladder/range" => (0, most(2, 1_000), 1),
        "/export/dpi" => (100, 1_200, 50),
        "/export/ladder_pages" => (1, 50, 1),
        _ => return None,
    };
    Slider::up_to(lo, hi, now, step)
}

pub fn distance(cfg: &Config, id: &str, now: Nm) -> Option<Slider> {
    let unit = cfg.units.distance;
    let step = match unit {
        DistanceUnit::Ft => 10 * unit.nm(),
        _ => 5 * unit.nm(),
    };
    let (lo, hi) = match id {
        "/distance" => (step, 5_000 * YD),
        "/options/sight/zero_distance" => (10 * YD, 500 * YD),
        "/options/steel/sim_start" | "/options/rack/sim_start" => (step, 5_000 * YD),
        "/options/steel/sim_step" | "/options/rack/sim_step" => (0, 1_000 * YD),
        _ => return None,
    };
    Slider::up_to(lo, hi, now, step)
}

pub fn charge_step(cfg: &Config) -> i64 {
    match cfg.options.load.unit {
        ChargeUnit::Gr => 100,
        ChargeUnit::G => 10,
    }
}

pub fn seat_step(cfg: &Config) -> Nm {
    match cfg.units.length {
        LengthUnit::In => IN / 1000,
        _ => MM / 50,
    }
}

pub fn charge(cfg: &Config, id: &str, now: i64) -> Option<Slider> {
    let (hi, step) = match (id, cfg.options.load.unit) {
        ("/options/load/charge_start", ChargeUnit::Gr) => (300_000, 500),
        ("/options/load/charge_start", ChargeUnit::G) => (20_000, 50),
        (_, ChargeUnit::Gr) => (10_000, charge_step(cfg)),
        (_, ChargeUnit::G) => (600, charge_step(cfg)),
    };
    Slider::up_to(0, hi, now, step)
}

pub fn speed(now: i64) -> Option<Slider> {
    Slider::up_to(300, 5_000, now, 50)
}

pub fn length(cfg: &Config, id: &str, now: Nm) -> Option<Slider> {
    let step = length_step(IN, cfg.units.length);
    let pick = |inch: Nm, metric: Nm| match cfg.units.length {
        LengthUnit::In => inch,
        _ => metric,
    };
    let (w, h) = match cfg.tile.on {
        true => (cfg.tile.width, cfg.tile.height),
        false => cfg.paper.dims(),
    };
    let half = |all: Nm| (all / 2 - cfg.paper.margin).max(step);
    match id {
        "/layout/offset_x" => Slider::between(-half(w), half(w), step, 1),
        "/layout/offset_y" => Slider::between(-half(h), half(h), step, 1),
        "/options/sight/scope_height" => Slider::between(0, 6 * IN, step, 1),
        "/options/load/seat_start" => Slider::up_to(0, 6 * IN, now, pick(IN / 100, MM / 5)),
        "/options/load/seat_step" => {
            let far = pick(IN / 20, MM);
            Slider::up_to(-far, far, now, seat_step(cfg))
        }
        "/paper/width" | "/paper/height" => {
            Slider::up_to(3 * IN, LARGEST, now, pick(IN / 4, 5 * MM))
        }
        "/tile/width" => Slider::whole_sheets(page::tile_fits(cfg).0),
        "/tile/height" => Slider::whole_sheets(page::tile_fits(cfg).1),
        "/tile/overlap" => Slider::between(0, IN, step, 1),
        "/card/row_height" => Slider::up_to(IN / 5, 2 * IN, now, step),
        "/card/notes_height" => Slider::up_to(IN / 5, 12 * IN, now, step),
        _ => None,
    }
}

pub fn place(cfg: &Config, t: &Target, across: bool) -> Option<Slider> {
    let (lo, hi) = if across { t.across } else { t.down };
    let grid = (cfg.grid.square.at(cfg.distance), cfg.grid.divisions);
    let on_grid = cfg.layout.snap && grid.0 / grid.1 <= IN && grid.0 / grid.1 >= MM / 2;
    let (unit, div) = match on_grid {
        true => grid,
        false => (length_step(IN, cfg.units.length), 1),
    };
    Slider::between(lo, hi, unit, div)
}

pub fn start(cfg: &Config, id: &str) -> Size {
    static NEW: LazyLock<Vec<Value>> = LazyLock::new(|| {
        let new = |s: &Style| serde_json::to_value(Config::with_style(*s));
        Style::ALL
            .iter()
            .map(|s| new(s).unwrap_or_default())
            .collect()
    });
    let set = NEW[cfg.style as usize].pointer(id);
    let set = set.and_then(|v| serde_json::from_value(v.clone()).ok());
    set.unwrap_or(match id {
        "/options/dots/step" => Size::nm(IN / 8),
        "/options/tall/line_height" => Size::nm(5 * IN),
        _ => Size::nm(2 * IN),
    })
}
