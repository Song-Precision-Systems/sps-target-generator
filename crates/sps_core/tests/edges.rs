//! Grids that end on a line, and what on a sheet opens which setting.

use sps_core::fields;
use sps_core::model::*;
use sps_core::page;
use sps_core::scene::*;
use sps_core::sheet::build;
use sps_core::units::*;

fn squares() -> Vec<Size> {
    vec![
        Size::nm(IN),
        Size::nm(IN / 2),
        Size::nm(IN / 10),
        Size::nm(3 * IN),
        Size::nm(9 * IN),
        Size::nm(CM),
        Size::nm(35 * MM),
        Size::angle(1000, AngleUnit::Moa),
        Size::angle(200, AngleUnit::Mil),
        Size::angle(500, AngleUnit::Iphy),
    ]
}

/// Every style, paper, orientation, margin, grid size and way to end it.
fn everywhere(check: impl Fn(&Config, &str) + Sync) {
    std::thread::scope(|s| {
        for &style in Style::ALL {
            let check = &check;
            s.spawn(move || {
                for &size in PaperSize::ALL {
                    for &orientation in Orientation::ALL {
                        for margin in [0, IN / 4, IN / 2] {
                            for square in squares() {
                                for divisions in [1, 3, 4, 5] {
                                    for &edge in GridEdge::ALL {
                                        let mut c = Config::with_style(style);
                                        c.paper.size = size;
                                        c.paper.orientation = orientation;
                                        c.paper.margin = margin;
                                        c.grid.square = square;
                                        c.grid.divisions = divisions;
                                        c.grid.edge = edge;
                                        c.clean();
                                        let name = format!(
                                            "{style:?} {size:?} {orientation:?} {margin} {square:?} {divisions} {edge:?}"
                                        );
                                        check(&c, &name);
                                    }
                                }
                            }
                        }
                    }
                }
            });
        }
    });
}

fn border(s: &Scene) -> Rect {
    s.role(Role::GridBorder)[0].bounds()
}

/// Positions of all grid lines from the centre outwards, across or down.
fn lines(s: &Scene, r: Rect, upright: bool) -> Vec<Nm> {
    let c = r.centre();
    let mut v: Vec<Nm> = [Role::GridMinor, Role::GridSquare, Role::GridMajor]
        .iter()
        .flat_map(|role| s.role(*role))
        .filter_map(|i| match i.shape {
            Shape::Line(a, b) if upright && a.x == b.x => Some(a.x - c.x),
            Shape::Line(a, b) if !upright && a.y == b.y => Some(a.y - c.y),
            _ => None,
        })
        .collect();
    v.sort_unstable();
    v
}

/// The edge is one more line, exactly where the next one would be, and no
/// whole step was left out.
#[test]
fn fitted_grids_end_exactly_on_a_line() {
    everywhere(|c, name| {
        let s = &build(c, "").pages[0];
        let r = border(s);
        let mut cut = c.clone();
        cut.grid.edge = GridEdge::Cut;
        let full = border(&build(&cut, "").pages[0]);
        assert!(full.contains(&r), "{name}");
        assert_eq!(full.centre(), r.centre(), "{name}");
        if c.grid.edge == GridEdge::Cut {
            assert_eq!(full, r, "{name}");
            return;
        }
        let square = c.grid.square.at(c.distance);
        let div = sps_core::grid::divisions(c);
        for (upright, half, room) in [
            (true, r.w() / 2, full.w() / 2),
            (false, r.h() / 2, full.h() / 2),
        ] {
            // Which line of the grid the edge is.
            let k = (half * div + square / 2) / square;
            if room * div < square {
                assert_eq!(half, room, "{name}: too large to fit");
                continue;
            }
            assert_eq!(half, scaled(k, square, div), "{name}");
            let whole = c.grid.edge == GridEdge::Square && room >= square;
            let step = if whole { div } else { 1 };
            assert_eq!(k % step, 0, "{name}");
            assert!(
                scaled(k + step, square, div) > room,
                "{name}: one more fits"
            );
            // And every line up to it is there, each in its exact place.
            let want: Vec<Nm> = (1 - k..k)
                .map(|n| n.signum() * scaled(n.abs(), square, div))
                .collect();
            assert_eq!(lines(s, r, upright), want, "{name}");
        }
    });
}

/// Scaled to fit, the squares reach from margin to margin.
#[test]
fn squares_that_fit_fill_the_width() {
    everywhere(|c, name| {
        for (n, label) in fields::grid_fits(c) {
            let mut c = c.clone();
            fields::fit_grid(&mut c, n).unwrap();
            assert_eq!(c.grid.square.format(c.units.length), label, "{name}");
            assert_ne!(c.grid.edge, GridEdge::Cut);
            let r = border(&build(&c, "").pages[0]);
            let ((w, _), m) = (c.paper.dims(), c.paper.margin);
            // Angles are kept to a millionth, which is under 100 nm here.
            let most = if c.grid.square.is_angle() {
                100 * n
            } else {
                2 * n
            };
            let short = w - 2 * m - r.w();
            assert!((0..=most).contains(&short), "{name} {n}: {short}");
            let square = c.grid.square.at(c.distance);
            assert!((r.w() - n * square).abs() <= n, "{name} {n}");
        }
    });
}

