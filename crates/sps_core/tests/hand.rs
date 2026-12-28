//! Targets placed by hand, and sliders: every place and size is exact.

use sps_core::fields::{count, options, set, slide, spot, Field};
use sps_core::hand::{add, panel, remove};
use sps_core::model::*;
use sps_core::scene::*;
use sps_core::sheet::build;
use sps_core::targets::Target;
use sps_core::units::*;

const STYLES: [Style; 5] = [
    Style::SightIn,
    Style::DotDrill,
    Style::LoadDev,
    Style::MultiBull,
    Style::AimGrid,
];

fn custom(c: &mut Config) {
    set(c, "/layout/custom", "true").unwrap();
}

fn put(c: &mut Config, n: usize, part: &str, v: &str) {
    set(c, &format!("/layout/spots/{n}/{part}"), v).unwrap();
}

fn svg(c: &Config) -> Vec<String> {
    build(c, "").pages.iter().map(Scene::to_svg).collect()
}

fn items(c: &Config) -> Vec<Item> {
    let page = build(c, "").pages.remove(0);
    page.groups.into_iter().flat_map(|g| g.items).collect()
}

/// Middle of the grid, which positions are measured from.
fn middle(c: &Config) -> P {
    build(c, "").pages[0].grid_box().unwrap().centre()
}

/// Every style that can, on every paper both ways up, in every unit.
fn everywhere(check: impl Fn(Config, &str) + Sync) {
    std::thread::scope(|s| {
        for style in STYLES {
            let check = &check;
            s.spawn(move || {
                for &size in PaperSize::ALL {
                    for &orientation in Orientation::ALL {
                        for length in ["in", "cm", "mm"] {
                            for angle in ["moa", "mil", "iphy"] {
                                let mut c = Config::with_style(style);
                                c.paper.size = size;
                                c.paper.orientation = orientation;
                                set(&mut c, "/units/length", length).unwrap();
                                set(&mut c, "/units/angle", angle).unwrap();
                                let name =
                                    format!("{style:?} {size:?} {orientation:?} {length} {angle}");
                                check(c, &name);
                            }
                        }
                    }
                }
            });
        }
    });
}

/// The sheet is the same to the last digit when the switch is turned on, and
/// when it is turned off again.
#[test]
fn switching_it_on_moves_nothing() {
    everywhere(|start, name| {
        let mut variants = vec![start.clone()];
        for (id, v) in [
            ("/aim/shape", "ring"),
            ("/layout/numbering", "true"),
            ("/layout/numbering", "false"),
            ("/layout/snap", "false"),
            ("/layout/auto_centre", "false"),
            ("/options/sight/zero", "true"),
            ("/options/dots/order", "each_dot_up"),
            ("/options/bull/pattern", "diamond"),
            ("/options/load/label_side", "above"),
            ("/tile/on", "true"),
        ] {
            let mut c = start.clone();
            set(&mut c, id, v).unwrap();
            if id == "/layout/auto_centre" {
                set(&mut c, "/layout/offset_x", "0.1").unwrap();
                set(&mut c, "/layout/offset_y", "-0.05").unwrap();
            }
            variants.push(c);
        }
        for (i, c) in variants.into_iter().enumerate() {
            let before = svg(&c);
            let mut hand = c.clone();
            custom(&mut hand);
            assert!(hand.by_hand());
            assert_eq!(svg(&hand), before, "{name}, variant {i}");
            set(&mut hand, "/layout/custom", "false").unwrap();
            assert_eq!(hand, c, "{name}, variant {i}");
        }
    });
}

/// A typed place is where the target is, to the nanometre, and a minus number
/// is its exact mirror.
#[test]
fn places_are_exact_and_mirrored() {
    everywhere(|mut c, name| {
        c.layout.numbering = false;
        c.card.on = false;
        custom(&mut c);
        while c.layout.spots.len() > 2 {
            remove(&mut c, 0).unwrap();
        }
        if c.layout.spots.len() < 2 {
            add(&mut c, 0).unwrap();
        }
        for (x, y, nm) in [
            ("1.234 in", "0.567 in", (31_343_600, 14_401_800)),
            ("17 mm", "3.21 mm", (17 * MM, 3_210_000)),
        ] {
            put(&mut c, 0, "x", x);
            put(&mut c, 0, "y", y);
            put(&mut c, 1, "x", &format!("-{x}"));
            put(&mut c, 1, "y", &format!("-{y}"));
            let role = match c.style {
                Style::DotDrill => Role::Dot,
                Style::MultiBull | Style::LoadDev => Role::Ring,
                _ => Role::Aim,
            };
            let mid = middle(&c);
            let mut at: Vec<(Nm, Nm)> = items(&c)
                .iter()
                .filter(|i| i.role == role)
                .map(|i| (i.bounds().centre().x - mid.x, i.bounds().centre().y - mid.y))
                .collect();
            at.dedup();
            assert_eq!(at, [nm, (-nm.0, -nm.1)], "{name} {x}");
        }
    });
}

