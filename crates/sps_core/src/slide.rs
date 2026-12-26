//! Sliders.
//!
//! A slider counts whole steps, and only the core knows what a step is, so
//! wherever it stops is an exact round size and never a pixel's worth of one.

use crate::model::{ChargeUnit, Config, Style};
use crate::targets::Target;
use crate::units::{scaled, AngleUnit, DistanceUnit, LengthUnit, Nm, Size, CM, IN, MM, YD};
use serde::Serialize;
use serde_json::Value;
use std::sync::LazyLock;

/// What the frontend needs to draw one, in steps.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Slide {
    pub min: i64,
    pub max: i64,
    /// Between two steps for a typed value that is not on one.
    pub at: f64,
}

/// One step is `unit / div` of whatever the setting is stored in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slider {
    unit: i64,
    div: i64,
    min: i64,
    max: i64,
}

fn div_up(a: i128, b: i128) -> i64 {
    (a.div_euclid(b) + i128::from(a.rem_euclid(b) != 0)) as i64
}

/// One nudge for a length of about `nm`.
pub fn length_step(nm: Nm, unit: LengthUnit) -> Nm {
    match unit {
        LengthUnit::In if nm.abs() < IN / 2 => IN / 100,
        LengthUnit::In => IN / 20,
        _ if nm.abs() < CM => MM / 2,
        _ => MM,
    }
}

/// One nudge for an angle of about `micro`.
pub fn angle_step(micro: i64, unit: AngleUnit) -> i64 {
    match unit {
        AngleUnit::Mil if micro < 1_000_000 => 10_000,
        AngleUnit::Mil => 100_000,
        _ if micro < 1_000_000 => 50_000,
        _ => 250_000,
    }
}

impl Slider {
    /// Every step from `lo` to `hi`, or None if there are none to choose from.
    fn between(lo: i64, hi: i64, unit: i64, div: i64) -> Option<Self> {
        let wide = |v: i64| i128::from(v) * i128::from(div);
        let s = Self {
            unit,
            div,
            min: div_up(wide(lo), i128::from(unit)),
            max: -div_up(-wide(hi), i128::from(unit)),
        };
        (s.min < s.max).then_some(s)
    }

    /// Every step from `lo` to `hi`, or as far as `now` if that is more.
    fn up_to(lo: i64, hi: i64, now: i64, step: i64) -> Option<Self> {
        Self::between(lo, hi.max(now), step, 1)
    }

    /// The exact value `k` steps along.
    pub fn value(&self, k: i64) -> i64 {
        scaled(k.clamp(self.min, self.max), self.unit, self.div)
    }

    pub fn show(&self, raw: i64) -> Slide {
        let at = raw as f64 * self.div as f64 / self.unit as f64;
        Slide {
            min: self.min,
            max: self.max,
            at: at.clamp(self.min as f64, self.max as f64),
        }
    }
}

/// Up to about four times what the setting starts as, in steps that suit it.
/// `now` is the size it has, `start` the one a new target has, and `most` the
/// largest that fits.
pub fn size(cfg: &Config, id: &str, now: Size, start: Size, most: Option<Nm>) -> Option<Slider> {
    let d = cfg.distance;
    let start = match start.raw() {
        0 => Size::nm(IN / 8),
        _ => start,
    };
    let in_unit = |nm: Nm| match now {
        Size::Length { .. } => nm,
        Size::Angle { unit, .. } => (unit.measure(nm, d) * 1e6) as i64,
    };
    let (start, step) = match (now, start) {
        (Size::Length { .. }, _) => {
            let nm = start.at(d);
            (nm, length_step(nm, cfg.units.length))
        }
        (Size::Angle { unit, .. }, Size::Angle { micro, unit: u }) if u == unit => {
            (micro, angle_step(micro, unit))
        }
        (Size::Angle { unit, .. }, _) => {
            let micro = in_unit(start.at(d));
            (micro, angle_step(micro, unit))
        }
    };
    let steps = |v: i64| div_up(v.into(), step.into()) * step;
    let (hi, now) = (steps(4 * start), steps(now.raw()));
    let lo = if may_be_zero(id) {
        0
    } else {
        // The smallest box is larger than the smallest of anything else.
        let least = if id == "/options/box/size" { CM } else { MM };
        in_unit(least).max(step)
    };
    match most {
        Some(m) => Slider::between(lo, hi.max(now).min(in_unit(m.max(0))), step, 1),
        None => Slider::up_to(lo, hi, now, step),
    }
}

