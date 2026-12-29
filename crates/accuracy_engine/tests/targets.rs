use core_engine::model::*;
use core_engine::scene::*;
use core_engine::sheet::{build, Shown};
use core_engine::units::*;
use proptest::prelude::*;
use serde_json::Value;
use std::collections::HashSet;

fn squares() -> Vec<Size> {
    vec![
        Size::nm(IN),
        Size::nm(IN / 2),
        Size::nm(CM),
        Size::nm(35 * MM),
        Size::angle(1000, AngleUnit::Moa),
        Size::angle(200, AngleUnit::Mil),
        Size::angle(500, AngleUnit::Iphy),
    ]
}

fn everywhere(check: impl Fn(&Config, &Scene, &str) + Sync) {
    std::thread::scope(|s| {
        for &style in Style::ALL {
            let check = &check;
            s.spawn(move || {
                for &size in PaperSize::ALL {
                    for &orientation in Orientation::ALL {
                        for length in [LengthUnit::In, LengthUnit::Cm, LengthUnit::Mm] {
                            for angle in [AngleUnit::Moa, AngleUnit::Mil, AngleUnit::Iphy] {
                                for square in squares() {
                                    let mut c = Config::with_style(style);
                                    c.set_angle_unit(angle);
                                    c.units.length = length;
                                    c.paper.size = size;
                                    c.paper.orientation = orientation;
                                    c.grid.square = square;
                                    c.clean();
                                    let name = format!(
                                        "{style:?} {size:?} {orientation:?} {length:?} {angle:?} {square:?}"
                                    );
                                    let sheets = build(&c, "2026-12-22");
                                    assert_eq!(sheets.shown, Shown::Target);
                                    assert_eq!(sheets.pages.len(), 1, "{name}");
                                    check(&c, &sheets.pages[0], &name);
                                }
                            }
                        }
                    }
                }
            });
        }
    });
}

fn margins(c: &Config) -> Rect {
    let ((w, h), m) = (c.paper.dims(), c.paper.margin);
    Rect {
        x0: m,
        y0: m,
        x1: w - m,
        y1: h - m,
    }
}

fn items(s: &Scene) -> impl Iterator<Item = &Item> {
    s.groups.iter().flat_map(|g| &g.items)
}