/// Every shape is exactly as wide and as tall as its own size says, and its
/// outline as thick.
#[test]
fn sizes_and_outlines_are_exact() {
    for style in STYLES {
        let ringed = matches!(style, Style::LoadDev | Style::MultiBull);
        for shape in ["diamond", "dot", "square", "cross", "ring"] {
            for (typed, nm) in [
                ("0.7 in", 17_780_000),
                ("1 in", IN),
                ("13 mm", 13 * MM),
                ("33.3 mm", 33_300_000),
            ] {
                let mut c = Config::with_style(style);
                c.aim.dot = Size::nm(0);
                custom(&mut c);
                put(&mut c, 0, "size", typed);
                put(&mut c, 0, "line", "0.65");
                if !ringed {
                    put(&mut c, 0, "shape", shape);
                }
                assert_eq!(count(&c, style).targets[0].size, nm);
                let role = match style {
                    Style::DotDrill => Role::Dot,
                    _ if ringed => Role::Ring,
                    _ => Role::Aim,
                };
                let all = items(&c);
                let first = all.iter().find(|i| i.role == role).unwrap();
                let b = first.bounds();
                assert_eq!(b.w(), nm, "{style:?} {shape} {typed}");
                let solid = !ringed && shape == "dot";
                assert_eq!(first.weight, if solid { 0 } else { 650 });
                if solid || ringed || shape != "cross" {
                    assert_eq!(b.h(), nm, "{style:?} {shape} {typed}");
                }
            }
        }
    }
}

/// The aim point in the middle is as large as it says, up to where it would
/// touch another, and the ones around it never move.
#[test]
fn the_middle_changes_on_its_own() {
    for style in [Style::SightIn, Style::AimGrid] {
        for extent in ["sheet", "target"] {
            for zero in ["false", "true"] {
                let mut c = Config::with_style(style);
                set(&mut c, "/grid/extent", extent).unwrap();
                set(&mut c, "/options/sight/zero", zero).unwrap();
                // Close enough to need a zeroing dot.
                set(&mut c, "/distance", "25 yd").unwrap();
                set(&mut c, "/aim/size", "0.5 in").unwrap();
                set(&mut c, "/layout/rows", "3").unwrap();
                set(&mut c, "/layout/cols", "3").unwrap();
                let name = format!("{style:?} {extent} {zero}");
                let start = count(&c, style);
                assert_eq!(start.targets.len(), 9, "{name}");
                let middle = start.middle.unwrap();
                assert!(middle.at == 4 && !middle.own, "{name}");
                assert!(middle.most >= start.targets[4].size, "{name}");
                for shape in ["auto", "dot", "square", "cross", "ring", "diamond"] {
                    set(&mut c, "/aim/centre/shape", shape).unwrap();
                    set(&mut c, "/aim/centre/line", "3").unwrap();
                    set(&mut c, "/aim/centre/dot", "0").unwrap();
                    let most = count(&c, style).middle.unwrap().most / 2 * 2;
                    for size in [7 * MM, IN / 2, most] {
                        c.aim.centre.size = Some(Size::nm(size));
                        let now = count(&c, style);
                        assert!(now.short.is_none() && now.middle.unwrap().own, "{name}");
                        for (i, (a, b)) in now.targets.iter().zip(&start.targets).enumerate() {
                            assert!(i == 4 || a == b, "{name}");
                        }
                        let t = &now.targets[4];
                        assert_eq!((t.x, t.y), (start.targets[4].x, start.targets[4].y));
                        let at = |i: &Item| {
                            i.role == Role::Aim && i.bounds().centre() == t_centre(&c, t)
                        };
                        let all = items(&c);
                        let drawn = all.iter().find(|i| at(i)).unwrap().bounds();
                        assert_eq!(drawn.w(), size, "{name} {shape}");
                        // By hand it is still the same sheet.
                        let mut hand = c.clone();
                        custom(&mut hand);
                        assert_eq!(svg(&hand), svg(&c), "{name} {shape}");
                    }
                    // Too large: said so, and drawn like the others.
                    c.aim.centre.size = Some(Size::nm(most + 2));
                    let over = count(&c, style);
                    assert!(over.short.is_some(), "{name} {shape}");
                    assert_eq!(over.targets, start.targets, "{name} {shape}");
                }
            }
        }
    }
    // With an even number nothing is in the middle.
    let mut c = Config::with_style(Style::AimGrid);
    set(&mut c, "/layout/rows", "2").unwrap();
    set(&mut c, "/layout/cols", "2").unwrap();
    assert_eq!(count(&c, c.style).short, None);
    set(&mut c, "/aim/centre/shape", "dot").unwrap();
    assert!(count(&c, c.style).short.is_some());
}

