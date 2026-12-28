//! Save Ink takes ink away and does nothing else: no shape moves, no edge gets
//! softer and no colour changes.

use resvg::tiny_skia::Pixmap;
use sps_core::ink::{HOLE, RIM};
use sps_core::model::*;
use sps_core::scene::*;
use sps_core::sheet::build;
use sps_core::units::*;

fn both(c: &Config) -> (Vec<Scene>, Vec<Scene>) {
    let mut saving = c.clone();
    saving.export.save_ink = true;
    (build(c, "").pages, build(&saving, "").pages)
}

/// Every style as it starts, and then with everything solid and thick.
fn sheets() -> Vec<(String, Config)> {
    let mut out = Vec::new();
    for &style in Style::ALL {
        let start = Config::with_style(style);
        let mut solid = start.clone();
        solid.aim.filled = true;
        solid.options.steel.filled = true;
        solid.layout.numbering = true;
        solid.options.sight.zero = true;
        solid.aim.size = Size::thou(1500);
        solid.aim.dot = Size::thou(300);
        for (n, shape) in [
            PlateShape::Torso,
            PlateShape::Gong,
            PlateShape::Square,
            PlateShape::Diamond,
        ]
        .into_iter()
        .enumerate()
        {
            let mut c = solid.clone();
            c.options.steel.shape = shape;
            c.options.rack.shape = shape;
            c.aim.shape = [
                AimShape::Diamond,
                AimShape::Ring,
                AimShape::Square,
                AimShape::Cross,
            ][n];
            out.push((format!("{style:?} solid {shape:?}"), c));
        }
        out.push((format!("{style:?}"), start));
    }
    out
}

fn dots(s: &Scene, dpi: u32) -> (usize, Vec<u8>) {
    let map = Pixmap::decode_png(&sps_export::png(s, dpi).unwrap()).unwrap();
    let all = map.pixels().iter().map(|p| p.red()).collect();
    (map.width() as usize, all)
}

/// Runs `check` on every sheet, a few at a time.
fn each(check: impl Fn(&str, Config) + Sync) {
    let all = sheets();
    std::thread::scope(|s| {
        for part in all.chunks(all.len().div_ceil(6)) {
            let check = &check;
            s.spawn(move || part.iter().for_each(|(name, c)| check(name, c.clone())));
        }
    });
}

#[test]
fn nothing_moves_and_no_color_changes() {
    each(|name, mut c| {
        c.ink = "#123456".into();
        c.grid.major_color = "#654321".into();
        for tiled in [false, true] {
            c.tile.on = tiled;
            let (plain, saving) = both(&c);
            assert_eq!(plain.len(), saving.len());
            for (a, b) in plain.iter().zip(&saving) {
                assert_eq!((a.w, a.h, &a.parts), (b.w, b.h, &b.parts), "{name}");
                for (a, b) in a.groups.iter().zip(&b.groups) {
                    assert_eq!((a.dx, a.dy, a.clip), (b.dx, b.dy, b.clip), "{name}");
                    let added = |i: &&Item| i.role == Role::Gap;
                    let kept: Vec<_> = b.items.iter().filter(|i| !added(i)).collect();
                    assert_eq!(kept.len(), a.items.len(), "{name}");
                    for (x, y) in a.items.iter().zip(kept) {
                        assert_eq!(
                            (x.role, x.bounds(), x.weight, &x.stroke, &x.fill, x.dotted),
                            (y.role, y.bounds(), y.weight, &y.stroke, &y.fill, y.dotted),
                            "{name}"
                        );
                    }
                    // What is added is only ever bare paper.
                    for i in b.items.iter().filter(added) {
                        assert!(&*i.stroke == WHITE && i.fill.is_none(), "{name}");
                    }
                }
            }
        }
    });
}

