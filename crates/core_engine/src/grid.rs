use crate::model::{Config, GridEdge, GridExtent, GridStyle};
use crate::place::wt;
use crate::scene::{p, Canvas, Rect, Role};
use crate::units::{scaled, Nm, Size, IN, MM};

const FINEST: Nm = MM / 4;
const MOST_MARKS: i64 = 20_000;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Minor,
    Square,
    Major,
}

pub fn divisions(cfg: &Config) -> i64 {
    let square = cfg.grid.square.at(cfg.distance);
    match square / cfg.grid.divisions >= FINEST {
        true => cfg.grid.divisions,
        false => 1,
    }
}

fn is_fitted(cfg: &Config) -> bool {
    let g = &cfg.grid;
    g.edge != GridEdge::Cut && g.extent == GridExtent::Sheet && g.style != GridStyle::None
}

fn whole(cfg: &Config, half: Nm) -> Nm {
    if !is_fitted(cfg) {
        return half;
    }
    let square = cfg.grid.square.at(cfg.distance).max(1);
    let most = |div: i64| {
        let k = (i128::from(half) * i128::from(div) / i128::from(square)) as i64;
        [k + 1, k, k - 1]
            .into_iter()
            .filter(|k| *k > 0)
            .map(|k| scaled(k, square, div))
            .find(|at| *at <= half)
    };
    let first = match cfg.grid.edge {
        GridEdge::Square => 1,
        _ => divisions(cfg),
    };
    most(first).or(most(divisions(cfg))).unwrap_or(half)
}

pub fn fitted(cfg: &Config, r: Rect) -> Rect {
    if !is_fitted(cfg) || r.w() <= 0 || r.h() <= 0 {
        return r;
    }
    Rect::around(r.centre(), whole(cfg, r.w() / 2), whole(cfg, r.h() / 2))
}

pub fn snug(cfg: &Config, r: Rect) -> Rect {
    let half = whole(cfg, r.w() / 2);
    if r.w() <= 0 || half * 20 < r.w() * 9 {
        return r;
    }
    let c = r.centre().x;
    Rect {
        x0: c - half,
        x1: c + half,
        ..r
    }
}

pub fn sizes_that_fit(cfg: &Config, width: Nm) -> Vec<(i64, Size)> {
    let now = cfg.grid.square.at(cfg.distance).max(1);
    let near = width / now / 2 * 2;
    [near - 2, near, near + 2, near + 4]
        .into_iter()
        .filter(|n| *n >= 2 && width / n >= MM)
        .map(|n| (n, size_across(cfg, width, n)))
        .collect()
}

pub fn size_across(cfg: &Config, width: Nm, n: i64) -> Size {
    let nm = width / n.max(1);
    let Size::Angle { unit, .. } = cfg.grid.square else {
        return Size::nm(nm);
    };
    let mut s = Size::Angle {
        micro: (unit.measure(nm, cfg.distance) * 1e6) as i64,
        unit,
    };
    while s.at(cfg.distance) > nm && s.raw() > 0 {
        s = s.with_raw(s.raw() - 1);
    }
    s
}

fn lines(cfg: &Config, half: Nm) -> Vec<(Nm, Kind)> {
    let g = &cfg.grid;
    let square = g.square.at(cfg.distance).max(1);
    let div = divisions(cfg);
    (0..)
        .map(|i| {
            let kind = match (i % div, i / div % g.major_every) {
                (0, 0) => Kind::Major,
                (0, _) => Kind::Square,
                _ => Kind::Minor,
            };
            (scaled(i, square, div), kind)
        })
        .take_while(|(at, _)| *at < half || (*at == half && !g.border))
        .collect()
}

fn both(at: Nm) -> impl Iterator<Item = Nm> {
    [-at, at].into_iter().take(if at == 0 { 1 } else { 2 })
}

pub fn every(cfg: &Config, areas: &[Rect]) -> usize {
    if !matches!(cfg.grid.style, GridStyle::Dots | GridStyle::Crosses) {
        return 1;
    }
    let square = cfg.grid.square.at(cfg.distance).max(1);
    let marks = |k: usize| -> i64 {
        let n = |side: Nm| 2 * (side.max(0) / 2 / (square * k as i64)) + 1;
        areas.iter().map(|r| n(r.w()) * n(r.h())).sum()
    };
    [1, 2, 5, 10, 20, 50, 100, 200, 500]
        .into_iter()
        .find(|k| marks(*k) <= MOST_MARKS)
        .unwrap_or(1000)
}

