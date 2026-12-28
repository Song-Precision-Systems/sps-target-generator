//! Which setting each thing on a sheet belongs to, so that clicking it can open
//! that setting.

use crate::model::{Config, LadderKind, Style};
use crate::scene::{Canvas, Item, Rect, Role};
use crate::targets::{Count, Target};

/// Something on the sheet and its setting.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// As in [`fields`](crate::fields).
    pub id: String,
    pub at: Rect,
}

/// Past this many of one kind they are one large part: nobody can tell them
/// apart on screen, and the window has less to read.
const MOST: usize = 1_000;

/// The setting for a shape in a target.
fn setting(cfg: &Config, role: Role) -> Option<&'static str> {
    use Style::*;
    Some(match (role, cfg.style) {
        (Role::ZeroDot, _) => "/options/sight/zero",
        // Boxes under each load.
        (Role::Card, LoadDev) => "/options/load/fields",
        (Role::Label, SightIn | AimGrid | DotDrill | MultiBull) => "/layout/numbering",
        (Role::Label, LoadDev) => match cfg.options.load.kind {
            LadderKind::Charge => "/options/load/charge_start",
            LadderKind::Seating => "/options/load/seat_start",
        },
        (Role::Label, TallTarget) => "/options/tall/label_every",
        (Role::Label, Ladder) => "/options/ladder/label_every",
        (Role::Label, BoxTest) => "/options/box/labels",
        (Role::Label, Steel) => "/options/steel/labels",
        (Role::Label, PlateRack) => "/options/rack/labels",
        // The rest of these is one part for each target.
        _ if cfg.style.has_spots() => return None,
        (Role::Aim, _) => "/aim/shape",
        (Role::Tick, TallTarget) => "/options/tall/tick",
        (Role::TrackLine, TallTarget) => "/options/tall/line_weight",
        (Role::Tick, Ladder) => "/options/ladder/tick",
        (Role::TrackLine, Ladder) => "/options/ladder/range",
        (Role::BoxSide, BoxTest) => "/options/box/size",
        (Role::Ring, BoxTest) => "/options/box/ring",
        (Role::Plate, Steel) => "/options/steel/shape",
        (Role::Plate, PlateRack) => "/options/rack/shape",
        (Role::TrackLine, PlateRack) => "/options/rack/beam",
        _ => return None,
    })
}

fn whole(style: Style) -> &'static str {
    match style {
        Style::DotDrill => "/options/dots/largest",
        Style::LoadDev => "/options/load/bull",
        Style::MultiBull => "/options/bull/outer",
        _ => "/aim/shape",
    }
}

fn put(cv: &mut Canvas, id: &str, all: Vec<Rect>) {
    if all.len() <= MOST {
        all.into_iter().for_each(|r| cv.mark(id, r));
    } else if let Some(r) = all.into_iter().reduce(Rect::union) {
        cv.mark(id, r);
    }
}

/// Note what the targets in `items` belong to.
pub fn mark(cv: &mut Canvas, cfg: &Config, count: &Count, items: &[Item]) {
    let shown = count.targets.iter().enumerate().filter(|(_, t)| t.fits);
    if cfg.by_hand() {
        for (n, t) in shown {
            cv.mark(&format!("/layout/spots/{n}/x"), t.covers);
        }
    } else {
        // With none around it, it is the only one there is.
        let middle = count.middle.filter(|_| count.targets.len() > 1);
        let middle = middle.map(|m| m.at);
        let (own, rest): (Vec<_>, Vec<_>) = shown.partition(|(n, _)| Some(*n) == middle);
        let all = |some: Vec<(usize, &Target)>| some.iter().map(|(_, t)| t.covers).collect();
        put(cv, whole(cfg.style), all(rest));
        put(cv, "/aim/centre/shape", all(own));
    }
    let mut found: Vec<(&str, Vec<Rect>)> = Vec::new();
    for i in items {
        let Some(id) = setting(cfg, i.role) else {
            continue;
        };
        match found.iter_mut().find(|f| f.0 == id) {
            Some(f) => f.1.push(i.bounds()),
            None => found.push((id, vec![i.bounds()])),
        }
    }
    for (id, all) in found {
        put(cv, id, all);
    }
}