/// Looked at as printed: nothing white gets ink, and every dark dot at an edge
/// is still there.
#[test]
fn every_edge_is_as_it_was() {
    each(|name, mut c| {
        c.grid.style = GridStyle::None;
        let (plain, saving) = both(&c);
        let (wide, a) = dots(&plain[0], 300);
        let (_, b) = dots(&saving[0], 300);
        let mut fewer = 0;
        for n in wide..a.len() - wide {
            assert!(b[n] >= a[n].saturating_sub(2), "{name}: more ink");
            if a[n] >= 128 {
                continue;
            }
            fewer += usize::from(b[n] >= 128);
            let edge = [n - 1, n + 1, n - wide, n + wide];
            if edge.iter().any(|m| a[*m] >= 128) {
                assert!(b[n] < 160, "{name}: an edge is gone at {n}");
            }
        }
        if name.contains("DotDrill") || name.contains("PlateRack solid") {
            assert!(fewer > 1000, "{name}: only {fewer}");
        }
    });
}

#[test]
fn every_style_saves_ink_and_stays_dark() {
    std::thread::scope(|s| {
        for &style in Style::ALL {
            s.spawn(move || {
                let (plain, saving) = both(&Config::with_style(style));
                let ink = |s: &Scene| -> f64 {
                    let all = dots(s, 300).1;
                    all.iter().map(|v| f64::from(255 - v)).sum()
                };
                let left = ink(&saving[0]) / ink(&plain[0]);
                assert!((0.7..0.94).contains(&left), "{style:?} keeps {left}");
            });
        }
    });
}

/// Rows of holes in a solid dot are the same left and right, top and bottom,
/// with its middle solid.
#[test]
fn holes_are_even_on_all_sides() {
    let (_, saving) = both(&Config::with_style(Style::DotDrill));
    let items = &saving[0].groups[0].items;
    let mut dots = 0;
    for (n, i) in items.iter().enumerate() {
        let (Shape::Circle(c, r), None) = (&i.shape, i.dash) else {
            continue;
        };
        let rows: Vec<(Nm, Nm, Nm)> = items[n + 1..]
            .iter()
            .map_while(|i| match (&i.shape, i.dash) {
                (Shape::Line(a, b), Some(_)) => Some((a.x - c.x, b.x - c.x, a.y - c.y)),
                _ => None,
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        dots += 1;
        for &(a, b, y) in &rows {
            assert!(rows.contains(&(-b, -a, y)) && rows.contains(&(a, b, -y)));
            let out = (a.abs().max(b.abs()) as f64).hypot((y.abs() + HOLE / 2) as f64);
            assert!(out + RIM as f64 <= *r as f64 + 1.0, "a hole is in the rim");
        }
    }
    assert!(dots >= 6, "{dots}");
}

/// Dashes of the grid meet wherever two of its lines cross.
#[test]
fn grid_crossings_are_whole() {
    for square in [
        Size::nm(IN),
        Size::nm(CM),
        Size::angle(1000, AngleUnit::Moa),
    ] {
        let mut c = Config::with_style(Style::Blank);
        c.grid.square = square;
        let (_, saving) = both(&c);
        let lines: Vec<_> = saving[0].groups[0]
            .items
            .iter()
            .filter_map(|i| match (&i.shape, i.dash) {
                (Shape::Line(a, b), Some(d)) => Some((*a, *b, d)),
                _ => None,
            })
            .collect();
        assert!(lines.len() > 20);
        for (a, b, d) in &lines {
            for (q, r, _) in &lines {
                let (level, other) = (a.y == b.y, q.y == r.y);
                if level == other {
                    continue;
                }
                let along = if level { q.x - a.x } else { q.y - a.y };
                let at = (along + d.skip).rem_euclid(d.on + d.off);
                // Within a thousandth of an inch of a dash's middle.
                assert!((at - d.on / 2).abs() < IN / 1000, "{at} of {d:?}");
            }
        }
    }
}

/// The largest sheet there is, full of solid plates.
#[test]
fn a_huge_sheet_is_still_a_small_file() {
    let mut c = Config::with_style(Style::PlateRack);
    c.paper.size = PaperSize::Custom;
    (c.paper.width, c.paper.height) = (LARGEST, LARGEST);
    c.options.rack.plate = Size::nm(30 * IN);
    c.distance = 1000 * YD;
    let (_, saving) = both(&c);
    let size = saving[0].to_svg().len();
    assert!(size < 8_000_000, "{size}");
}