/// Picking a shape always shows it, however large the centre dot was. A dot
/// that fits inside is left alone.
#[test]
fn a_picked_shape_is_never_under_its_dot() {
    for style in [Style::SightIn, Style::AimGrid, Style::DotDrill] {
        for shape in ["diamond", "dot", "square", "cross", "ring"] {
            for (typed, keeps) in [("1 in", false), ("3 in", false), ("0.3 in", true)] {
                let mut start = Config::with_style(style);
                start.options.dots.smallest = Size::nm(IN);
                start.aim.size = Size::nm(IN);
                set(&mut start, "/aim/shape", "none").unwrap();
                set(&mut start, "/aim/dot", typed).unwrap();
                let name = format!("{style:?} {shape} {typed}");
                let usual = Aim::default().dot;

                let mut c = start.clone();
                set(&mut c, "/aim/shape", shape).unwrap();
                let want = if keeps { start.aim.dot } else { usual };
                assert_eq!(c.aim.dot, want, "{name}");

                let mut one = start.clone();
                custom(&mut one);
                put(&mut one, 0, "shape", shape);
                assert_eq!(one.aim.dot, start.aim.dot, "{name}");
                let own = (!keeps).then_some(usual);
                assert_eq!(one.layout.spots[0].dot, own, "{name}");

                if style != Style::DotDrill {
                    let mut middle = start.clone();
                    set(&mut middle, "/aim/centre/shape", shape).unwrap();
                    assert_eq!(middle.aim.dot, start.aim.dot, "{name}");
                    assert_eq!(middle.aim.centre.dot, own, "{name}");
                }
            }
        }
    }
    // On a small shape the dot is smaller too, in the same proportion.
    let mut c = Config::default();
    set(&mut c, "/aim/size", "0.1 in").unwrap();
    set(&mut c, "/aim/shape", "square").unwrap();
    assert_eq!(c.aim.dot, Size::nm(330_200));
}

/// Where a target is on the page.
fn t_centre(c: &Config, t: &Target) -> P {
    let mid = middle(c);
    p(mid.x + t.x, mid.y + t.y)
}

/// Changing one target leaves every other one as it was.
#[test]
fn only_the_picked_target_changes() {
    for style in STYLES {
        let mut c = Config::with_style(style);
        c.layout.numbering = false;
        c.card.on = false;
        custom(&mut c);
        if c.layout.spots.len() < 2 {
            add(&mut c, 0).unwrap();
        }
        let before = count(&c, style).targets;
        for (part, v) in [
            ("x", "0.11"),
            ("y", "0.07"),
            ("size", "0.31"),
            ("line", "3"),
            ("shape", "square"),
            ("dot", "0.05"),
        ] {
            put(&mut c, 1, part, v);
            let after = count(&c, style).targets;
            assert_eq!(after.len(), before.len());
            for (i, (a, b)) in after.iter().zip(&before).enumerate() {
                if i != 1 {
                    assert_eq!(a, b, "{style:?} {part}");
                }
            }
        }
    }
}

/// The rings inside a bull keep their share when it is resized.
#[test]
fn rings_scale_with_their_bull() {
    let mut c = Config::with_style(Style::MultiBull);
    custom(&mut c);
    put(&mut c, 0, "size", "3 in");
    let rings: Vec<Nm> = items(&c)
        .iter()
        .filter(|i| i.role == Role::Ring)
        .take(3)
        .map(|i| i.bounds().w())
        .collect();
    assert_eq!(rings, [3 * IN, 2 * IN, IN]);
}

