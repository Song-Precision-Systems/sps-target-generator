use crate::place::wt;
use crate::scene::{p, Dash, Item, Rect, Role, Scene, Shape, P, WHITE};
use crate::units::{Nm, IN};
use std::collections::BTreeSet;

pub const HOLE: Nm = IN / 100;
const STEP: Nm = IN / 60;
pub const RIM: Nm = IN / 50;
const LEAST_SOLID: Nm = IN / 5;
const MOST_ROWS: Nm = 800;
const THICK: u32 = 1500;
const LINE_DASH: Nm = IN * 3 / 50;
const GRID_DASH: Nm = IN * 3 / 100;

pub fn save(scene: &mut Scene) {
    for g in &mut scene.groups {
        let items = std::mem::take(&mut g.items);
        let crossings = Crossings::of(&items);
        for n in 0..items.len() {
            let mut i = items[n].clone();
            crossings.dash(&mut i);
            g.items.push(i);
            let i = &items[n];
            if !i.role.is_target() {
                continue;
            }
            if i.fill.as_deref().is_some_and(|f| f != WHITE) {
                holes(i, &items[n + 1..], &mut g.items);
            } else if i.weight >= THICK && !i.dotted && &*i.stroke != WHITE {
                hollow(i, &mut g.items);
            }
        }
    }
}

fn gap(shape: Shape, wide: Nm, dash: Dash) -> Item {
    Item {
        role: Role::Gap,
        shape,
        weight: (wide * 72_000 / IN) as u32,
        stroke: WHITE.into(),
        fill: None,
        dotted: false,
        dash: Some(dash),
    }
}

struct Crossings {
    across: Option<(Nm, Nm)>,
    down: Option<(Nm, Nm)>,
}

impl Crossings {
    fn of(items: &[Item]) -> Self {
        let (mut across, mut down) = (BTreeSet::new(), BTreeSet::new());
        for i in items.iter().filter(|i| is_grid_line(i)) {
            match i.shape {
                Shape::Line(a, b) if a.y == b.y => across.insert(a.y),
                Shape::Line(a, _) => down.insert(a.x),
                _ => false,
            };
        }
        let step = |all: BTreeSet<Nm>| {
            let all: Vec<Nm> = all.into_iter().collect();
            let least = all.windows(2).map(|w| w[1] - w[0]).min()?;
            Some((all[all.len() / 2], least))
        };
        Self {
            across: step(across),
            down: step(down),
        }
    }

    fn dash(&self, i: &mut Item) {
        let Shape::Line(a, b) = i.shape else { return };
        if !is_grid_line(i) {
            return;
        }
        let (from, crossed) = match a.x == b.x {
            true => (a.y.min(b.y), self.across),
            false => (a.x.min(b.x), self.down),
        };
        let Some((at, step)) = crossed else { return };
        let every = step / (step / GRID_DASH).max(1);
        if every < GRID_DASH / 2 {
            return;
        }
        let on = every * 2 / 3;
        if (a.x, a.y) > (b.x, b.y) {
            i.shape = Shape::Line(b, a);
        }
        i.dash = Some(Dash {
            on,
            off: every - on,
            skip: (on / 2 - (at - from)).rem_euclid(every),
        });
    }
}

fn is_grid_line(i: &Item) -> bool {
    let grid = matches!(i.role, Role::GridMinor | Role::GridSquare | Role::GridMajor);
    grid && !i.dotted && matches!(i.shape, Shape::Line(..))
}

