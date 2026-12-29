use core_engine::fields::{count, options, set, slide, spot, Field};
use core_engine::hand::{add, panel, remove};
use core_engine::model::*;
use core_engine::scene::*;
use core_engine::sheet::build;
use core_engine::targets::Target;
use core_engine::units::*;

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

fn middle(c: &Config) -> P {
    build(c, "").pages[0].grid_box().unwrap().centre()
}

#[test]
fn the_middle_keeps_its_settings_when_others_are_removed() {
    for style in [Style::SightIn, Style::AimGrid] {
        for offset in ["0", "0.5 in"] {
            let mut c = Config::with_style(style);
            if offset != "0" {
                set(&mut c, "/layout/auto_centre", "false").unwrap();
                set(&mut c, "/layout/offset_x", offset).unwrap();
            }
            set(&mut c, "/aim/centre/shape", "ring").unwrap();
            set(&mut c, "/aim/centre/size", "1.5 in").unwrap();
            let own = |f: &Field| f.id.starts_with("/aim/centre/");
            let before: Vec<Field> = options(&c).into_iter().filter(own).collect();
            assert_eq!(before.len(), 4);
            custom(&mut c);
            let at = |c: &Config| {
                let n = count(c, style);
                panel(c, &n, 0).unwrap().middle
            };
            let first = at(&c);
            let middle: usize = first[0].id.split('/').nth(3).unwrap().parse().unwrap();
            remove(&mut c, middle + 1).unwrap();
            remove(&mut c, middle - 1).unwrap();
            let after = at(&c);
            for (a, b) in before.iter().zip(&after) {
                let same = (&a.label, &a.value, &a.help) == (&b.label, &b.value, &b.help);
                assert!(same, "{style:?} {offset}: {a:?} {b:?}");
            }
            assert_eq!(after.len(), 4);
            let size = after.iter().find(|f| f.id.ends_with("/size")).unwrap();
            assert!(size.slide.is_some());
            set(&mut c, &size.id, "2 in").unwrap();
            assert_eq!(c.layout.spots[middle - 1].size, Some(Size::nm(2 * IN)));
            assert_eq!(at(&c)[1].value, "2 in");
            remove(&mut c, middle - 1).unwrap();
            assert!(at(&c).is_empty());
        }
    }
}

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

#[test]
fn the_middle_changes_on_its_own() {
    for style in [Style::SightIn, Style::AimGrid] {
        for extent in ["sheet", "target"] {
            for zero in ["false", "true"] {
                let mut c = Config::with_style(style);
                set(&mut c, "/grid/extent", extent).unwrap();
                set(&mut c, "/options/sight/zero", zero).unwrap();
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
                        let at = now.middle.unwrap().at;
                        let t = &now.targets[at];
                        let mut others = now.targets.clone();
                        others.remove(at);
                        let mut clear = start.targets.clone();
                        clear.remove(4);
                        clear.retain(|o| !o.covers.touches(&t.covers));
                        assert_eq!(others, clear, "{name} {shape} {size}");
                        assert_eq!(now.drawn, now.targets.len() as i64, "{name}");
                        assert_eq!((t.x, t.y), (start.targets[4].x, start.targets[4].y));
                        let at = |i: &Item| {
                            i.role == Role::Aim && i.bounds().centre() == t_centre(&c, t)
                        };
                        let all = items(&c);
                        let drawn = all.iter().find(|i| at(i)).unwrap().bounds();
                        assert_eq!(drawn.w(), size, "{name} {shape}");
                        let mut hand = c.clone();
                        custom(&mut hand);
                        assert_eq!(svg(&hand), svg(&c), "{name} {shape}");
                    }
                    c.aim.centre.size = Some(Size::nm(most + 2));
                    let over = count(&c, style);
                    assert!(over.short.is_some(), "{name} {shape}");
                    assert_eq!(over.targets, start.targets, "{name} {shape}");
                }
            }
        }
    }
    let mut c = Config::with_style(Style::AimGrid);
    set(&mut c, "/layout/rows", "2").unwrap();
    set(&mut c, "/layout/cols", "2").unwrap();
    assert_eq!(count(&c, c.style).short, None);
    set(&mut c, "/aim/centre/shape", "dot").unwrap();
    assert!(count(&c, c.style).short.is_some());
}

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
    let mut c = Config::default();
    set(&mut c, "/aim/size", "0.1 in").unwrap();
    set(&mut c, "/aim/shape", "square").unwrap();
    assert_eq!(c.aim.dot, Size::nm(330_200));
}