/// Sizes where 0 leaves something off.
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

/// Line weights and type, in thousandths of a point.
pub fn points(id: &str, now: i64) -> Option<Slider> {
    let (lo, hi, step) = match id {
        "/layout/text_size" => (4_000, 36_000, 500),
        // Grid lines are the thinnest on the sheet.
        _ if id.starts_with("/grid/") => (50, 3_000, 50),
        _ => (250, 8_000, 250),
    };
    Slider::up_to(lo, hi, now, step)
}

/// How many of something.
pub fn count(id: &str, now: i64) -> Option<Slider> {
    let (lo, hi, step) = match id {
        "/grid/divisions" | "/grid/major_every" | "/options/load/rings" => (1, 10, 1),
        "/options/load/shots" => (0, 10, 1),
        "/options/bull/rings" => (1, 12, 1),
        "/options/tall/label_every" | "/options/ladder/label_every" => (1, 20, 1),
        "/options/steel/sims" | "/options/rack/sims" => (1, 8, 1),
        "/layout/rows" | "/layout/cols" | "/options/rack/per_row" => (1, 12, 1),
        "/options/bull/count" => (1, 30, 1),
        // The far left is automatic: the sheet has no one number to start from.
        "/options/steel/per_row" => (0, 12, 1),
        "/options/tall/range" | "/options/ladder/range" => (0, 60, 1),
        "/export/dpi" => (100, 1_200, 50),
        "/export/ladder_pages" => (1, 10, 1),
        _ => return None,
    };
    Slider::up_to(lo, hi, now, step)
}

/// How far away something is.
pub fn distance(cfg: &Config, id: &str, now: Nm) -> Option<Slider> {
    let unit = cfg.units.distance;
    let (yard, step) = match unit {
        DistanceUnit::Ft => (3 * unit.nm(), 10 * unit.nm()),
        _ => (unit.nm(), 5 * unit.nm()),
    };
    let (lo, hi) = match id {
        "/distance" => (step, 1_000 * yard),
        "/options/sight/zero_distance" => (10 * YD, 500 * YD),
        "/options/steel/sim_start" | "/options/rack/sim_start" => (step, 1_500 * yard),
        "/options/steel/sim_step" | "/options/rack/sim_step" => (0, 500 * yard),
        _ => return None,
    };
    Slider::up_to(lo, hi, now, step)
}

/// Powder, in thousandths of a grain or gram.
pub fn charge(cfg: &Config, id: &str, now: i64) -> Option<Slider> {
    let (hi, step) = match (id, cfg.options.load.unit) {
        ("/options/load/charge_start", ChargeUnit::Gr) => (100_000, 500),
        ("/options/load/charge_start", ChargeUnit::G) => (7_000, 50),
        (_, ChargeUnit::Gr) => (3_000, 100),
        (_, ChargeUnit::G) => (200, 10),
    };
    Slider::up_to(0, hi, now, step)
}

/// Feet per second.
pub fn speed(now: i64) -> Option<Slider> {
    Slider::up_to(300, 5_000, now, 50)
}

/// A length on the paper, or one either side of nothing.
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
        "/options/load/seat_start" => Slider::up_to(0, 4 * IN, now, pick(IN / 100, MM / 5)),
        // Deeper or longer, just as far either way.
        "/options/load/seat_step" => {
            let far = pick(IN / 20, MM);
            Slider::up_to(-far, far, now, pick(IN / 1000, MM / 50))
        }
        "/paper/width" | "/paper/height" => {
            Slider::up_to(3 * IN, 24 * IN, now, pick(IN / 4, 5 * MM))
        }
        "/tile/width" | "/tile/height" => Slider::up_to(3 * IN, 48 * IN, now, pick(IN / 2, CM)),
        "/tile/overlap" => Slider::between(0, IN, step, 1),
        "/card/row_height" => Slider::up_to(IN / 5, IN, now, step),
        "/card/notes_height" => Slider::up_to(IN / 5, 3 * IN, now, step),
        _ => None,
    }
}

/// Everywhere a target placed by hand stays on the sheet: on the grid's own
/// lines if targets go there, as long as those are close enough together.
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

/// What the setting at `id` is on a new target.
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