fn hollow(i: &Item, out: &mut Vec<Item>) {
    let wide = wt(i.weight) * 2 / 5;
    let mut side = |a: P, b: P| {
        let (x, y) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
        let long = x.hypot(y);
        let room = long as Nm - 2 * wt(i.weight).max(RIM);
        let n = room / LINE_DASH / 2 * 2;
        if n < 2 {
            return;
        }
        let off = LINE_DASH * 2 / 3;
        let used = n * LINE_DASH - (LINE_DASH - off);
        let k = (long - used as f64) / 2.0 / long;
        let (dx, dy) = ((x * k).round() as Nm, (y * k).round() as Nm);
        let shape = Shape::Line(p(a.x + dx, a.y + dy), p(b.x - dx, b.y - dy));
        let dash = Dash {
            on: off,
            off: LINE_DASH - off,
            skip: 0,
        };
        out.push(gap(shape, wide, dash));
    };
    match &i.shape {
        Shape::Line(a, b) => side(*a, *b),
        Shape::Rect(r) => {
            let c = [p(r.x0, r.y0), p(r.x1, r.y0), p(r.x1, r.y1), p(r.x0, r.y1)];
            (0..4).for_each(|n| side(c[n], c[(n + 1) % 4]));
        }
        Shape::Poly(v) => (0..v.len()).for_each(|n| side(v[n], v[(n + 1) % v.len()])),
        Shape::Circle(c, r) => {
            let around = (std::f64::consts::TAU * *r as f64) as Nm;
            let n = around / LINE_DASH / 4 * 4;
            if n < 8 {
                return;
            }
            let every = around / n;
            let off = every * 2 / 3;
            let dash = Dash {
                on: off,
                off: every - off,
                skip: off / 2,
            };
            out.push(gap(Shape::Circle(*c, *r), wide, dash));
        }
        _ => {}
    }
}

fn holes(i: &Item, above: &[Item], out: &mut Vec<Item>) {
    let b = i.bounds();
    if b.w().min(b.h()) < LEAST_SOLID {
        return;
    }
    let c = b.centre();
    let times = (b.h().max(b.w()) / STEP / MOST_ROWS).max(0) + 1;
    let (step, half) = (STEP * times, HOLE / 2 * times);
    let near: Vec<Rect> = above
        .iter()
        .filter(|o| !o.role.is_grid())
        .map(|o| (o, o.bounds()))
        .filter(|(o, r)| r.touches(&b) && !(o.weight > 0 && r.contains(&b)))
        .map(|(o, r)| {
            let m = RIM + wt(o.weight) / 2;
            Rect::around(r.centre(), r.w() / 2 + m, r.h() / 2 + m)
        })
        .collect();
    let open = |q: P| {
        let hole = Rect::around(q, half, half);
        inside(&i.shape, q, half) && !near.iter().any(|r| r.touches(&hole))
    };
    let (rows, cols) = (b.h() / 2 / step, b.w() / 2 / step);
    for row in -rows..=rows {
        let y = c.y + row * step;
        let mut run: Option<(Nm, Nm)> = None;
        let mut write = |run: &mut Option<(Nm, Nm)>| {
            if let Some((x0, x1)) = run.take() {
                let shape = Shape::Line(p(x0 - half, y), p(x1 + half, y));
                let dash = Dash {
                    on: 2 * half,
                    off: 2 * step - 2 * half,
                    skip: 0,
                };
                out.push(gap(shape, 2 * half, dash));
            }
        };
        for col in (-cols..=cols).filter(|col| (col + row) % 2 != 0) {
            let x = c.x + col * step;
            if open(p(x, y)) {
                run = Some((run.map_or(x, |r| r.0), x));
            } else {
                write(&mut run);
            }
        }
        write(&mut run);
    }
}

fn inside(shape: &Shape, q: P, half: Nm) -> bool {
    let reach = half as f64 * std::f64::consts::SQRT_2 + RIM as f64;
    match shape {
        Shape::Circle(c, r) => ((q.x - c.x) as f64).hypot((q.y - c.y) as f64) + reach <= *r as f64,
        Shape::Rect(r) => {
            let m = half + RIM;
            r.contains(&Rect::around(q, m, m))
        }
        Shape::Poly(v) => {
            let mut within = false;
            for n in 0..v.len() {
                let (a, b) = (v[n], v[(n + 1) % v.len()]);
                if far(q, a, b) < reach {
                    return false;
                }
                let (x, y) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
                if (a.y > q.y) != (b.y > q.y) && ((q.x - a.x) as f64) < x * (q.y - a.y) as f64 / y {
                    within = !within;
                }
            }
            within
        }
        _ => false,
    }
}

fn far(q: P, a: P, b: P) -> f64 {
    let (x, y) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    let (u, v) = ((q.x - a.x) as f64, (q.y - a.y) as f64);
    let k = ((u * x + v * y) / (x * x + y * y).max(1.0)).clamp(0.0, 1.0);
    (u - k * x).hypot(v - k * y)
}
