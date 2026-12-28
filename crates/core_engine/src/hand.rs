use crate::fields::{self, Field};
use crate::model::{Config, Spot, Style, MOST_SPOTS};
use crate::page;
use crate::scene::Rect;
use crate::targets::{Count, Target};
use crate::units::{scaled, LengthUnit, Nm, Size, CM, IN};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hand {
    pub custom: Field,
    pub picked: usize,
    pub total: usize,
    pub fields: Vec<Field>,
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