pub fn draw(cv: &mut Canvas, cfg: &Config, r: Rect, every: usize) {
    if r.w() <= 0 || r.h() <= 0 {
        return;
    }
    let g = &cfg.grid;
    let c = r.centre();
    let (hx, hy) = (r.w() / 2, r.h() / 2);
    let (xs, ys) = (lines(cfg, hx), lines(cfg, hy));
    let ink = cv.ink.clone();
    let look = |k: Kind| match k {
        Kind::Minor => (Role::GridMinor, g.minor_weight, g.minor_color.as_str()),
        Kind::Square => (Role::GridSquare, g.square_weight, g.major_color.as_str()),
        Kind::Major => (Role::GridMajor, g.major_weight, g.major_color.as_str()),
    };
    match g.style {
        GridStyle::Solid | GridStyle::DottedMinor => {
            for kind in [Kind::Minor, Kind::Square, Kind::Major] {
                let (role, weight, color) = look(kind);
                cv.ink = color.into();
                let first = cv.items.len();
                let dotted = g.style == GridStyle::DottedMinor && kind == Kind::Minor;
                let mut rule = |a, b, mid| {
                    if dotted {
                        cv.line(role, mid, a, weight);
                        cv.line(role, mid, b, weight);
                    } else {
                        cv.line(role, a, b, weight);
                    }
                };
                for x in xs.iter().filter(|l| l.1 == kind).flat_map(|l| both(l.0)) {
                    rule(p(c.x + x, r.y0), p(c.x + x, r.y1), p(c.x + x, c.y));
                }
                for y in ys.iter().filter(|l| l.1 == kind).flat_map(|l| both(l.0)) {
                    rule(p(r.x0, c.y + y), p(r.x1, c.y + y), p(c.x, c.y + y));
                }
                cv.items[first..].iter_mut().for_each(|i| i.dotted = dotted);
            }
        }
        GridStyle::Dots | GridStyle::Crosses => marks(cv, cfg, r, &xs, &ys, every),
        GridStyle::EdgeTicks => {
            for kind in [Kind::Minor, Kind::Square, Kind::Major] {
                let (_, weight, color) = look(kind);
                cv.ink = color.into();
                let len = tick_len(kind);
                let clear = |half: Nm| move |l: &&(Nm, Kind)| l.1 == kind && l.0 + EDGE < half;
                if hy > EDGE {
                    for x in xs.iter().filter(clear(hx)).flat_map(|l| both(l.0)) {
                        for (y, d) in [(r.y0, len), (r.y1, -len)] {
                            cv.line(Role::EdgeTick, p(c.x + x, y), p(c.x + x, y + d), weight);
                        }
                    }
                }
                if hx > EDGE {
                    for y in ys.iter().filter(clear(hy)).flat_map(|l| both(l.0)) {
                        for (x, d) in [(r.x0, len), (r.x1, -len)] {
                            cv.line(Role::EdgeTick, p(x, c.y + y), p(x + d, c.y + y), weight);
                        }
                    }
                }
            }
        }
        GridStyle::None => {}
    }
    if g.border {
        cv.ink = g.major_color.as_str().into();
        cv.rect(Role::GridBorder, r, g.border_weight);
    }
    cv.ink = ink;
}

pub const EDGE: Nm = IN * 3 / 20;

fn tick_len(k: Kind) -> Nm {
    match k {
        Kind::Minor => EDGE / 3,
        Kind::Square => EDGE * 2 / 3,
        Kind::Major => EDGE,
    }
}

fn marks(
    cv: &mut Canvas,
    cfg: &Config,
    r: Rect,
    xs: &[(Nm, Kind)],
    ys: &[(Nm, Kind)],
    every: usize,
) {
    let g = &cfg.grid;
    let square = g.square.at(cfg.distance);
    let c = r.centre();
    let whole = |v: &[(Nm, Kind)]| -> Vec<(Nm, Kind)> {
        v.iter().filter(|l| l.1 != Kind::Minor).copied().collect()
    };
    let (xs, ys) = (whole(xs), whole(ys));
    cv.ink = g.major_color.as_str().into();
    for kind in [Kind::Square, Kind::Major] {
        let weight = match kind {
            Kind::Major => g.major_weight,
            _ => g.square_weight,
        };
        let reach = match g.style {
            GridStyle::Dots => (4 * wt(weight)).min(square / 4),
            _ => (IN / 16).min(square / 4),
        };
        for y in ys.iter().step_by(every) {
            for x in xs.iter().step_by(every) {
                let both_major = x.1 == Kind::Major && y.1 == Kind::Major;
                let inside = x.0 + reach < r.w() / 2 && y.0 + reach < r.h() / 2;
                if both_major != (kind == Kind::Major) || !inside {
                    continue;
                }
                for q in both(y.0).flat_map(|b| both(x.0).map(move |a| p(c.x + a, c.y + b))) {
                    if g.style == GridStyle::Dots {
                        cv.disc(Role::GridMark, q, reach);
                    } else {
                        let (a, b) = (p(q.x - reach, q.y), p(q.x + reach, q.y));
                        cv.line(Role::GridMark, a, b, weight);
                        let (a, b) = (p(q.x, q.y - reach), p(q.x, q.y + reach));
                        cv.line(Role::GridMark, a, b, weight);
                    }
                }
            }
        }
    }
}
