use crate::fields::{self, Field};
use crate::model::{Config, Spot, Style, MOST_SPOTS};
use crate::page;
use crate::scene::Rect;
use crate::targets::{Count, Target};
use crate::units::{scaled, LengthUnit, Nm, Size, CM, IN};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hand {
    pub custom: Field,
    pub picked: usize,
    pub total: usize,
    pub fields: Vec<Field>,
    pub middle: Vec<Field>,
}

pub fn panel(cfg: &Config, count: &Count, picked: usize) -> Option<Hand> {
    let total = cfg.layout.spots.len();
    let on = cfg.by_hand() && picked < total;
    cfg.style.has_spots().then(|| Hand {
        custom: fields::custom(cfg),
        picked,
        total: if on { total } else { 0 },
        fields: match on {
            true => fields::spot(cfg, count, picked),
            false => Vec::new(),
        },
        middle: match cfg.by_hand() {
            true => fields::middle(cfg, count),
            false => Vec::new(),
        },
    })
}

pub fn set_custom(cfg: &mut Config, on: bool) -> Result<(), String> {
    if on == cfg.layout.custom {
        return Ok(());
    }
    if !on {
        cfg.layout.custom = false;
        cfg.layout.spots.clear();
        return Ok(());
    }
    if !cfg.style.has_spots() {
        return Err("These targets can't be placed one by one".into());
    }
    let count = page::count(cfg);
    let targets = count.targets;
    if targets.is_empty() {
        return Err("There are no targets to place".into());
    }
    if targets.len() > MOST_SPOTS {
        return Err(format!(
            "Up to {MOST_SPOTS} targets can be placed one by one"
        ));
    }
    let middle = count.middle.filter(|m| m.own).map(|m| m.at);
    let shared = cfg.options.dots.largest.at(cfg.distance) / 2 * 2;
    let same = cfg.style != Style::DotDrill || targets.iter().all(|t| t.size == shared);
    let spot = |(n, t): (usize, &Target)| Spot {
        x: t.x,
        y: t.y,
        ..match Some(n) == middle {
            true => cfg.aim.centre.clone(),
            false => Spot {
                size: (!same).then(|| Size::nm(t.size)),
                ..Spot::default()
            },
        }
    };
    let spots = targets.iter().enumerate().map(spot).collect();
    cfg.layout.spots = spots;
    cfg.layout.custom = true;
    Ok(())
}

pub fn add(cfg: &mut Config, like: usize) -> Result<usize, String> {
    if !cfg.by_hand() {
        return Err("Turn on Custom Layout first".into());
    }
    let next = cfg.layout.spots.len();
    if next >= MOST_SPOTS {
        return Err(format!("A sheet holds up to {MOST_SPOTS} targets"));
    }
    let spot = cfg.layout.spots.get(like).ok_or("That target is gone")?;
    let mut after = cfg.clone();
    after.layout.spots.push(spot.clone());
    let mut targets = page::count(&after).targets;
    let new = targets.pop().ok_or("That target is gone")?;
    let place = free_place(cfg, &new, &targets);
    let (x, y) = place.ok_or("There is no room for another target")?;
    let spot = Spot {
        x,
        y,
        ..spot.clone()
    };
    cfg.layout.spots.push(spot);
    Ok(next)
}

pub fn remove(cfg: &mut Config, n: usize) -> Result<(), String> {
    let spots = &mut cfg.layout.spots;
    if n >= spots.len() {
        return Err("That target is gone".into());
    }
    if spots.len() == 1 {
        return Err("Keep at least one target".into());
    }
    spots.remove(n);
    Ok(())
}

#[derive(Clone, Copy)]
struct Line {
    pitch: Option<Nm>,
    from: Nm,
}

fn commonest(all: impl Iterator<Item = Nm>) -> Option<(Nm, usize)> {
    let mut seen = BTreeMap::new();
    all.for_each(|v| *seen.entry(v).or_insert(0) += 1);
    seen.into_iter().rev().max_by_key(|(_, n)| *n)
}