#[test]
fn placed_targets_fill_a_growing_sheet() {
    let sheets = |c: &mut Config, id: &str, n: i64| {
        let (across, down) = core_engine::page::tile_fits(c);
        let fit = if id == "/tile/width" { across } else { down };
        let size = format!("{} mm", fit.size(n) as f64 / MM as f64);
        set(c, id, &size).unwrap();
    };
    for style in [Style::SightIn, Style::AimGrid, Style::DotDrill] {
        for numbered in ["false", "true"] {
            let mut c = Config::with_style(style);
            set(&mut c, "/layout/numbering", numbered).unwrap();
            set(&mut c, "/tile/on", "true").unwrap();
            sheets(&mut c, "/tile/width", 2);
            sheets(&mut c, "/tile/height", 1);
            custom(&mut c);
            let all = c.layout.spots.len();
            let gone = [all / 2 + 1, all / 2 - 1].map(|n| {
                let s = c.layout.spots[n].clone();
                remove(&mut c, n).unwrap();
                (s.x, s.y)
            });
            let start = c.clone();
            let mut last = c.layout.spots.len();
            for (id, n) in [
                ("/tile/height", 2),
                ("/tile/height", 3),
                ("/tile/width", 3),
                ("/tile/height", 4),
            ] {
                sheets(&mut c, id, n);
                let name = format!("{style:?} {numbered} {id} {n}");
                let spots = &c.layout.spots;
                assert!(spots.len() > last, "{name}: {} of {last}", spots.len());
                last = spots.len();
                let now = count(&c, style);
                assert!(now.short.is_none(), "{name}: {:?}", now.short);
                let has = |x: Nm, y: Nm| spots.iter().any(|s| (s.x, s.y) == (x, y));
                assert!(gone.iter().all(|(x, y)| !has(*x, *y)), "{name}");
                assert!(start.layout.spots.iter().all(|s| has(s.x, s.y)), "{name}");
                let ys: std::collections::BTreeSet<Nm> = spots.iter().map(|s| s.y).collect();
                let ys: Vec<Nm> = ys.into_iter().collect();
                let apart = ys[1] - ys[0];
                assert!(ys.windows(2).all(|w| w[1] - w[0] == apart), "{name}");
                let t = &now.targets[0];
                assert!(ys[0] - t.down.0 < apart, "{name}");
                assert!(t.down.1 - ys[ys.len() - 1] < apart, "{name}");
            }
            sheets(&mut c, "/tile/width", 2);
            sheets(&mut c, "/tile/height", 1);
            assert_eq!(c.layout.spots, start.layout.spots, "{style:?} {numbered}");
        }
    }
}

#[test]
fn a_few_placed_targets_stay_as_they_are() {
    let mut c = Config::default();
    set(&mut c, "/tile/on", "true").unwrap();
    custom(&mut c);
    c.layout.spots.truncate(3);
    let before = c.layout.spots.clone();
    set(&mut c, "/tile/height", "60 in").unwrap();
    assert_eq!(c.layout.spots, before);
}

fn t_centre(c: &Config, t: &Target) -> P {
    let mid = middle(c);
    p(mid.x + t.x, mid.y + t.y)
}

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
    let p = core_engine::fields::panels(c, &n);
    [p.options, p.grid, p.paper, p.sheet, p.card, p.export]
        .into_iter()
        .flatten()
        .chain(own)
        .filter(|f| f.slide.is_some())
        .collect()
}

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
            let mut again = c.clone();
            slide(&mut again, &f.id, to).unwrap();
            assert_eq!(again, c, "{name} {}", f.id);
        }
    }
}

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
            let p = core_engine::fields::panels(&c, &count(&c, style));
            let all = [p.options, p.grid, p.paper, p.sheet, p.card, p.export];
            for f in all.into_iter().flatten() {
                let typed = matches!(&*f.id, "/paper/margin" | "/export/copies");
                let want = f.nudge && !typed;
                assert_eq!(f.slide.is_some(), want, "{style:?} {}", f.id);
            }
        }
    }
}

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

fn middle_of(c: &Config, n: &core_engine::targets::Count) -> P {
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
            let mut same = c.clone();
            set(&mut same, &f.id, &f.value).unwrap();
            let again = spot(&same, &count(&same, style), 0);
            assert_eq!(again.iter().find(|g| g.id == f.id).unwrap().value, f.value);
            for by in [1, -1, 10, i64::MAX, i64::MIN] {
                let mut c = c.clone();
                core_engine::fields::nudge(&mut c, &f.id, by).unwrap();
                let mut clean = c.clone();
                clean.clean();
                assert_eq!(c, clean, "{}", f.id);
            }
        }
    }
}
