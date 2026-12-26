//! Sliders go as far as the sheet does, and what is drawn is to scale all the
//! way. True sizes are worked out here on their own, not with the app's code.

use sps_core::fields::{count, panels, set, slide, Field};
use sps_core::model::*;
use sps_core::scene::*;
use sps_core::sheet::build;
use sps_core::units::*;

const SHEETS: [(Nm, Nm); 6] = [
    (3 * IN, 3 * IN),
    (17 * IN / 2, 11 * IN),
    (210 * MM, 297 * MM),
    (30 * IN, 30 * IN),
    (24 * IN, 100 * IN),
    (120 * IN, 120 * IN),
];

fn on(style: Style, (w, h): (Nm, Nm)) -> Config {
    let mut c = Config::with_style(style);
    c.paper.size = PaperSize::Custom;
    c.aim.dot = Size::nm(0);
    c.options.bull.inner = Size::nm(0);
    (c.paper.width, c.paper.height) = (w, h);
    c
}

fn sliders(c: &Config) -> Vec<Field> {
    let p = panels(c, &count(c, c.style));
    [p.options, p.grid, p.paper, p.sheet, p.card, p.export]
        .into_iter()
        .flatten()
        .filter(|f| f.slide.is_some())
        .collect()
}

fn slider(c: &Config, id: &str) -> Field {
    let f = sliders(c).into_iter().find(|f| f.id == id);
    f.unwrap_or_else(|| panic!("{:?} has no {id}", c.style))
}

/// The size at `id` as the app shows it.
fn shown(c: &Config, id: &str) -> String {
    let all = serde_json::to_value(c).unwrap();
    let size: Size = serde_json::from_value(all.pointer(id).unwrap().clone()).unwrap();
    size.format(c.units.length)
}

fn items(c: &Config) -> Vec<Item> {
    let page = build(c, "").pages.remove(0);
    page.groups.into_iter().flat_map(|g| g.items).collect()
}

/// The setting for a style's own size, and what it is drawn as.
const MAIN: [(Style, &str, Role); 6] = [
    (Style::SightIn, "/aim/size", Role::Aim),
    (Style::AimGrid, "/aim/size", Role::Aim),
    (Style::DotDrill, "/options/dots/largest", Role::Dot),
    (Style::LoadDev, "/options/load/bull", Role::Ring),
    (Style::MultiBull, "/options/bull/outer", Role::Ring),
    (Style::BoxTest, "/options/box/size", Role::BoxSide),
];

/// A number and a unit as the app shows them, in nanometres on the sheet.
fn true_size(shown: &str, distance: Nm) -> f64 {
    let (n, unit) = shown.split_once(' ').unwrap();
    let (n, d): (f64, f64) = (n.parse().unwrap(), distance as f64);
    match unit.to_lowercase().as_str() {
        "in" => n * 25_400_000.0,
        "cm" => n * 10_000_000.0,
        "mm" => n * 1_000_000.0,
        "moa" => d * (n * std::f64::consts::PI / 10_800.0).tan(),
        "mil" => d * (n / 1000.0).tan(),
        "iphy" => d * n / 3600.0,
        _ => panic!("{shown}"),
    }
}

/// On 30 x 30 in paper a target can be nearly 30 in, and on 10 ft paper 10 ft.
#[test]
fn a_target_can_fill_the_sheet() {
    for (style, id, _) in MAIN {
        for (side, least) in [(30 * IN, 25.0), (120 * IN, 114.0)] {
            let mut c = on(style, (side, side));
            slide(&mut c, id, i64::MAX).unwrap();
            let shown = shown(&c, id);
            let inches = true_size(&shown, c.distance) / IN as f64;
            println!("{style:?} {}: {shown}", side / IN);
            assert!(inches >= least, "{style:?} stops at {shown}");
        }
    }
}

/// All along each slider, on every sheet and in every unit, the target drawn
/// is the size the setting shows, there is one, and it is all on the sheet.
#[test]
fn sizes_are_true_all_along_the_slider() {
    std::thread::scope(|s| {
        for (style, id, role) in MAIN {
            s.spawn(move || {
                let mut worst = 0.0f64;
                for sheet in SHEETS {
                    for size in ["1 in", "20 mm", "1 moa", "0.3 mil", "1 iphy"] {
                        for yards in [25, 100, 600] {
                            if sheet.0 == 120 * IN && yards != 100 {
                                continue;
                            }
                            let mut c = on(style, sheet);
                            c.distance = yards * YD;
                            let metric = size.ends_with("mm");
                            set(&mut c, "/units/length", if metric { "mm" } else { "in" }).unwrap();
                            set(&mut c, id, size).unwrap();
                            let s = slider(&c, id).slide.unwrap();
                            // Thousands of the smallest on a large sheet take long.
                            let first = if sheet.0 > 20 * IN { 2 } else { 0 };
                            for k in first..=12 {
                                let mut c = c.clone();
                                let to = s.min + (s.max - s.min) * k / 12;
                                slide(&mut c, id, to).unwrap();
                                if style == Style::DotDrill {
                                    c.options.dots.smallest = c.options.dots.largest;
                                }
                                let shown = shown(&c, id);
                                let name = format!("{style:?} {sheet:?} {yards} yd {shown}");
                                let all = items(&c);
                                let drawn = all.iter().filter(|i| i.role == role);
                                let wide = drawn.map(|i| i.bounds().w()).max();
                                let Some(wide) = wide else {
                                    // The smallest sheet has room for no larger
                                    // than its first few steps.
                                    assert!(sheet.0 == 3 * IN, "{name}: nothing");
                                    continue;
                                };
                                let off = (wide as f64 - true_size(&shown, c.distance)).abs();
                                worst = worst.max(off);
                                assert!(off <= 2.0, "{name}: {wide} is {off} nm off");
                                for i in all.iter().filter(|i| i.role == role) {
                                    let b = i.bounds();
                                    let m = c.paper.margin;
                                    let inside = b.x0 >= m && b.y0 >= m;
                                    let (w, h) = c.paper.dims();
                                    assert!(inside && b.x1 <= w - m && b.y1 <= h - m, "{name}");
                                }
                            }
                        }
                    }
                }
                println!("{style:?}: at most {worst:.2} nm off");
            });
        }
    });
}