fn all_sliders(c: &Config) -> Vec<Field> {
    let n = count(c, c.style);
    let own = (0..c.layout.spots.len().min(3)).flat_map(|i| spot(c, &n, i));
    let p = sps_core::fields::panels(c, &n);
    [p.options, p.grid, p.paper, p.sheet, p.card, p.export]
        .into_iter()
        .flatten()
        .chain(own)
        .filter(|f| f.slide.is_some())
        .collect()
}

/// Wherever a slider stops, the setting is on that step exactly, nothing falls
/// off the sheet, and typing what it shows changes nothing that prints.
#[test]
fn sliders_stop_on_exact_steps() {
    std::thread::scope(|s| {
        for &style in Style::ALL {
            s.spawn(move || {
                for unit in ["in", "cm", "mm"] {
                    for angle in ["moa", "mil"] {
                        for hand in [false, true] {
                            let mut c = Config::with_style(style);
                            set(&mut c, "/units/length", unit).unwrap();
                            set(&mut c, "/units/angle", angle).unwrap();
                            c.layout.auto_centre = false;
                            c.options.sight.zero = !hand;
                            // So that every setting there is shows.
                            c.tile.on = hand;
                            c.paper.size = PaperSize::Custom;
                            c.export.format = Format::Png;
                            if angle == "mil" {
                                c.options.load.kind = LadderKind::Seating;
                                c.options.load.unit = ChargeUnit::G;
                                let far = if unit == "in" { "m" } else { "ft" };
                                set(&mut c, "/units/distance", far).unwrap();
                            }
                            if hand && !style.has_spots() {
                                continue;
                            }
                            if hand {
                                custom(&mut c);
                            }
                            check_sliders(&c, &format!("{style:?} {unit} {angle}"));
                        }
                    }
                }
            });
        }
    });
}

fn check_sliders(start: &Config, name: &str) {
    for f in all_sliders(start) {
        let s = f.slide.unwrap();
        assert!(s.min < s.max && (s.min as f64..=s.max as f64).contains(&s.at));
        for to in [
            s.min,
            s.min + 1,
            (s.min + s.max) / 2,
            s.max - 1,
            s.max,
            i64::MIN,
            i64::MAX,
        ] {
            let mut c = start.clone();
            slide(&mut c, &f.id, to).unwrap_or_else(|e| panic!("{name} {}: {e}", f.id));
            let now = all_sliders(&c).into_iter().find(|g| g.id == f.id);
            let now = now.unwrap_or_else(|| panic!("{name} {} lost its slider", f.id));
            let at = now.slide.unwrap().at;
            let want = to.clamp(s.min, s.max) as f64;
            assert!(
                (at - want).abs() < 1e-6,
                "{name} {} at {at}, not {want}",
                f.id
            );
            if f.id.starts_with("/layout/spots/") && !f.id.ends_with("/dot") {
                let n: usize = f.id.split('/').nth(3).unwrap().parse().unwrap();
                let t = &count(&c, c.style).targets[n];
                let line = f.id.ends_with("/line");
                assert!(t.fits || line, "{name} {} left the sheet at {to}", f.id);
            }
            // The same step twice changes nothing.
            let mut again = c.clone();
            slide(&mut again, &f.id, to).unwrap();
            assert_eq!(again, c, "{name} {}", f.id);
        }
    }
}

/// Every number has a slider, except the two that are better typed.
#[test]
fn every_number_has_a_slider() {
    for &style in Style::ALL {
        for seating in [false, true] {
            let mut c = Config::with_style(style);
            c.layout.auto_centre = false;
            c.options.sight.zero = true;
            c.tile.on = true;
            c.paper.size = PaperSize::Custom;
            if seating {
                c.options.load.kind = LadderKind::Seating;
                c.export.format = Format::Png;
            }
            let p = sps_core::fields::panels(&c, &count(&c, style));
            let all = [p.options, p.grid, p.paper, p.sheet, p.card, p.export];
            for f in all.into_iter().flatten() {
                let typed = matches!(&*f.id, "/paper/margin" | "/export/copies");
                let want = f.nudge && !typed;
                assert_eq!(f.slide.is_some(), want, "{style:?} {}", f.id);
            }
        }
    }
}