fn square_lines(s: &Scene, upright: bool) -> Vec<Nm> {
    let mut v: Vec<Nm> = items(s)
        .filter(|i| matches!(i.role, Role::GridSquare | Role::GridMajor))
        .filter_map(|i| match i.shape {
            Shape::Line(a, b) if upright && a.x == b.x => Some(a.x),
            Shape::Line(a, b) if !upright && a.y == b.y => Some(a.y),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

#[test]
fn grids_are_centred_with_exact_squares() {
    everywhere(|c, s, name| {
        let border = s.role(Role::GridBorder)[0].bounds();
        let (w, _) = c.paper.dims();
        assert_eq!(border.x0 + border.x1, w, "{name}");
        assert_eq!((border.x0, border.x1), (margins(c).x0, margins(c).x1));
        let square = c.grid.square.at(c.distance);
        for (upright, lo, hi) in [(true, border.x0, border.x1), (false, border.y0, border.y1)] {
            let v = square_lines(s, upright);
            assert!(v.contains(&((lo + hi) / 2)) && (lo + hi) % 2 == 0, "{name}");
            for q in v.windows(2) {
                assert_eq!(q[1] - q[0], square, "{name}");
            }
            let (first, last) = (v[0] - lo, hi - v[v.len() - 1]);
            assert_eq!(first, last, "{name}");
            assert!(first > 0 && first <= square, "{name}");
        }
    });
}

fn key(i: &Item, mirror: Option<Nm>) -> Option<String> {
    let f = |q: &P| (mirror.map_or(q.x, |w| w - q.x), q.y);
    let mut at = match &i.shape {
        Shape::Line(a, b) => vec![f(a), f(b)],
        Shape::Rect(r) => vec![f(&p(r.x0, r.y0)), f(&p(r.x1, r.y0)), f(&p(r.x0, r.y1))],
        Shape::Circle(c, r) => vec![f(c), (*r, *r)],
        Shape::Poly(v) => v.iter().map(f).collect(),
        Shape::Text { .. } | Shape::Logo(..) => return None,
    };
    if let Shape::Rect(r) = &i.shape {
        at.push(f(&p(r.x1, r.y1)));
    }
    if !matches!(i.shape, Shape::Circle(..)) {
        at.sort();
    }
    Some(format!("{:?} {} {:?} {at:?}", i.role, i.weight, i.fill))
}

fn check_mirror(c: &Config, s: &Scene, name: &str) {
    let (w, _) = c.paper.dims();
    let mirrored = |i: &&Item| match i.role {
        Role::ScaleIn | Role::ScaleMm => false,
        Role::Card => !c.card.on,
        _ => true,
    };
    let all: HashSet<String> = items(s).filter_map(|i| key(i, None)).collect();
    for i in items(s).filter(mirrored) {
        if let Some(twin) = key(i, Some(w)) {
            assert!(
                all.contains(&twin),
                "{name}: no twin for {:?} {:?}",
                i.role,
                i.bounds()
            );
        }
    }
}

#[test]
fn every_shape_has_a_mirror_twin() {
    everywhere(check_mirror);
}

fn inked(i: &Item) -> Vec<Rect> {
    let b = i.bounds();
    if i.role == Role::BoxSide {
        return vec![
            Rect { y1: b.y0, ..b },
            Rect { y0: b.y1, ..b },
            Rect { x1: b.x0, ..b },
            Rect { x0: b.x1, ..b },
        ];
    }
    vec![b]
}

fn check_room(c: &Config, s: &Scene, name: &str) {
    let page = margins(c);
    for i in items(s) {
        let b = i.bounds();
        assert!(
            page.contains(&b),
            "{name}: {:?} {:?} leaves the margins",
            i.role,
            i.bounds()
        );
    }
    let in_card = |i: &Item| i.role == Role::Card && c.card.on;
    let mut text: Vec<(Rect, &str)> = items(s)
        .filter(|i| !in_card(i))
        .filter_map(|i| match &i.shape {
            Shape::Text { text, .. } => Some((i.bounds(), text.as_str())),
            _ => None,
        })
        .collect();
    text.sort_by_key(|t| t.0.y0);
    for (n, (a, s)) in text.iter().enumerate() {
        for (b, t) in text[n + 1..].iter().take_while(|t| t.0.y0 <= a.y1) {
            assert!(!a.touches(b), "{name}: {s:?} {a:?} meets {t:?} {b:?}");
        }
    }
    let labels: Vec<Rect> = items(s)
        .filter(|i| i.role == Role::Label)
        .map(Item::bounds)
        .collect();
    let targets: Vec<(Role, Rect)> = items(s)
        .filter(|i| i.role.is_target())
        .flat_map(|i| inked(i).into_iter().map(|r| (i.role, r)))
        .collect();
    for a in &labels {
        for (role, b) in &targets {
            assert!(!a.touches(b), "{name}: label {a:?} meets {role:?} {b:?}");
        }
    }
    for role in [Role::Ring, Role::Dot, Role::Plate] {
        let all: Vec<Rect> = s.role(role).iter().map(|i| i.bounds()).collect();
        for (n, a) in all.iter().enumerate() {
            for b in all[n + 1..].iter().filter(|b| b.centre() != a.centre()) {
                let (p, q) = (a.centre(), b.centre());
                let apart = ((p.x - q.x) as f64).hypot((p.y - q.y) as f64);
                let round = role == Role::Ring && apart > ((a.w() + b.w()) / 2) as f64;
                assert!(round || !a.touches(b), "{name}: {role:?} {a:?} meets {b:?}");
            }
        }
    }
    let around: Vec<Rect> = items(s)
        .filter(|i| matches!(i.role, Role::Header | Role::ScaleIn | Role::ScaleMm))
        .map(Item::bounds)
        .collect();
    for (role, b) in &targets {
        for a in &around {
            assert!(!a.touches(b), "{name}: {role:?} {b:?} meets {a:?}");
        }
    }
}

#[test]
fn everything_is_inside_the_margins_and_clear() {
    everywhere(check_room);
}

fn scale_bar(s: &Scene, role: Role) -> (Nm, Vec<Nm>) {
    let mut ticks = Vec::new();
    let mut length = 0;
    for i in s.role(role) {
        match i.shape {
            Shape::Line(a, b) if a.y == b.y => length = (b.x - a.x).abs(),
            Shape::Line(a, _) => ticks.push(a.x),
            _ => panic!("only lines"),
        }
    }
    (length, ticks)
}

#[test]
fn scale_bars_are_exact() {
    everywhere(|_, s, name| {
        let (length, ticks) = scale_bar(s, Role::ScaleIn);
        assert_eq!((length, ticks.len()), (IN, 11), "{name}");
        assert!(ticks.windows(2).all(|t| t[1] - t[0] == IN / 10), "{name}");
        let (length, ticks) = scale_bar(s, Role::ScaleMm);
        assert_eq!(length, 25 * MM, "{name}");
        assert_eq!(ticks[ticks.len() - 1] - ticks[0], 25 * MM, "{name}");
        let words: Vec<&str> = items(s)
            .filter_map(|i| match &i.shape {
                Shape::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            words.contains(&"1 IN") && words.contains(&"25 MM"),
            "{name}"
        );
    });
}

fn tall_ticks(s: &Scene) -> Vec<Nm> {
    let aim = s.role(Role::Aim)[0].bounds().centre();
    let mut v: Vec<Nm> = s
        .role(Role::Tick)
        .iter()
        .map(|i| {
            let b = i.bounds();
            assert_eq!((b.y0, b.centre().x), (b.y1, aim.x));
            aim.y - b.y0
        })
        .collect();
    v.sort();
    v
}

#[test]
fn ticks_are_where_the_scope_should_move() {
    for tick in [
        Size::angle(1000, AngleUnit::Moa),
        Size::angle(200, AngleUnit::Mil),
        Size::angle(1000, AngleUnit::Iphy),
        Size::nm(IN / 2),
    ] {
        for yards in [25, 50, 100, 200] {
            for (size, tile) in [
                (PaperSize::Letter, false),
                (PaperSize::A3, false),
                (PaperSize::Letter, true),
            ] {
                let mut c = Config::with_style(Style::TallTarget);
                c.options.tall.tick = tick;
                c.distance = yards * YD;
                c.paper.size = size;
                c.tile.on = tile;
                if tile {
                    c.tile.on = false;
                    c.paper.size = PaperSize::Custom;
                    (c.paper.width, c.paper.height) = (12 * IN, 60 * IN);
                }
                let s = &build(&c, "").pages[0];
                let v = tall_ticks(s);
                assert!(!v.is_empty(), "{tick:?} at {yards}");
                let first = (1..).find(|n| tick.offset(*n, c.distance) == v[0]).unwrap();
                for (n, at) in (first..).zip(&v) {
                    assert_eq!(*at, tick.offset(n, c.distance), "tick {n} of {tick:?}");
                }
            }
        }
    }
}

#[test]
fn ladder_ticks_and_halves_are_exact() {
    for unit in [AngleUnit::Moa, AngleUnit::Mil, AngleUnit::Iphy] {
        let mut c = Config::with_style(Style::Ladder);
        c.set_angle_unit(unit);
        c.options.ladder.halves = false;
        let tick = c.options.ladder.tick;
        for halves in [false, true] {
            c.options.ladder.halves = halves;
            let s = &build(&c, "").pages[0];
            let at = s.role(Role::Aim)[0].bounds().centre();
            let step = if halves {
                tick.with_raw(tick.raw() / 2)
            } else {
                tick
            };
            for i in s.role(Role::Tick) {
                let b = i.bounds();
                let d = if b.w() == 0 { b.x0 - at.x } else { b.y0 - at.y }.abs();
                assert!((1..500).any(|n| step.offset(n, c.distance) == d), "{d}");
            }
        }
    }
}

#[test]
fn the_sight_in_grid_matches_the_design() {
    let mut c = Config::default();
    c.options.sight.fill = false;
    use FieldId::*;
    for id in [Charge, Velocity, Coal, Powder, Bullet] {
        c.card.field_mut(id).unwrap().on = true;
    }
    let s = &build(&c, "").pages[0];
    let b = s.role(Role::GridBorder)[0].bounds();
    assert_eq!((b.x0, b.y0, b.w()), (IN / 2, IN, 15 * IN / 2));
    assert!((b.h() - IN * 693 / 100).abs() < IN / 100, "{}", b.h());
    assert_eq!(
        s.role(Role::Aim)[0].bounds(),
        Rect::around(b.centre(), IN / 2, IN / 2)
    );
    assert_eq!(s.role(Role::CentreCross).len(), 2);
}

#[test]
fn starting_settings_draw_every_target_asked_for() {
    for (style, role, n) in [
        (Style::SightIn, Role::Aim, 18),
        (Style::DotDrill, Role::Dot, 9),
        (Style::LoadDev, Role::Ring, 9),
        (Style::BoxTest, Role::Ring, 5),
        (Style::MultiBull, Role::Ring, 15),
        (Style::AimGrid, Role::Aim, 18),
        (Style::Steel, Role::Plate, 6),
        (Style::PlateRack, Role::Plate, 20),
        (Style::Blank, Role::Aim, 0),
    ] {
        let s = &build(&Config::with_style(style), "").pages[0];
        assert_eq!(s.role(role).len(), n, "{style:?}");
    }
}

#[test]
fn sizes_never_shrink_to_fit() {
    let mut c = Config::with_style(Style::DotDrill);
    (c.layout.rows, c.layout.cols) = (20, 20);
    c.options.dots.smallest = c.options.dots.largest;
    let s = &build(&c, "").pages[0];
    let dots = s.role(Role::Dot);
    assert!(dots.len() > 9 && dots.len() < 400);
    assert!(dots.iter().all(|d| d.bounds().w() == IN));

    let mut c = Config::with_style(Style::BoxTest);
    c.distance = 500 * YD;
    assert!(build(&c, "").pages[0].role(Role::BoxSide).is_empty());

    let c = Config::with_style(Style::Steel);
    let s = &build(&c, "").pages[0];
    let mut h: Vec<Nm> = s.role(Role::Plate).iter().map(|i| i.bounds().h()).collect();
    h.dedup();
    assert_eq!(h, [3 * IN, 3 * IN / 2, IN]);
}

#[test]
fn box_corner_numbers_are_level() {
    for &orientation in Orientation::ALL {
        for &start in Corner::ALL {
            for &turn in Turn::ALL {
                for typed in ["", "Hold for wind"] {
                    let mut c = Config::with_style(Style::BoxTest);
                    c.paper.orientation = orientation;
                    c.options.box_test.start = start;
                    c.options.box_test.turn = turn;
                    c.options.box_test.text_3 = typed.into();
                    let name = format!("{orientation:?} {start:?} {turn:?} {typed:?}");
                    let s = &build(&c, "").pages[0];
                    let mut y: Vec<Nm> = items(s)
                        .filter_map(|i| match &i.shape {
                            Shape::Text { at, text, .. }
                                if ["1", "2", "3", "4"].contains(&text.as_str()) =>
                            {
                                Some(at.y)
                            }
                            _ => None,
                        })
                        .collect();
                    y.sort();
                    assert_eq!(y.len(), 4, "{name}");
                    assert_eq!((y[0], y[2]), (y[1], y[3]), "{name}");
                    assert!(y[1] < y[2], "{name}");
                    check_room(&c, s, &name);
                    check_mirror(&c, s, &name);
                }
            }
        }
    }
}

#[test]
fn set_spacing_is_exact() {
    let mut c = Config::with_style(Style::AimGrid);
    (c.layout.rows, c.layout.cols) = (3, 3);
    c.layout.spacing_x = Some(Size::thou(2_250));
    c.layout.spacing_y = Some(Size::angle(2000, AngleUnit::Moa));
    let s = &build(&c, "").pages[0];
    let mut at: Vec<P> = s
        .role(Role::Aim)
        .iter()
        .map(|i| i.bounds().centre())
        .collect();
    at.dedup();
    assert_eq!(at.len(), 9);
    assert_eq!(at[1].x - at[0].x, IN * 9 / 4);
    assert_eq!(
        at[3].y - at[0].y,
        Size::angle(2000, AngleUnit::Moa).at(c.distance)
    );
}

#[test]
fn ladder_pages_carry_on() {
    let mut c = Config::with_style(Style::LoadDev);
    c.export.ladder_pages = 3;
    let pages = build(&c, "").pages;
    assert_eq!(pages.len(), 3);
    let has = |s: &Scene, t: &str| {
        items(s).any(|i| matches!(&i.shape, Shape::Text { text, .. } if text == t))
    };
    assert!(has(&pages[0], "1: 41.0 GR") && has(&pages[0], "9: 43.4 GR"));
    assert!(has(&pages[1], "10: 43.7 GR") && has(&pages[2], "27: 48.8 GR"));
}

#[test]
fn tiles_line_up() {
    let mut c = Config::with_style(Style::TallTarget);
    c.options.tall.range = 30;
    c.tile.on = true;
    (c.tile.width, c.tile.height) = (15 * IN / 2, 36 * IN);
    let pages = build(&c, "").pages;
    assert_eq!(pages.len(), 4);
    let page = margins(&c);
    let mut seen = HashSet::new();
    let mut before: Option<Nm> = None;
    for s in &pages {
        let g = &s.groups[0];
        assert!(page.contains(&g.clip.unwrap()));
        for i in g.items.iter().filter(|i| i.role == Role::Tick) {
            let b = i.bounds();
            assert_eq!(b.centre().x + g.dx, s.w / 2);
            seen.insert(b.y0);
        }
        let marks: Vec<Nm> = s
            .role(Role::Align)
            .iter()
            .filter(|i| matches!(i.shape, Shape::Circle(..)))
            .map(|i| i.bounds().centre().y - g.dy)
            .collect();
        if let Some(y) = before {
            assert!(marks.contains(&y));
        }
        before = marks.iter().max().copied();
    }
    assert_eq!(seen.len(), 30);
    let (lo, hi) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
    let tick = c.options.tall.tick;
    assert_eq!(
        hi - lo,
        tick.offset(30, c.distance) - tick.offset(1, c.distance)
    );
}

#[test]
fn nothing_sits_between_joined_sheets() {
    use core_engine::fields::{set, slide};
    use core_engine::{page, sheet};
    for style in [Style::SightIn, Style::AimGrid, Style::Blank] {
        for paper in ["letter", "a4", "a3"] {
            for (overlap, margin) in [("0.5 in", "0.5 in"), ("0", "0.25 in"), ("20 mm", "0")] {
                let mut c = Config::with_style(style);
                for (id, v) in [
                    ("/paper/size", paper),
                    ("/paper/margin", margin),
                    ("/tile/overlap", overlap),
                    ("/tile/on", "true"),
                ] {
                    set(&mut c, id, v).unwrap();
                }
                slide(&mut c, "/tile/width", 3).unwrap();
                slide(&mut c, "/tile/height", 2).unwrap();
                let name = format!("{style:?} {paper} {overlap} {margin}");
                assert_eq!(page::tiled(&c), (3, 2), "{name}");
                let (across, down) = page::tile_fits(&c);
                assert!((across.over - c.tile.overlap).abs() <= 2, "{name}");
                assert!((down.over - c.tile.overlap).abs() <= 2, "{name}");
                let pages = build(&c, "").pages;
                let whole = sheet::build_joined(&c, "", 0);
                assert_eq!((pages.len(), whole.joined.len()), (6, 6), "{name}");
                let bars = |s: &Scene| s.role(Role::ScaleIn).len();
                assert!(pages[..3].iter().all(|s| bars(s) == 0), "{name}");
                assert!(bars(&pages[3]) > 0 && bars(&whole.scene) > 0, "{name}");
                for (n, s) in pages.iter().enumerate() {
                    let window = s.groups[0].clip.unwrap();
                    let area = margins(&c);
                    assert_eq!((window.x0, window.x1), (area.x0, area.x1), "{name}");
                    assert_eq!(window.y0, area.y0, "{name}");
                    assert!(area.y1 - window.y1 <= 1, "{name}");
                    let paper = Rect {
                        x0: 0,
                        y0: 0,
                        x1: s.w,
                        y1: s.h,
                    };
                    for i in &s.groups[2].items {
                        assert!(i.bounds().y0 > window.y1, "{name}: {n}");
                        assert!(paper.contains(&i.bounds()), "{name}: {n}");
                    }
                    let grid = s.grid_box().unwrap();
                    assert_eq!((grid.x0, grid.x1), (window.x0, window.x1), "{name}: {n}");
                    if n < 3 {
                        assert_eq!(grid.y1, window.y1, "{name}: {n}");
                    } else {
                        assert_eq!(grid.y0, window.y0, "{name}: {n}");
                    }
                    let (g, w) = (&s.groups[0], &whole.scene.groups[0]);
                    let at = whole.joined[n];
                    assert_eq!(
                        (at.x0 - window.x0, at.y0 - window.y0),
                        (w.dx - g.dx, w.dy - g.dy),
                        "{name}: {n}"
                    );
                }
                let (first, last) = (whole.joined[0], whole.joined[5]);
                let edge = 2 * c.paper.margin;
                assert_eq!((first.x0, first.y0), (edge / 2, edge / 2), "{name}");
                assert!((whole.scene.w - last.x1 - edge / 2).abs() <= 1, "{name}");
                assert!((whole.scene.h - last.y1 - edge / 2).abs() <= 1, "{name}");
                assert!((whole.scene.w - c.tile.width - edge).abs() <= 1, "{name}");
                assert!((whole.scene.h - c.tile.height - edge).abs() <= 1, "{name}");
            }
        }
    }
}

#[test]
fn the_header_keeps_its_margins_at_any_tiled_size() {
    let mut c = Config::default();
    c.tile.on = true;
    for (w, h) in [(29, 73), (29, 77), (40, 50), (31, 22)] {
        (c.tile.width, c.tile.height) = (w * IN / 2, h * IN / 2);
        let page = build(&c, "").pages.remove(0);
        let joined = core_engine::sheet::build_joined(&c, "", 0).scene;
        let m = c.paper.margin;
        for s in [&page, &joined] {
            let g = &s.groups[0];
            let rule = g
                .items
                .iter()
                .find(|i| i.role == Role::Header && matches!(i.shape, Shape::Line(..)));
            let b = rule.unwrap().bounds();
            let at = (b.x0 + g.dx, b.y0 + g.dy);
            assert_eq!(at, (m, m + core_engine::page::HEADER_RULE), "{w} x {h}");
        }
        let g = &joined.groups[0];
        let ends = g.items.iter().map(|i| i.bounds().x1 + g.dx).max().unwrap();
        assert!((joined.w - ends - m).abs() <= IN / 20, "{w} x {h}: {ends}");
        assert!((joined.h - 2 * m - c.tile.height).abs() <= 1, "{w} x {h}");
    }
}

#[test]
fn aim_points_measure_true_across_the_joins() {
    use core_engine::fields::set;
    use core_engine::page::tile_fits;
    for (paper, length) in [("letter", "in"), ("a4", "mm")] {
        for (nx, ny) in [(2, 1), (2, 3), (3, 2), (4, 4)] {
            for (middle, by_hand) in [(2 * IN, false), (5 * IN, false), (5 * IN, true)] {
                let mut c = Config::default();
                for (id, v) in [
                    ("/units/length", length),
                    ("/paper/size", paper),
                    ("/tile/on", "true"),
                ] {
                    set(&mut c, id, v).unwrap();
                }
                let (across, down) = tile_fits(&c);
                (c.tile.width, c.tile.height) = (across.size(nx), down.size(ny));
                c.aim.centre.shape = Some(AimShape::Ring);
                c.aim.centre.size = Some(Size::nm(middle));
                if by_hand {
                    set(&mut c, "/layout/custom", "true").unwrap();
                }
                c.aim.dot = Size::nm(0);
                let name = format!("{paper} {nx} x {ny} {middle} {by_hand}");
                let whole = core_engine::sheet::build_joined(&c, "", 0);
                assert!(
                    whole.count.short.is_none(),
                    "{name}: {:?}",
                    whole.count.short
                );
                let pages = build(&c, "").pages;
                assert_eq!(pages.len() as i64, nx * ny, "{name}");
                let mut aims = HashSet::new();
                let mut lines = HashSet::new();
                for (n, page) in (0..).zip(&pages) {
                    let g = &page.groups[0];
                    let window = g.clip.unwrap();
                    let (dx, dy) = (n % nx * across.step + g.dx, n / nx * down.step + g.dy);
                    let far = p(
                        window.x1 + (nx - 1) * across.step,
                        window.y1 + (ny - 1) * down.step,
                    );
                    for item in &g.items {
                        let b = item.bounds();
                        let at = (b.x0 + dx, b.y0 + dy, b.x1 + dx, b.y1 + dy);
                        if item.role == Role::Aim {
                            aims.insert(at);
                            assert!(at.0 >= window.x0 && at.1 >= window.y0, "{name}");
                            assert!(at.2 <= far.x && at.3 <= far.y, "{name}");
                        }
                        if matches!(item.role, Role::GridSquare | Role::GridMajor) && b.w() == 0 {
                            lines.insert(at.0);
                        }
                    }
                }
                let joined = &whole.scene.groups[0];
                let (dx, dy) = (joined.dx, joined.dy);
                let drawn = joined.items.iter().filter(|i| i.role == Role::Aim);
                let same: HashSet<_> = drawn
                    .map(Item::bounds)
                    .map(|b| (b.x0 + dx, b.y0 + dy, b.x1 + dx, b.y1 + dy))
                    .collect();
                assert_eq!(aims, same, "{name}");
                assert_eq!(aims.len(), whole.count.targets.len(), "{name}");
                let big: Vec<_> = aims.iter().filter(|a| a.2 - a.0 == middle).collect();
                assert!(big.len() == 1 && big[0].3 - big[0].1 == middle, "{name}");
                let centre = (big[0].0 + big[0].2) / 2;
                let apart = whole.count.targets.windows(2).map(|w| w[1].x - w[0].x);
                let pitch = apart.filter(|d| *d > 0).min().unwrap();
                for a in aims.iter().filter(|a| *a != big[0]) {
                    assert_eq!((a.2 - a.0, a.3 - a.1), (IN, IN), "{name}");
                    assert_eq!(((a.0 + a.2) / 2 - centre) % pitch, 0, "{name}");
                }
                let mut lines: Vec<Nm> = lines.into_iter().collect();
                lines.sort_unstable();
                let square = c.grid.square.at(c.distance);
                let inner = &lines[1..lines.len() - 1];
                assert!(inner.windows(2).all(|w| w[1] - w[0] == square), "{name}");
            }
        }
    }
}

#[test]
fn tiled_sizes_stay_on_whole_sheets() {
    use core_engine::fields::{set, slide};
    use core_engine::page::tiled;
    let mut c = Config::default();
    set(&mut c, "/tile/on", "true").unwrap();
    assert_eq!((c.tile.width, c.tile.height), (29 * IN / 2, 39 * IN / 2));
    assert_eq!(tiled(&c), (2, 2));
    for (id, v) in [
        ("/tile/overlap", "0.25 in"),
        ("/paper/orientation", "landscape"),
        ("/paper/margin", "0.3 in"),
        ("/sheet/crop_marks", "true"),
        ("/paper/size", "a4"),
    ] {
        set(&mut c, id, v).unwrap();
        assert_eq!(tiled(&c), (2, 2), "{id}");
        let last = core_engine::sheet::build_joined(&c, "", 0).joined[3];
        let first = core_engine::sheet::build_joined(&c, "", 0).joined[0];
        assert!((last.x1 - first.x0 - c.tile.width).abs() <= 1, "{id}");
        assert!((last.y1 - first.y0 - c.tile.height).abs() <= 1, "{id}");
    }
    for n in 1..=8 {
        slide(&mut c, "/tile/width", n).unwrap();
        assert_eq!(tiled(&c), (n, 2));
    }
    set(&mut c, "/tile/width", "20 in").unwrap();
    set(&mut c, "/tile/overlap", "0.5 in").unwrap();
    assert_eq!(c.tile.width, 20 * IN);
}

#[test]
fn colours_stay_where_they_are_set() {
    let mut c = Config::default();
    assert!(items(&build(&c, "").pages[0]).all(|i| *i.stroke == *"#000000"));
    c.ink = "#112233".into();
    c.grid.minor_color = "#aabbcc".into();
    for i in items(&build(&c, "").pages[0]) {
        let want = match i.role {
            Role::GridMinor => "#aabbcc",
            r if r.is_grid() => "#000000",
            _ => "#112233",
        };
        assert_eq!(&*i.stroke, want, "{:?}", i.role);
    }
}

fn scramble(v: &mut Value, next: &mut dyn FnMut() -> u64) {
    match v {
        Value::Object(o) if o.contains_key("kind") && o.len() <= 3 => {
            let n = next();
            let size = match n % 8 {
                0..=4 => Size::nm((next() % (4 * IN as u64)) as Nm),
                5 => Size::angle((next() % 8000) as i64, AngleUnit::Moa),
                6 => Size::angle((next() % 2000) as i64, AngleUnit::Mil),
                _ => Size::nm(next() as i64),
            };
            *v = serde_json::to_value(size).unwrap();
        }
        Value::Object(o) => o
            .iter_mut()
            .filter(|(k, _)| !matches!(k.as_str(), "stash" | "centre"))
            .for_each(|(_, v)| scramble(v, next)),
        Value::Array(a) => a.iter_mut().for_each(|v| scramble(v, next)),
        _ if !next().is_multiple_of(3) => {}
        Value::Bool(b) => *b = next().is_multiple_of(2),
        Value::Number(n) => {
            let old = n.as_i64().unwrap_or(0);
            *v = match next() % 6 {
                0 => (next() as u32).into(),
                1 => 0.into(),
                2 => (next() % 12).into(),
                _ => (old.unsigned_abs().max(4) / 4 * (next() % 12)).into(),
            };
        }
        Value::Null => {
            *v = serde_json::to_value(Size::nm((next() % (3 * IN as u64)) as Nm)).unwrap()
        }
        _ => {}
    }
}

fn pick<T: Copy>(all: &[T], n: u64) -> T {
    all[(n % all.len() as u64) as usize]
}

fn random(seed: u64) -> Config {
    let mut x = seed | 1;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x >> 8
    };
    let mut v = serde_json::to_value(Config::with_style(pick(Style::ALL, next()))).unwrap();
    scramble(&mut v, &mut next);
    let mut c: Config = serde_json::from_value(v).unwrap();
    c.paper.size = pick(PaperSize::ALL, next());
    c.paper.orientation = pick(Orientation::ALL, next());
    c.grid.style = pick(GridStyle::ALL, next());
    c.grid.extent = pick(GridExtent::ALL, next());
    c.grid.edge = pick(GridEdge::ALL, next());
    c.aim.shape = pick(AimShape::ALL, next());
    let o = &mut c.options;
    o.dots.order = pick(DotOrder::ALL, next());
    o.dots.number_side = pick(LabelSide::ALL, next());
    o.load.label_side = pick(LabelSide::ALL, next());
    o.load.kind = pick(LadderKind::ALL, next());
    o.box_test.start = pick(Corner::ALL, next());
    o.box_test.turn = pick(Turn::ALL, next());
    o.bull.pattern = pick(Pattern::ALL, next());
    o.steel.shape = pick(PlateShape::ALL, next());
    o.rack.shape = pick(PlateShape::ALL, next());
    c.export.ladder_pages = c.export.ladder_pages.min(3);
    let (n, own) = (next(), &mut c.aim.centre);
    own.shape = (n % 4 == 1).then(|| pick(AimShape::ALL, next()));
    own.size = (n % 8 >= 5).then(|| Size::nm((next() % (3 * IN as u64)) as Nm));
    own.line = (n % 16 >= 11).then(|| (next() % 9_000) as u32);
    own.dot = (n % 32 >= 21).then(|| Size::nm((next() % IN as u64) as Nm));
    c.clean();
    c
}

#[test]
fn the_last_target_on_the_sheet_has_all_its_room() {
    let mut c = Config::with_style(Style::DotDrill);
    c.paper.orientation = Orientation::Landscape;
    c.grid.extent = GridExtent::Target;
    c.options.dots.largest = Size::nm(3 * IN);
    c.options.dots.smallest = Size::nm(3 * IN);
    (c.layout.rows, c.layout.cols) = (1, 2);
    c.layout.auto_centre = false;
    c.layout.offset_x = 3 * IN;
    let mut own = c.clone();
    core_engine::fields::set(&mut own, "/layout/custom", "true").unwrap();
    assert_eq!(own.layout.spots.len(), 1);
    let svg = |c: &Config| build(c, "").pages[0].to_svg();
    assert_eq!(svg(&own), svg(&c));
}

#[test]
fn own_grids_keep_their_size_by_hand() {
    for fill in [false, true] {
        for middle in [IN / 4, IN * 3 / 2, 2 * IN] {
            for size in [IN / 2, IN, 3 * IN] {
                for paper in PaperSize::ALL {
                    let mut c = Config::with_style(Style::SightIn);
                    c.paper.size = *paper;
                    c.grid.extent = GridExtent::Target;
                    c.options.sight.fill = fill;
                    c.aim.size = Size::nm(size);
                    c.aim.centre.size = Some(Size::nm(middle));
                    let mut own = c.clone();
                    core_engine::fields::set(&mut own, "/layout/custom", "true").unwrap();
                    let svg = |c: &Config| build(c, "").pages[0].to_svg();
                    assert!(svg(&own) == svg(&c), "{fill} {middle} {size} {paper:?}");
                }
            }
        }
    }
}

#[test]
fn scale_bars_stay_inside_narrow_margins() {
    for width in 0..40 {
        let mut c = Config::with_style(Style::Blank);
        c.paper.size = PaperSize::Custom;
        (c.paper.width, c.paper.height) = (3 * IN + width * MM / 2, 8 * IN);
        c.paper.margin = 3 * IN / 4;
        for edge in GridEdge::ALL {
            c.grid.edge = *edge;
            check_room(&c, &build(&c, "").pages[0], &format!("{width} {edge:?}"));
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 400,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn random_settings_still_make_a_good_sheet(seed in any::<u64>()) {
        check_random(seed);
    }

    #[test]
    fn random_sheets_can_be_placed_by_hand(seed in any::<u64>()) {
        check_random_by_hand(seed);
    }
}

fn check_random_by_hand(seed: u64) {
    let start = random(seed);
    let svg = |c: &Config| -> Vec<String> {
        build(c, "2026-12-22")
            .pages
            .iter()
            .map(Scene::to_svg)
            .collect()
    };
    let name = format!("{seed} {:?}", start.style);
    let mut c = start.clone();
    if core_engine::fields::set(&mut c, "/layout/custom", "true").is_err() {
        assert_eq!(c, start, "{name}");
        return;
    }
    let (mut now, mut before) = (svg(&c), svg(&start));
    if c.style == Style::LoadDev {
        now.truncate(1);
        before.truncate(1);
    }
    let short = core_engine::fields::count(&start, start.style).short;
    if short.as_deref() != Some("The zeroing dot doesn't fit") {
        assert_eq!(now, before, "{name}");
    }
    let mut x = seed | 1;
    for _ in 0..12 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let n = (x >> 8) as usize % c.layout.spots.len();
        let count = core_engine::fields::count(&c, c.style);
        let own = core_engine::fields::spot(&c, &count, n);
        let f = &own[(x >> 24) as usize % own.len()];
        if let Some(s) = f.slide {
            let to = s.min + ((x >> 32) as i64) % (s.max - s.min + 1);
            core_engine::fields::slide(&mut c, &f.id, to).unwrap();
        }
    }
    let area = |p: &Scene| {
        let m = c.paper.margin;
        Rect {
            x0: m,
            y0: m,
            x1: p.w - m,
            y1: p.h - m,
        }
    };
    for p in build(&c, "2026-12-22").pages {
        if c.tile.on {
            continue;
        }
        let a = area(&p);
        for i in p.role(target_role(c.style)) {
            let b = i.bounds();
            let inside = b.x0 >= a.x0 && b.y0 >= a.y0 && b.x1 <= a.x1 && b.y1 <= a.y1;
            assert!(inside, "{name}: {b:?} outside {a:?}");
        }
    }
}

fn check_random(seed: u64) {
    let c = random(seed);
    let pages = build(&c, "2026-12-22").pages;
    assert!(!pages.is_empty());
    for s in &pages {
        assert!(s.to_svg().ends_with("</svg>"));
        if c.tile.on {
            continue;
        }
        let name = format!("{seed} {:?}", c.style);
        check_room(&c, s, &name);
        let each_dot = c.style == Style::DotDrill
            && matches!(
                c.options.dots.order,
                DotOrder::EachDot | DotOrder::EachDotUp
            );
        if c.layout.auto_centre && !each_dot {
            check_mirror(&c, s, &name);
        }
    }
}

fn on_paper(style: Style, w: Nm, h: Nm) -> Config {
    let mut c = Config::with_style(style);
    c.paper.size = PaperSize::Custom;
    (c.paper.width, c.paper.height) = (w, h);
    c.clean();
    c
}

fn target_role(style: Style) -> Role {
    match style {
        Style::DotDrill => Role::Dot,
        Style::LoadDev | Style::MultiBull => Role::Ring,
        Style::Steel | Style::PlateRack => Role::Plate,
        Style::Blank => Role::GridBorder,
        _ => Role::Aim,
    }
}

fn centres(s: &Scene, style: Style) -> Vec<P> {
    let all = s.role(target_role(style));
    let mut at: Vec<P> = all.iter().map(|i| i.bounds().centre()).collect();
    at.sort_by_key(|c| (c.y, c.x));
    at.dedup();
    at
}

fn rows_and_columns(at: &[P]) -> (Vec<Nm>, Vec<Nm>) {
    let sorted = |f: fn(&P) -> Nm| {
        let mut v: Vec<Nm> = at.iter().map(f).collect();
        v.sort();
        v.dedup();
        v
    };
    (sorted(|c| c.y), sorted(|c| c.x))
}

fn widest_gap(v: &[Nm]) -> Nm {
    v.windows(2).map(|q| q[1] - q[0]).max().unwrap_or(0)
}

const PAPERS: [(Nm, Nm); 12] = [
    (3 * IN, 3 * IN),
    (4 * IN, 6 * IN),
    (8 * IN, 60 * IN),
    (60 * IN, 8 * IN),
    (60 * IN, 60 * IN),
    (17 * IN / 2, 11 * IN),
    (11 * IN, 17 * IN / 2),
    (14 * IN, 17 * IN / 2),
    (210 * MM, 297 * MM),
    (420 * MM, 297 * MM),
    (11 * IN, 17 * IN),
    (24 * IN, 36 * IN),
];

#[test]
fn letter_keeps_its_counts() {
    for (style, rows, cols, n) in [
        (Style::DotDrill, 3, 3, 9),
        (Style::LoadDev, 3, 3, 9),
        (Style::AimGrid, 3, 3, 9),
        (Style::MultiBull, 3, 3, 5),
    ] {
        let c = Config::with_style(style);
        assert_eq!(
            (c.layout.rows, c.layout.cols, c.options.bull.count),
            (0, 0, 0)
        );
        let sheets = build(&c, "");
        let at = centres(&sheets.pages[0], style);
        let (ys, xs) = rows_and_columns(&at);
        assert_eq!((ys.len(), xs.len(), at.len()), (rows, cols, n), "{style:?}");
        assert_eq!(sheets.count.drawn, n as i64);
        assert_eq!(sheets.count.short, None);
    }
}

#[test]
fn odd_papers_are_even_clear_and_inside_the_margins() {
    std::thread::scope(|threads| {
        for &style in Style::ALL {
            threads.spawn(move || {
                for (w, h) in PAPERS {
                    let c = on_paper(style, w, h);
                    let name = format!("{style:?} on {w} x {h}");
                    let s = &build(&c, "").pages[0];
                    check_room(&c, s, &name);
                    check_mirror(&c, s, &name);
                    let of_rows = [
                        Style::SightIn,
                        Style::DotDrill,
                        Style::LoadDev,
                        Style::AimGrid,
                        Style::MultiBull,
                    ];
                    if !of_rows.contains(&style) {
                        continue;
                    }
                    let at = centres(s, style);
                    let (ys, xs) = rows_and_columns(&at);
                    let grid = s.role(Role::GridBorder)[0].bounds();
                    for (v, lo, hi) in [(&ys, grid.y0, grid.y1), (&xs, grid.x0, grid.x1)] {
                        if let (Some(a), Some(b)) = (v.first(), v.last()) {
                            assert!((a - lo - (hi - b)).abs() <= 1, "{name} is off centre");
                        }
                        assert!(
                            v.windows(3)
                                .all(|q| (q[1] - q[0] - (q[2] - q[1])).abs() <= 1),
                            "{name}: {v:?} is uneven"
                        );
                    }
                }
            });
        }
    });
}

#[test]
fn sizes_are_the_same_on_every_paper() {
    for &style in Style::ALL {
        let sizes = |w, h| -> HashSet<(Nm, Nm)> {
            let s = &build(&on_paper(style, w, h), "").pages[0];
            let all = [Role::Aim, Role::Dot, Role::Ring, Role::Plate, Role::BoxSide];
            let of = |r| {
                s.role(r)
                    .into_iter()
                    .map(|i| (i.bounds().w(), i.bounds().h()))
            };
            all.into_iter().flat_map(of).collect()
        };
        let letter = sizes(17 * IN / 2, 11 * IN);
        for (w, h) in PAPERS {
            let here = sizes(w, h);
            if style == Style::DotDrill {
                let mut all: Vec<Nm> = here.iter().map(|s| s.0).collect();
                all.sort();
                if all.len() > 1 {
                    assert_eq!((all[0], all[all.len() - 1]), (IN / 2, IN), "{w} x {h}");
                    let steps: Vec<Nm> = all.windows(2).map(|q| q[1] - q[0]).collect();
                    assert!(steps.iter().all(|s| (s - steps[0]).abs() <= 4), "{steps:?}");
                    assert!(steps[0] >= IN / 16, "steps too small to see: {steps:?}");
                } else {
                    assert!(all.iter().all(|s| *s == IN));
                }
            } else {
                assert!(here.is_subset(&letter), "{style:?} {w} x {h}: {here:?}");
            }
        }
    }
}

#[test]
fn tall_paper_has_no_wide_gaps() {
    let rows = |w, h| {
        let s = build(&on_paper(Style::DotDrill, w, h), "");
        rows_and_columns(&centres(&s.pages[0], Style::DotDrill)).0
    };
    let letter = widest_gap(&rows(17 * IN / 2, 11 * IN));
    let tall = rows(8 * IN, 60 * IN);
    assert!(tall.len() >= 18, "only {} rows", tall.len());
    assert!(
        widest_gap(&tall) <= letter,
        "{} > {letter}",
        widest_gap(&tall)
    );
    let s = build(&on_paper(Style::DotDrill, 8 * IN, 60 * IN), "");
    let grid = s.pages[0].role(Role::GridBorder)[0].bounds();
    assert!(tall[0] - grid.y0 <= letter);
}

#[test]
fn automatic_targets_are_on_grid_lines() {
    for style in [Style::DotDrill, Style::LoadDev, Style::AimGrid] {
        for (w, h) in PAPERS {
            let s = &build(&on_paper(style, w, h), "").pages[0];
            let (xs, ys) = (square_lines(s, true), square_lines(s, false));
            for c in centres(s, style) {
                let on = xs.contains(&c.x) && ys.contains(&c.y);
                assert!(on, "{style:?} {w} x {h}: {c:?} is between lines");
            }
        }
    }
}

#[test]
fn bulls_are_centred_on_the_sheet() {
    for size in [PaperSize::Letter, PaperSize::Legal] {
        for count in [0, 5] {
            let mut c = Config::with_style(Style::MultiBull);
            c.paper.size = size;
            c.paper.orientation = Orientation::Landscape;
            c.options.bull.count = count;
            let s = &build(&c, "").pages[0];
            let (ys, _) = rows_and_columns(&centres(s, Style::MultiBull));
            let mid = s.role(Role::GridBorder)[0].bounds().centre().y;
            assert_eq!(ys.len(), 3, "{size:?}");
            assert_eq!(ys[1], mid, "{size:?}");
            assert_eq!(ys[1] - ys[0], ys[2] - ys[1], "{size:?}");
            let widest = s.role(Role::Ring).iter().map(|i| i.bounds().w()).max();
            assert_eq!(widest, Some(3 * IN / 2));
        }
    }
}

fn how_many(c: &Config) -> i64 {
    build(c, "").count.drawn
}

#[test]
fn counts_follow_every_change_of_space() {
    for style in [Style::DotDrill, Style::AimGrid, Style::MultiBull] {
        let start = on_paper(style, 20 * IN, 24 * IN);
        let n = how_many(&start);
        type Change = fn(&mut Config);
        let more: [(&str, Change); 5] = [
            ("paper", |c| c.paper.height = 36 * IN),
            ("no card", |c| {
                c.card.on = false;
                c.paper.height += 3 * IN;
            }),
            ("margins", |c| {
                c.paper.margin = 0;
                c.paper.width += 4 * IN;
            }),
            ("tiled", |c| {
                c.tile.on = true;
                (c.tile.width, c.tile.height) = (40 * IN, 40 * IN);
            }),
            ("closer", |c| {
                c.layout.spacing_x = Some(Size::nm(IN * 17 / 10));
                c.layout.spacing_y = Some(Size::nm(IN * 19 / 10));
            }),
        ];
        for (name, change) in more {
            let mut c = start.clone();
            change(&mut c);
            c.clean();
            assert!(
                how_many(&c) > n,
                "{style:?} {name}: {} <= {n}",
                how_many(&c)
            );
        }
        let mut c = start.clone();
        c.options.dots.largest = Size::nm(3 * IN);
        c.options.bull.outer = Size::nm(4 * IN);
        c.aim.size = match style {
            Style::AimGrid => Size::nm(3 * IN),
            _ => c.aim.size,
        };
        assert!(how_many(&c) < n, "{style:?} with larger targets");
    }
}

#[test]
fn a_tiled_sheet_has_no_wide_edges() {
    let mut c = Config::with_style(Style::DotDrill);
    c.tile.on = true;
    (c.tile.width, c.tile.height) = (120 * IN, 120 * IN);
    assert!(how_many(&c) > 55 * 55);
}

#[test]
fn typed_counts_are_kept_or_explained() {
    let short = |style, change: fn(&mut Config)| {
        let mut c = on_paper(style, 17 * IN / 2, 11 * IN);
        change(&mut c);
        c.clean();
        let s = build(&c, "");
        let drawn = match style {
            Style::LoadDev | Style::DotDrill | Style::MultiBull => {
                centres(&s.pages[0], style).len() as i64
            }
            _ => s.count.drawn,
        };
        assert_eq!(s.count.drawn, drawn);
        (drawn, s.count.short)
    };
    let (n, said) = short(Style::DotDrill, |c| (c.layout.rows, c.layout.cols) = (2, 4));
    assert_eq!((n, said), (8, None));
    let (n, said) = short(Style::MultiBull, |c| {
        c.options.bull.count = 5;
        c.options.bull.outer = Size::nm(3 * IN);
    });
    assert_eq!(said, Some(format!("{n} of 5 bulls fit")));
    assert!((1..5).contains(&n));
    for pattern in [Pattern::X, Pattern::Diamond, Pattern::Row] {
        let mut c = on_paper(Style::MultiBull, 8 * IN, 60 * IN);
        c.options.bull.pattern = pattern;
        for typed in 1..60 {
            c.options.bull.count = typed;
            let s = build(&c, "");
            let n = centres(&s.pages[0], Style::MultiBull).len() as i64;
            assert!(
                n <= typed && n >= (typed * 3 / 5).min(38),
                "{pattern:?} {n} of {typed}"
            );
            let said = (n < typed).then(|| format!("{n} of {typed} bulls fit"));
            assert_eq!(s.count.short, said, "{pattern:?}");
            check_room(&c, &s.pages[0], "typed bulls");
            check_mirror(&c, &s.pages[0], "typed bulls");
        }
    }
    let (n, said) = short(Style::DotDrill, |c| {
        (c.layout.rows, c.layout.cols) = (20, 3)
    });
    assert_eq!(said, Some(format!("{n} of 60 dots fit")));
    let (_, said) = short(Style::Steel, |c| c.options.steel.sims = 8);
    assert!(said.unwrap().ends_with("of 8 distances fit"));
    let (_, said) = short(Style::BoxTest, |c| c.distance = 500 * YD);
    assert_eq!(said.as_deref(), Some("No boxes fit"));
}

#[test]
fn many_rows_repeat_the_dot_sizes_in_groups() {
    let s = &build(&on_paper(Style::DotDrill, 8 * IN, 60 * IN), "").pages[0];
    let mut dots: Vec<Rect> = s.role(Role::Dot).iter().map(|i| i.bounds()).collect();
    dots.sort_by_key(|b| (b.centre().y, b.x0));
    let rows: Vec<Nm> = dots.chunks(3).map(|r| r[0].w()).collect();
    assert_eq!(rows[0], IN);
    let starts = rows.iter().filter(|w| **w == IN).count();
    let ends = rows.iter().filter(|w| **w == IN / 2).count();
    assert!(starts > 1 && starts == ends, "{rows:?}");
    for q in rows.windows(2) {
        assert!(q[1] < q[0] || (q[0], q[1]) == (IN / 2, IN), "{rows:?}");
    }
}

#[test]
fn steel_repeats_whole_sets() {
    for style in [Style::Steel, Style::PlateRack] {
        let mut c = on_paper(style, 24 * IN, 60 * IN);
        c.clean();
        let s = &build(&c, "").pages[0];
        let mut said: Vec<&str> = items(s)
            .filter(|i| i.role == Role::Label)
            .filter_map(|i| match &i.shape {
                Shape::Text { text, .. } if text.ends_with(" YD") => Some(text.as_str()),
                _ => None,
            })
            .collect();
        let set: &[&str] = match style {
            Style::Steel => &["100 YD", "200 YD", "300 YD"],
            _ => &["600 YD", "800 YD", "1000 YD", "1200 YD"],
        };
        assert!(said.len() > set.len(), "{style:?} is not repeated");
        assert!(said.chunks(set.len()).all(|c| c == set), "{said:?}");
        said.sort();
        said.dedup();
        assert_eq!(said.len(), set.len());
    }
}

#[test]
fn ladders_carry_on_through_every_bull() {
    let mut c = on_paper(Style::LoadDev, 24 * IN, 36 * IN);
    (c.layout.rows, c.layout.cols) = (13, 9);
    let sheets = build(&c, "");
    let n = sheets.count.drawn;
    let words: HashSet<&str> = items(&sheets.pages[0])
        .filter_map(|i| match &i.shape {
            Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(n > 100);
    for i in 0..n {
        let charge = 41.0 + 0.3 * i as f64;
        let load = format!("{}: {charge:.1} GR", i + 1);
        assert!(words.contains(load.as_str()), "{load}");
        let shots = format!("SHOT {}, {}, {}", i + 1, n + i + 1, 2 * n + i + 1);
        assert!(words.contains(shots.as_str()), "{shots}");
    }
}

#[test]
fn a_sight_in_grid_is_filled_about_its_centre() {
    for (w, h) in PAPERS.into_iter().filter(|(w, h)| *w.min(h) >= 4 * IN) {
        let mut c = on_paper(Style::SightIn, w, h);
        for fill in [true, false] {
            c.options.sight.fill = fill;
            let sheets = build(&c, "");
            let s = &sheets.pages[0];
            let mid = s.role(Role::GridBorder)[0].bounds().centre();
            let at = centres(s, Style::SightIn);
            assert!(at.contains(&mid), "{w} x {h}");
            let on_line = |a: Nm, b: Nm| (a - b) % (IN / 5) == 0;
            let on = at
                .iter()
                .all(|c| on_line(c.x, mid.x) && on_line(c.y, mid.y));
            assert!(on, "{w} x {h}: {at:?}");
            if !fill {
                assert_eq!(sheets.count.drawn, 1);
            } else if w.min(h) >= 8 * IN {
                assert!(sheets.count.drawn >= 9, "{w} x {h}: {}", sheets.count.drawn);
            }
            let wide = s.role(Role::Aim).iter().map(|i| i.bounds().w()).max();
            assert_eq!(wide, Some(IN), "{w} x {h}");
        }
    }
    let mut c = Config::with_style(Style::SightIn);
    assert_eq!(how_many(&c), 9);
    (c.layout.rows, c.layout.cols) = (2, 2);
    assert_eq!(how_many(&c), 4);
}

#[test]
fn larger_paper_never_adds_loads() {
    let big = [(8 * IN, 60 * IN), (60 * IN, 8 * IN), (60 * IN, 60 * IN)];
    for (w, h) in PAPERS.into_iter().chain(big) {
        let mut c = on_paper(Style::LoadDev, w, h);
        assert!(how_many(&c) <= 9, "{w} x {h}: {}", how_many(&c));
        c.tile.on = true;
        (c.tile.width, c.tile.height) = (40 * IN, 40 * IN);
        assert!(how_many(&c) <= 9, "{w} x {h} tiled: {}", how_many(&c));
    }
    let mut c = on_paper(Style::LoadDev, 8 * IN, 60 * IN);
    assert_eq!(how_many(&c), 9);
    c.layout.rows = 20;
    assert_eq!(how_many(&c), 60);
    (c.layout.rows, c.layout.cols) = (0, 2);
    assert_eq!(how_many(&c), 8);
}

#[test]
fn rulers_use_the_whole_sheet() {
    for (w, h) in PAPERS.into_iter().filter(|(w, h)| *w.min(h) >= 8 * IN) {
        let c = on_paper(Style::TallTarget, w, h);
        let s = &build(&c, "").pages[0];
        let grid = s.role(Role::GridBorder)[0].bounds();
        let tick = c.options.tall.tick.at(c.distance);
        let aim = s.role(Role::Aim)[0].bounds();
        let top = grid.y0 + tick + IN / 5;
        let highest = s.role(Role::Tick).iter().map(|i| i.bounds().y0).min();
        assert!(highest.unwrap() <= top, "{w} x {h}");
        assert!(grid.y1 - aim.y1 <= IN + IN / 5, "{w} x {h}");

        let c = on_paper(Style::Ladder, w, h);
        let s = &build(&c, "").pages[0];
        let grid = s.role(Role::GridBorder)[0].bounds();
        let lines = s.role(Role::TrackLine);
        let ruler = lines
            .iter()
            .map(|i| i.bounds())
            .reduce(Rect::union)
            .unwrap();
        for free in [ruler.x0 - grid.x0, ruler.y0 - grid.y0] {
            assert!((0..=tick + IN / 5).contains(&free), "{w} x {h}: {free}");
        }
    }
}

#[test]
fn the_largest_paper_draws_in_time() {
    let most = if cfg!(debug_assertions) { 400.0 } else { 16.0 };
    for &style in Style::ALL {
        let c = on_paper(style, 60 * IN, 60 * IN);
        let best = (0..if cfg!(debug_assertions) { 3 } else { 30 })
            .map(|_| {
                let start = std::time::Instant::now();
                assert!(!build(&c, "").pages[0].to_svg().is_empty());
                start.elapsed().as_secs_f64() * 1000.0
            })
            .fold(f64::MAX, f64::min);
        assert!(best < most, "{style:?} took {best:.1} ms");
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 400,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_larger_sheet_never_has_fewer(
        style in prop::sample::select(Style::ALL),
        (w, h) in (30i64..600, 30i64..600),
        (dw, dh) in (0i64..150, 0i64..150),
        square in prop::sample::select(squares()),
        card in any::<bool>(),
        numbering in any::<bool>(),
        pattern in prop::sample::select(Pattern::ALL),
    ) {
        let count = |w: i64, h: i64| {
            let mut c = on_paper(style, w * IN / 10, h * IN / 10);
            c.grid.square = square;
            c.card.on = card;
            c.layout.numbering = numbering;
            c.options.bull.pattern = pattern;
            c.clean();
            how_many(&c)
        };
        let (small, large) = (count(w, h), count(w + dw, h + dh));
        prop_assert!(large >= small, "{style:?} {w} x {h}: {small}, {large} on +{dw} +{dh}");
    }
}

#[test]
fn sight_in_aim_points_are_spread_out() {
    let apart = |c: &Config| {
        let (ys, xs) = rows_and_columns(&centres(&build(c, "").pages[0], Style::SightIn));
        (xs[1] - xs[0], ys[1] - ys[0])
    };
    let mut c = Config::with_style(Style::SightIn);
    assert_eq!(apart(&c), (3 * IN, 3 * IN));
    c.card.on = false;
    assert_eq!(apart(&c), (3 * IN, 3 * IN));
    core_engine::fields::nudge(&mut c, "/layout/spacing_x", -1).unwrap();
    let (x, y) = apart(&c);
    assert!((2 * IN..3 * IN).contains(&x) && y == 3 * IN, "{x} {y}");
    core_engine::fields::set(&mut c, "/layout/spacing_x", "5 in").unwrap();
    assert_eq!(apart(&c), (5 * IN, 3 * IN));
    assert_eq!(how_many(&c), 6);
    for style in [Style::SightIn, Style::AimGrid] {
        let mut c = Config::with_style(style);
        let shown: Vec<_> = core_engine::fields::options(&c)
            .into_iter()
            .filter(|f| !f.more)
            .map(|f| f.label)
            .collect();
        let want = ["Rows", "Columns", "Spacing Across", "Spacing Down"];
        assert_eq!(shown[2..6], want, "{style:?}");
        for (id, v) in [
            ("/layout/rows", "2"),
            ("/layout/cols", "4"),
            ("/layout/spacing_x", "1.6 in"),
            ("/layout/spacing_y", "2.5 in"),
        ] {
            core_engine::fields::set(&mut c, id, v).unwrap();
        }
        let at = centres(&build(&c, "").pages[0], style);
        let (ys, xs) = rows_and_columns(&at);
        assert_eq!((ys.len(), xs.len()), (2, 4));
        assert_eq!((xs[1] - xs[0], ys[1] - ys[0]), (IN * 8 / 5, IN * 5 / 2));
    }
}

#[test]
fn zeroing_dots_are_exact_and_clear() {
    use core_engine::zero::low;
    let on = |distance: Nm, height: Nm| {
        let mut c = Config::with_style(Style::SightIn);
        c.options.sight.zero = true;
        c.options.sight.scope_height = height;
        c.distance = distance;
        c
    };
    let mut seen = 0;
    for (w, h) in PAPERS {
        for (distance, height) in [
            (25 * YD, 2 * IN),
            (15 * M, 3 * IN),
            (50 * YD, 23 * IN / 10),
            (150 * YD, 2 * IN),
        ] {
            for (numbers, extent) in [
                (false, GridExtent::Sheet),
                (true, GridExtent::Sheet),
                (true, GridExtent::Target),
            ] {
                let mut c = on(distance, height);
                c.paper.size = PaperSize::Custom;
                (c.paper.width, c.paper.height) = (w, h);
                c.layout.numbering = numbers;
                c.grid.extent = extent;
                c.clean();
                let name = format!("{w} x {h} at {distance}, {numbers} {extent:?}");
                let sheets = build(&c, "");
                let s = &sheets.pages[0];
                let dots = s.role(Role::ZeroDot);
                if dots.is_empty() {
                    let mut plain = c.clone();
                    plain.options.sight.zero = false;
                    assert_eq!(sheets.count.drawn, how_many(&plain), "{name}");
                    assert!(
                        sheets.count.drawn == 0 || sheets.count.short.is_some(),
                        "{name}"
                    );
                    continue;
                }
                seen += 1;
                check_room(&c, s, &name);
                check_mirror(&c, s, &name);
                let down = low(height, 2700, 100 * YD, distance);
                let mut want: Vec<P> = centres(s, Style::SightIn);
                want.iter_mut().for_each(|p| p.y += down);
                want.dedup();
                let mut got: Vec<P> = dots.iter().map(|d| d.bounds().centre()).collect();
                got.sort_by_key(|p| (p.y, p.x));
                assert_eq!(got, want, "{name}");
                assert!(dots.iter().all(|d| d.bounds().w() == IN / 4), "{name}");
                for d in &dots {
                    let own = P {
                        y: d.bounds().centre().y - down,
                        ..d.bounds().centre()
                    };
                    for l in s.role(Role::Label) {
                        assert!(!l.bounds().touches(&d.bounds()), "{name}");
                    }
                    for a in s.role(Role::Aim) {
                        let b = a.bounds();
                        assert!(b.centre() == own || !b.touches(&d.bounds()), "{name}");
                    }
                }
            }
        }
    }
    assert!(seen > 100, "{seen}");
}

#[test]
fn only_a_dot_on_a_solid_aim_point_has_a_white_edge() {
    let edges = |shape: AimShape, filled: bool, distance: Nm| {
        let mut c = Config::with_style(Style::SightIn);
        c.options.sight.zero = true;
        c.distance = distance;
        (c.aim.shape, c.aim.filled) = (shape, filled);
        c.clean();
        let s = &build(&c, "").pages[0];
        let dots = s.role(Role::ZeroDot);
        assert!(!dots.is_empty(), "{shape:?} {distance}");
        let round = |i: &&&Item| matches!(i.shape, Shape::Circle(..));
        let white = s.role(Role::Knockout).iter().filter(round).count();
        assert!(white == 0 || white == dots.len());
        white > 0
    };
    use AimShape::*;
    for shape in [Diamond, Square, Ring, Dot, Cross, None] {
        for filled in [false, true] {
            let solid = shape == Dot || (filled && !matches!(shape, Cross | None));
            assert_eq!(edges(shape, filled, 50 * YD), solid, "{shape:?} {filled}");
            assert!(!edges(shape, filled, 10 * YD), "{shape:?} {filled}");
        }
    }
}

#[test]
fn the_zeroing_dot_says_why_it_is_missing() {
    let said = |distance: Nm| {
        let mut c = Config::with_style(Style::SightIn);
        c.options.sight.zero = true;
        c.distance = distance;
        c.clean();
        let s = build(&c, "");
        assert!(s.count.drawn > 0 && s.pages[0].role(Role::ZeroDot).is_empty());
        s.count.short.unwrap()
    };
    assert_eq!(said(100 * YD), "No zeroing dot needed at 100 yd");
    assert_eq!(said(600 * YD), "The zeroing dot doesn't fit");
}

#[test]
fn zeroing_settings_show_when_the_dot_is_on() {
    use core_engine::fields::{nudge, options, set};
    let shown = |c: &Config| -> Vec<(String, String)> {
        let all = options(c).into_iter();
        all.filter(|f| f.id.starts_with("/options/sight/") || f.id == "/distance")
            .map(|f| (f.label, f.value))
            .collect()
    };
    let mut c = Config::with_style(Style::SightIn);
    assert_eq!(shown(&c).len(), 4);
    set(&mut c, "/options/sight/zero", "true").unwrap();
    let want = [
        ("Zeroing Dot", "true"),
        ("Distance", "100 yd"),
        ("Scope Height", "2 in"),
        ("Zero Distance", "100 yd"),
        ("Bullet Speed", "2700 fps"),
        ("Dot Size", "0.25 in"),
    ];
    let want = want.map(|(a, b)| (a.to_string(), b.to_string()));
    assert_eq!(shown(&c)[3..], want);
    set(&mut c, "/options/sight/speed", "800 m/s").unwrap();
    assert_eq!(c.options.sight.speed, 2625);
    nudge(&mut c, "/options/sight/speed", 1).unwrap();
    assert_eq!(c.options.sight.speed, 2650);
    set(&mut c, "/options/sight/speed", "2,850").unwrap();
    assert_eq!(c.options.sight.speed, 2850);
    assert!(set(&mut c, "/options/sight/speed", "3 in").is_err());
    set(&mut c, "/options/sight/scope_height", "58 mm").unwrap();
    assert_eq!(c.options.sight.scope_height, 58 * MM);
    set(&mut c, "/options/sight/zero_distance", "100 m").unwrap();
    assert_eq!(c.options.sight.zero_distance, 100 * M);
}

#[test]
fn one_page_is_the_same_as_in_the_whole_build() {
    for &style in Style::ALL {
        for tiled in [false, true] {
            let mut c = Config::with_style(style);
            c.export.ladder_pages = 3;
            c.tile.on = tiled;
            let all = core_engine::sheet::build(&c, "2026-01-01");
            for n in 0..all.pages.len() + 1 {
                let one = core_engine::sheet::build_page(&c, "2026-01-01", n);
                let last = all.pages.len() - 1;
                assert_eq!((one.index, one.total), (n.min(last), all.pages.len()));
                assert_eq!(one.scene.to_svg(), all.pages[n.min(last)].to_svg());
                assert_eq!(one.count, all.count, "{style:?} {tiled} {n}");
            }
        }
    }
}