impl Line {
    fn through(at: &[(Nm, Nm)]) -> Option<Self> {
        let mut rows = at.to_vec();
        rows.sort_unstable_by_key(|(v, other)| (*other, *v));
        let gaps = rows
            .windows(2)
            .filter(|w| w[0].1 == w[1].1 && w[0].0 != w[1].0)
            .map(|w| w[1].0 - w[0].0);
        let pitch = commonest(gaps).filter(|(_, n)| *n > 1).map(|g| g.0);
        let part = |v: Nm| pitch.map_or(v, |p| v.rem_euclid(p));
        let from = commonest(at.iter().map(|(v, _)| part(*v)))?.0;
        Some(Self { pitch, from })
    }

    fn step(&self, v: Nm) -> Option<i64> {
        match self.pitch {
            Some(p) => ((v - self.from) % p == 0).then(|| (v - self.from) / p),
            None => (v == self.from).then_some(0),
        }
    }

    fn at(&self, k: i64) -> Nm {
        self.from + k * self.pitch.unwrap_or(0)
    }

    fn steps(&self, (first, last): (i64, i64), grows: bool, (lo, hi): (Nm, Nm)) -> (i64, i64) {
        match self.pitch.filter(|_| grows) {
            Some(p) => (
                first.min(-(self.from - lo).div_euclid(p)),
                last.max((hi - self.from).div_euclid(p)),
            ),
            None => (first, last),
        }
    }
}

pub fn refill(cfg: &mut Config, was: &Count) {
    let sized = cfg.style == Style::DotDrill;
    if !cfg.by_hand() || !(sized || matches!(cfg.style, Style::SightIn | Style::AimGrid)) {
        return;
    }
    let now = page::count(cfg);
    let spots = &cfg.layout.spots;
    let places: Vec<(Nm, Nm)> = spots.iter().map(|s| (s.x, s.y)).collect();
    let turned: Vec<(Nm, Nm)> = places.iter().map(|(x, y)| (*y, *x)).collect();
    let (Some(across), Some(down)) = (Line::through(&places), Line::through(&turned)) else {
        return;
    };
    let cell = |s: &Spot| Some((across.step(s.x)?, down.step(s.y)?));
    let usual = |x: Nm, y: Nm, size: Option<Size>| Spot {
        x,
        y,
        size: size.filter(|_| sized),
        ..Spot::default()
    };
    let plain = |s: &Spot| *s == usual(s.x, s.y, s.size) && cell(s).is_some();
    let lined = spots.iter().filter(|s| cell(s).is_some()).count();
    if lined < 4 || 2 * lined < spots.len() {
        return;
    }
    let gone = |n: usize| {
        let fitted = was.targets.get(n).is_some_and(|t| t.fits);
        plain(&spots[n]) && fitted && !now.targets[n].fits
    };
    let kept: Vec<(&Spot, &Target)> = (0..spots.len())
        .filter(|n| !gone(*n))
        .map(|n| (&spots[n], &now.targets[n]))
        .collect();
    let like = kept.iter().filter(|(s, _)| plain(s)).map(|(_, t)| *t);
    let Some(like) = like.max_by_key(|t| (t.covers.h(), t.covers.w())) else {
        return;
    };
    let cells: Vec<(i64, i64)> = kept.iter().filter_map(|(s, _)| cell(s)).collect();
    let ends = |of: fn(&(i64, i64)) -> i64| {
        let (lo, hi) = (cells.iter().map(of).min(), cells.iter().map(of).max());
        (lo.unwrap_or(0), hi.unwrap_or(0))
    };
    let (cols, rows) = (ends(|c| c.0), ends(|c| c.1));
    let more_cols = across.steps(cols, now.room.0 > was.room.0, like.across);
    let more_rows = down.steps(rows, now.room.1 > was.room.1, like.down);
    let own: Vec<Rect> = kept
        .iter()
        .filter(|(s, t)| !plain(s) && t.fits)
        .map(|(_, t)| t.covers)
        .collect();
    let holds = |(lo, hi): (i64, i64), v: i64| (lo..=hi).contains(&v);
    let clear = |x: Nm, y: Nm| {
        let (dx, dy) = (x - like.x, y - like.y);
        let r = Rect {
            x0: like.covers.x0 + dx,
            y0: like.covers.y0 + dy,
            x1: like.covers.x1 + dx,
            y1: like.covers.y1 + dy,
        };
        holds(like.across, x) && holds(like.down, y) && !own.iter().any(|o| o.touches(&r))
    };
    let size_near = |x: Nm, y: Nm| {
        let near = kept.iter().map(|(s, _)| *s).filter(|s| plain(s));
        near.min_by_key(|s| (s.x - x).abs().max((s.y - y).abs()))?
            .size
    };
    let mut order: BTreeMap<Nm, Vec<i64>> = BTreeMap::new();
    for j in more_rows.0..=more_rows.1 {
        order.entry(down.at(j).abs()).or_default().push(j);
    }
    let mut next: Vec<Spot> = kept.iter().map(|(s, _)| (*s).clone()).collect();
    for level in order.into_values() {
        let pairs = level
            .into_iter()
            .flat_map(|j| (more_cols.0..=more_cols.1).map(move |i| (i, j)));
        let mut new: Vec<Spot> = pairs
            .filter(|(i, j)| !(holds(cols, *i) && holds(rows, *j)))
            .map(|(i, j)| (across.at(i), down.at(j)))
            .filter(|(x, y)| clear(*x, *y))
            .take(MOST_SPOTS + 1)
            .map(|(x, y)| usual(x, y, size_near(x, y)))
            .collect();
        if next.len() + new.len() > MOST_SPOTS {
            break;
        }
        next.append(&mut new);
    }
    if spots.is_sorted_by_key(|s| (s.y, s.x)) {
        next.sort_by_key(|s| (s.y, s.x));
    }
    cfg.layout.spots = next;
}