/// A slider starts from what is on the sheet, also when that is automatic.
#[test]
fn a_count_slider_starts_at_what_is_drawn() {
    let c = Config::with_style(Style::AimGrid);
    let n = count(&c, c.style);
    for (id, drawn) in [("/layout/rows", n.rows), ("/layout/cols", n.cols)] {
        let f = all_sliders(&c).into_iter().find(|f| f.id == id).unwrap();
        assert_eq!((&*f.value, f.slide.unwrap().at), ("Auto", drawn as f64));
        let mut c = c.clone();
        slide(&mut c, id, drawn).unwrap();
        let svg = |c: &Config| build(c, "").pages[0].to_svg();
        assert_eq!(svg(&c), svg(&Config::with_style(Style::AimGrid)));
    }
}

/// With an even sheet, a slider goes exactly as far left as right.
#[test]
fn place_sliders_are_even() {
    everywhere(|mut c, name| {
        custom(&mut c);
        let n = count(&c, c.style);
        for f in spot(&c, &n, 0) {
            if f.id.ends_with("/x") {
                let s = f.slide.unwrap();
                assert_eq!(s.min, -s.max, "{name}");
            }
        }
    });
}

/// With Snap to Grid on, sliders stop on the lines that are drawn.
#[test]
fn snapped_places_are_on_grid_lines() {
    for square in ["1 in", "1 moa", "0.5 mil", "20 mm"] {
        let mut c = Config::with_style(Style::AimGrid);
        set(&mut c, "/grid/square", square).unwrap();
        custom(&mut c);
        let mid = middle(&c);
        let lines: Vec<Nm> = items(&c)
            .iter()
            .filter(|i| i.role.is_grid() && matches!(i.shape, Shape::Line(a, b) if a.x == b.x))
            .map(|i| i.bounds().x0 - mid.x)
            .collect();
        for to in -6..=6 {
            slide(&mut c, "/layout/spots/0/x", to).unwrap();
            let x = c.layout.spots[0].x;
            assert!(lines.contains(&x), "{square}: {x} is not on a line");
        }
    }
}

/// A target that would be cut off is left out whole, and the sheet says which.
#[test]
fn a_target_over_the_edge_is_left_out() {
    for style in STYLES {
        let mut c = Config::with_style(style);
        custom(&mut c);
        if c.layout.spots.len() < 2 {
            add(&mut c, 0).unwrap();
        }
        let whole = count(&c, style).drawn;
        put(&mut c, 1, "x", "-9 in");
        let n = count(&c, style);
        assert_eq!(n.drawn, whole - 1, "{style:?}");
        assert_eq!(n.short.as_deref(), Some("Target 2 doesn't fit there"));
        // Its own place is kept, so more room brings it back.
        set(&mut c, "/paper/size", "a3").unwrap();
        set(&mut c, "/paper/orientation", "landscape").unwrap();
        set(&mut c, "/paper/margin", "0").unwrap();
        put(&mut c, 1, "size", "0.2 in");
        put(&mut c, 1, "x", "-7 in");
        assert!(count(&c, style).targets[1].fits, "{style:?}");
    }
}

#[test]
fn added_targets_never_overlap() {
    everywhere(|mut c, name| {
        custom(&mut c);
        put(&mut c, 0, "size", "0.4 in");
        while c.layout.spots.len() > 1 {
            remove(&mut c, 1).unwrap();
        }
        for _ in 0..12 {
            if add(&mut c, 0).is_err() {
                break;
            }
            let mut all = count(&c, c.style).targets;
            let new = all.pop().unwrap();
            assert!(new.fits, "{name}");
            let clear = |o: &Target| !o.fits || !new.covers.touches(&o.covers);
            assert!(all.iter().all(clear), "{name}");
        }
        assert!(c.layout.spots.len() > 1, "{name}");
    });
}

/// A new sheet has room between its targets, though not on whole squares.
#[test]
fn a_new_sheet_has_room_for_more() {
    for style in [Style::SightIn, Style::AimGrid] {
        let mut c = Config::with_style(style);
        custom(&mut c);
        let n = c.layout.spots.len();
        assert_eq!(add(&mut c, 0), Ok(n), "{style:?}");
    }
}