/// Grid lines are true from the smallest square to one as large as the sheet.
#[test]
fn grid_squares_are_true_all_along_the_slider() {
    for sheet in SHEETS {
        for square in ["1 in", "10 mm", "1 moa", "0.5 mil"] {
            let mut c = on(Style::Blank, sheet);
            set(&mut c, "/grid/square", square).unwrap();
            let s = slider(&c, "/grid/square").slide.unwrap();
            for k in 1..=12 {
                let mut c = c.clone();
                slide(&mut c, "/grid/square", s.min + (s.max - s.min) * k / 12).unwrap();
                let shown = shown(&c, "/grid/square");
                let want = true_size(&shown, c.distance);
                let mut xs: Vec<Nm> = items(&c)
                    .iter()
                    .filter(|i| matches!(i.role, Role::GridSquare | Role::GridMajor))
                    .filter(|i| i.bounds().w() == 0)
                    .map(|i| i.bounds().x0)
                    .collect();
                xs.sort();
                for (n, x) in xs.iter().enumerate() {
                    let off = (x - xs[0]) as f64 - n as f64 * want;
                    // Half a nanometre a square, from rounding to whole ones.
                    assert!(off.abs() <= 2.0 + n as f64, "{sheet:?} {shown}: {off} off");
                }
            }
        }
    }
}

/// Marks too many to draw are thinned out, and the note is then about the
/// squares that are there.
#[test]
fn the_note_is_about_the_squares_that_are_drawn() {
    let mut thinned = 0;
    for style in ["dots", "crosses"] {
        for sheet in &SHEETS[1..] {
            for square in ["1 in", "0.25 in", "0.1 in", "2 mm", "0.1 mil"] {
                let mut c = on(Style::Blank, *sheet);
                set(&mut c, "/grid/style", style).unwrap();
                let metric = square.ends_with("mm");
                set(&mut c, "/units/length", if metric { "mm" } else { "in" }).unwrap();
                set(&mut c, "/grid/square", square).unwrap();
                let all = items(&c);
                let marks = all.iter().filter(|i| i.role == Role::GridMark);
                let mut xs: Vec<Nm> = marks.map(|i| i.bounds().centre().x).collect();
                assert!(xs.len() <= 45_000, "{} marks", xs.len());
                xs.sort();
                xs.dedup();
                let apart = xs[xs.len() / 2] - xs[xs.len() / 2 - 1];
                let note = all.iter().find_map(|i| match &i.shape {
                    Shape::Text { text, .. } => text.strip_prefix("SQ ").map(str::to_string),
                    _ => None,
                });
                let note = note.expect("no note");
                let (own, _) = note.split_once(" = ").unwrap();
                let off = (apart as f64 - true_size(own, c.distance)).abs();
                assert!(off <= 100.0, "{style} {sheet:?} {square}: {note}, {apart}");
                thinned += i32::from(!own.eq_ignore_ascii_case(square) && !square.contains("mm"));
            }
        }
    }
    assert!(thinned > 0, "nothing was thinned, so nothing was checked");
}

/// At the far end of any size or number, there is still a target.
#[test]
fn no_slider_leaves_an_empty_sheet() {
    for &style in Style::ALL {
        for sheet in &SHEETS[1..] {
            let c = on(style, *sheet);
            let before = count(&c, style).drawn;
            for f in sliders(&c) {
                let slow = f.id.starts_with("/paper") || f.id.starts_with("/card");
                // Farther away, a target the size of an angle outgrows any sheet.
                if slow || matches!(&*f.id, "/layout/text_size" | "/distance") {
                    continue;
                }
                let mut c = c.clone();
                slide(&mut c, &f.id, i64::MAX).unwrap();
                let after = count(&c, style);
                assert!(
                    after.drawn > 0 || before == 0,
                    "{style:?} {sheet:?} {} {:?}",
                    f.id,
                    after.short
                );
                if ["/layout/rows", "/layout/cols", "/options/bull/count"].contains(&&*f.id)
                    && (20 * IN..100 * IN).contains(&sheet.0)
                {
                    assert_eq!(after.short, None, "{style:?} {sheet:?} {}", f.id);
                }
            }
        }
    }
}

/// How long the panels and the sheet take: `cargo test --release -- --ignored`.
#[test]
#[ignore]
fn how_long_it_takes() {
    for &style in Style::ALL {
        for sheet in [SHEETS[1], SHEETS[3], SHEETS[5]] {
            let c = on(style, sheet);
            let n = count(&c, style);
            let time = |f: &dyn Fn()| {
                f();
                let start = std::time::Instant::now();
                (0..5).for_each(|_| f());
                start.elapsed().as_secs_f64() * 200.0
            };
            let panel = time(&|| drop(panels(&c, &n)));
            let one = time(&|| drop(count(&c, style)));
            let draw = time(&|| drop(build(&c, "")));
            println!(
                "{style:?} {} in: count {one:.3}, panels {panel:.2}, sheet {draw:.2} ms",
                sheet.0 / IN
            );
        }
    }
}