pub fn to_middle(cfg: &mut Config, n: usize) -> Result<(), String> {
    let spots = &mut cfg.layout.spots;
    let from = spots.get(n).ok_or("That target is gone")?;
    let from = (from.x, from.y);
    if let Some(s) = spots.iter_mut().find(|s| (s.x, s.y) == (0, 0)) {
        (s.x, s.y) = from;
    }
    (spots[n].x, spots[n].y) = (0, 0);
    let targets = page::count(cfg).targets;
    let (t, others) = (targets[n].covers, targets.iter().enumerate());
    let mut others = others.filter(|(i, o)| *i != n && o.fits);
    match targets[n].fits && !others.any(|(_, o)| o.covers.touches(&t)) {
        true => Ok(()),
        false => Err("There is no room in the center".into()),
    }
}

fn free_place(cfg: &Config, t: &Target, targets: &[Target]) -> Option<(Nm, Nm)> {
    let square = cfg.grid.square.at(cfg.distance).max(1);
    let steps = match cfg.layout.snap {
        true => [(square, 1), (square, cfg.grid.divisions.max(1))],
        false if cfg.units.length == LengthUnit::In => [(IN, 2), (IN, 20)],
        false => [(CM, 1), (CM, 10)],
    };
    steps.into_iter().find_map(|s| free_step(t, targets, s))
}

fn free_step(t: &Target, targets: &[Target], (unit, div): (Nm, i64)) -> Option<(Nm, Nm)> {
    let coarse = (t.covers.w().min(t.covers.h()) / 4 * div / unit).max(1);
    let at = |k: i64| scaled(k * coarse, unit, div);
    let steps = |(lo, hi): (Nm, Nm)| {
        let most = lo.abs().max(hi.abs()) * div / unit / coarse;
        (-most..=most)
            .map(at)
            .filter(|v| (lo..=hi).contains(v))
            .collect::<Vec<_>>()
    };
    let (xs, ys) = (steps(t.across), steps(t.down));
    let taken: Vec<Rect> = targets
        .iter()
        .filter(|o| o.fits)
        .map(|o| o.covers)
        .collect();
    let mut all: Vec<(i128, Nm, Nm)> = ys
        .iter()
        .flat_map(|&y| {
            xs.iter()
                .map(move |&x| (i128::from(x).pow(2) + i128::from(y).pow(2), y, x))
        })
        .collect();
    all.sort_unstable();
    let clear = |x: Nm, y: Nm| {
        let (dx, dy) = (x - t.x, y - t.y);
        let r = Rect {
            x0: t.covers.x0 + dx,
            y0: t.covers.y0 + dy,
            x1: t.covers.x1 + dx,
            y1: t.covers.y1 + dy,
        };
        !taken.iter().any(|o| o.touches(&r))
    };
    all.into_iter()
        .find(|&(_, y, x)| clear(x, y))
        .map(|(_, y, x)| (x, y))
}