#[test]
fn a_full_sheet_and_a_last_target_are_refused() {
    let mut c = Config::with_style(Style::AimGrid);
    assert!(add(&mut c, 0).is_err(), "not on yet");
    custom(&mut c);
    let before = c.clone();
    while add(&mut c, 0).is_ok() {}
    assert!(c.layout.spots.len() > before.layout.spots.len());
    while remove(&mut c, 0).is_ok() {}
    assert_eq!(c.layout.spots.len(), 1);
    assert!(add(&mut c, 5).is_err());
    assert!(set(&mut c, "/layout/spots/7/x", "1").is_err());
    assert!(slide(&mut c, "/layout/spots/7/x", 1).is_err());
    assert!(set(&mut c, "/layout/spots/0/shape", "blob").is_err());
}

/// Each target's own grid stays clear of the others and is centred on it.
#[test]
fn own_grids_are_centred_and_apart() {
    for style in [Style::AimGrid, Style::MultiBull] {
        let mut c = Config::with_style(style);
        set(&mut c, "/grid/extent", "target").unwrap();
        custom(&mut c);
        let borders: Vec<Rect> = items(&c)
            .iter()
            .filter(|i| i.role == Role::GridBorder)
            .map(|i| i.bounds())
            .collect();
        let n = count(&c, style);
        let origin = middle_of(&c, &n);
        assert_eq!(borders.len(), n.targets.len(), "{style:?}");
        for (i, (b, t)) in borders.iter().zip(&n.targets).enumerate() {
            assert_eq!(b.centre(), p(origin.x + t.x, origin.y + t.y));
            assert!(borders[i + 1..].iter().all(|o| !o.touches(b)), "{style:?}");
        }
    }
}

/// From where one target is on the page.
fn middle_of(c: &Config, n: &sps_core::targets::Count) -> P {
    let t = &n.targets[0];
    let role = match c.style {
        Style::MultiBull => Role::Ring,
        _ => Role::Aim,
    };
    let all = items(c);
    let at = all.iter().find(|i| i.role == role).unwrap();
    let at = at.bounds().centre();
    p(at.x - t.x, at.y - t.y)
}

/// Saving, opening, and changing angle units and back lose nothing.
#[test]
fn placed_targets_are_saved_whole() {
    let mut c = Config::with_style(Style::AimGrid);
    custom(&mut c);
    put(&mut c, 0, "size", "2 moa");
    put(&mut c, 1, "size", "0.3 mil");
    put(&mut c, 2, "dot", "0.25 moa");
    let text = serde_json::to_string(&c).unwrap();
    let mut back: Config = serde_json::from_str(&text).unwrap();
    back.clean();
    assert_eq!(back, c);
    let start = serde_json::to_value(&c).unwrap();
    for unit in ["mil", "iphy", "moa"] {
        set(&mut c, "/units/angle", unit).unwrap();
    }
    assert_eq!(serde_json::to_value(&c).unwrap(), start);
    set(&mut c, "/style", "steel").unwrap();
    set(&mut c, "/style", "aim_grid").unwrap();
    assert_eq!(
        c.layout.spots[0].size,
        Some(Size::angle(2000, AngleUnit::Moa))
    );
}

/// Only styles made of separate targets offer it, and what it replaces goes.
#[test]
fn it_is_offered_where_it_works() {
    for &style in Style::ALL {
        let mut c = Config::with_style(style);
        let shown = panel(&c, &count(&c, style), 0);
        assert_eq!(shown.is_some(), STYLES.contains(&style), "{style:?}");
        if shown.is_none() {
            assert!(set(&mut c, "/layout/custom", "true").is_err());
            continue;
        }
        custom(&mut c);
        let ids: Vec<String> = options(&c).into_iter().map(|f| f.id).collect();
        for gone in ["/layout/rows", "/layout/spacing_x", "/options/bull/count"] {
            assert!(!ids.iter().any(|i| i == gone), "{style:?} {gone}");
        }
        for f in spot(&c, &count(&c, style), 0) {
            assert!(f.help.ends_with('.') && f.help.len() <= 150, "{}", f.id);
            // Typing back what is shown changes nothing.
            let mut same = c.clone();
            set(&mut same, &f.id, &f.value).unwrap();
            let again = spot(&same, &count(&same, style), 0);
            assert_eq!(again.iter().find(|g| g.id == f.id).unwrap().value, f.value);
            for by in [1, -1, 10, i64::MAX, i64::MIN] {
                let mut c = c.clone();
                sps_core::fields::nudge(&mut c, &f.id, by).unwrap();
                let mut clean = c.clone();
                clean.clean();
                assert_eq!(c, clean, "{}", f.id);
            }
        }
    }
}