#[test]
fn an_angle_stays_an_angle_when_it_is_fitted() {
    let mut c = Config::default();
    c.grid.square = Size::angle(1000, AngleUnit::Moa);
    fields::fit_grid(&mut c, 8).unwrap();
    // 7.5 in in 8 squares at 100 yd.
    let moa = (0.9375f64 / 3600.0).atan().to_degrees() * 60.0;
    let shown = c.grid.square.format(LengthUnit::In);
    let typed: f64 = shown.trim_end_matches(" MOA").parse().unwrap();
    assert!((typed - moa).abs() < 1e-3, "{shown}, not {moa}");
    assert!(fields::fit_grid(&mut c, 7).is_err());
}

#[test]
fn small_squares_say_their_size() {
    let mut c = Config {
        distance: 75 * YD,
        ..Config::default()
    };
    let (size, angle) = fields::small_note(&c).unwrap();
    assert_eq!((&*size, &*angle), ("0.2 in", "0.255 MOA"));
    c.grid.divisions = 4;
    assert_eq!(fields::small_note(&c).unwrap().0, "0.25 in");
    c.grid.divisions = 1;
    assert_eq!(fields::small_note(&c), None);
    // Too close together to print, so there are none.
    (c.grid.divisions, c.grid.square) = (20, Size::nm(2 * MM));
    assert_eq!(fields::small_note(&c), None);

    let mut c = Config::default();
    c.sheet.small_note = true;
    let says = |c: &Config| format!("{:?}", build(c, "").pages[0]).contains("SMALL 0.2 IN");
    assert!(says(&c));
    c.grid.divisions = 1;
    assert!(!says(&c));
}

/// Whatever can be clicked is on the page and opens a setting that is in the
/// panels.
#[test]
fn everything_clickable_has_a_setting() {
    for &style in Style::ALL {
        for tile in [false, true] {
            for hand in [false, true] {
                let mut c = Config::with_style(style);
                c.tile.on = tile;
                c.sheet.crop_marks = true;
                c.sheet.small_note = true;
                c.layout.numbering = true;
                c.options.sight.zero = true;
                if hand && fields::set(&mut c, "/layout/custom", "true").is_err() {
                    continue;
                }
                c.clean();
                let count = page::count(&c);
                let mut known: Vec<String> = [
                    fields::grid(&c),
                    fields::options(&c),
                    fields::sheet(&c),
                    fields::export(&c),
                ]
                .into_iter()
                .flatten()
                .map(|f| f.id)
                .collect();
                for n in 0..count.targets.len() {
                    known.extend(fields::spot(&c, &count, n).into_iter().map(|f| f.id));
                }
                // The line under the header is not something to click.
                known.retain(|id| id != "/sheet/rule_weight");
                let mut seen = std::collections::HashSet::new();
                for s in build(&c, "").pages {
                    let paper = Rect {
                        x0: 0,
                        y0: 0,
                        x1: s.w,
                        y1: s.h,
                    };
                    for q in &s.parts {
                        let name = format!("{style:?} {tile} {hand} {q:?}");
                        assert!(paper.contains(&q.at), "{name}");
                        let boxed = q.id.starts_with("/card/fields/");
                        assert!(boxed || known.contains(&q.id), "{name}");
                        assert!(!fields::label(&c, &q.id).is_empty(), "{name}");
                        seen.insert(q.id.clone());
                    }
                }
                for id in [
                    "/grid/square",
                    "/sheet/show_title",
                    "/sheet/show_distance",
                    "/sheet/scale_note",
                    "/sheet/scale_bars",
                    "/sheet/footer_note",
                    "/sheet/crop_marks",
                    "/card/fields/0/value",
                ] {
                    let on_card = id.starts_with("/card") && !c.card.on;
                    assert!(on_card || seen.contains(id), "{style:?} {tile}: no {id}");
                }
                assert!(
                    style == Style::Blank
                        || seen.iter().any(|i| {
                            i.starts_with("/aim/")
                                || i.starts_with("/options/")
                                || i.starts_with("/layout/")
                        })
                );
            }
        }
    }
}

/// The distance is found where it is printed, with or without a title.
#[test]
fn the_distance_is_where_it_says() {
    let at = |title: bool, id: &str| {
        let mut c = Config::default();
        c.sheet.show_title = title;
        let s = build(&c, "").pages.remove(0);
        let q = s.parts.iter().find(|q| q.id == id).map(|q| q.at);
        let text = s
            .role(Role::Header)
            .into_iter()
            .find_map(|i| match &i.shape {
                Shape::Text { text, .. } if text.ends_with("100 YD") => Some(i.bounds()),
                _ => None,
            });
        (q, text.unwrap())
    };
    let (alone, text) = at(false, "/sheet/show_distance");
    let alone = alone.unwrap();
    assert!((alone.x0 - text.x0).abs() <= 1 && (alone.x1 - text.x1).abs() <= 1);
    assert_eq!(at(false, "/sheet/show_title").0, None);
    let (distance, text) = at(true, "/sheet/show_distance");
    let (title, _) = at(true, "/sheet/show_title");
    let (distance, title) = (distance.unwrap(), title.unwrap());
    assert_eq!(title.x1, distance.x0);
    assert!((distance.x1 - text.x1).abs() <= 1 && (title.x0 - text.x0).abs() <= 1);
    assert!((distance.w() - alone.w()).abs() <= 1);
}
