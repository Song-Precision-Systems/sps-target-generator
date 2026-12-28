//! Measures the finished files. The PDF is read back by a separate library and
//! its drawing commands are followed to real positions on the page, so these
//! tests would catch a scaling mistake anywhere between layout and file.

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId};
use proptest::prelude::*;
use sps_core::calibration;
use sps_core::model::{Config, Orientation, Paper, PaperSize, Style};
use sps_core::scene::*;
use sps_core::sheet;
use sps_core::units::*;

/// The most any drawn point may be off, in inches.
const LIMIT: f64 = 0.001;

type Matrix = [f64; 6];
type Point = (f64, f64);

/// `a` applied first, then `b`.
fn then(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn nums(v: &[Object]) -> Vec<f64> {
    v.iter()
        .filter_map(|o| o.as_float().ok())
        .map(f64::from)
        .collect()
}

fn matrix(v: &[f64]) -> Matrix {
    v.try_into().expect("six numbers")
}

struct Page {
    /// Paper size in points.
    size: Point,
    /// Straight segments in inches from the top left corner.
    lines: Vec<(Point, Point)>,
    /// Where every piece of a curve ends.
    curves: Vec<Point>,
}

struct Reader<'a> {
    doc: &'a Document,
    height: f64,
    lines: Vec<(Point, Point)>,
    curves: Vec<Point>,
}

impl Reader<'_> {
    fn run(&mut self, data: &[u8], resources: &Dictionary, start: Matrix) {
        let mut m = start;
        let mut stack = Vec::new();
        let (mut at, mut first) = ((0.0, 0.0), (0.0, 0.0));
        for op in Content::decode(data).expect("content").operations {
            let v = nums(&op.operands);
            let to = |x: f64, y: f64| {
                (
                    (x * m[0] + y * m[2] + m[4]) / 72.0,
                    (self.height - (x * m[1] + y * m[3] + m[5])) / 72.0,
                )
            };
            match op.operator.as_str() {
                "q" => stack.push(m),
                "Q" => m = stack.pop().expect("balanced"),
                "cm" => m = then(matrix(&v), m),
                "m" => {
                    at = to(v[0], v[1]);
                    first = at;
                }
                "l" => {
                    let b = to(v[0], v[1]);
                    self.lines.push((at, b));
                    at = b;
                }
                "c" => {
                    at = to(v[4], v[5]);
                    self.curves.push(at);
                }
                "h" => {
                    self.lines.push((at, first));
                    at = first;
                }
                "re" => {
                    let (x, y, w, h) = (v[0], v[1], v[2], v[3]);
                    let c = [to(x, y), to(x + w, y), to(x + w, y + h), to(x, y + h)];
                    for i in 0..4 {
                        self.lines.push((c[i], c[(i + 1) % 4]));
                    }
                }
                "Do" => {
                    let name = op.operands[0].as_name().unwrap();
                    let all = self.dict(resources.get(b"XObject").unwrap());
                    let form = self
                        .doc
                        .get_object(all.get(name).unwrap().as_reference().unwrap());
                    let form = form.unwrap().as_stream().unwrap();
                    let own = match form.dict.get(b"Matrix") {
                        Ok(o) => matrix(&nums(o.as_array().unwrap())),
                        Err(_) => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                    };
                    let inner = form
                        .dict
                        .get(b"Resources")
                        .map(|r| self.dict(r))
                        .unwrap_or_default();
                    let data = form
                        .decompressed_content()
                        .unwrap_or_else(|_| form.content.clone());
                    self.run(&data, &inner, then(own, m));
                }
                _ => {}
            }
        }
    }

    fn dict(&self, o: &Object) -> Dictionary {
        let (_, o) = self.doc.dereference(o).unwrap();
        o.as_dict().unwrap().clone()
    }
}

fn read(pdf: &[u8]) -> Vec<Page> {
    let doc = Document::load_mem(pdf).expect("a valid PDF");
    let page = |id: ObjectId| {
        let d = doc.get_dictionary(id).unwrap();
        let size = nums(d.get(b"MediaBox").unwrap().as_array().unwrap());
        assert_eq!((size[0], size[1]), (0.0, 0.0));
        let mut r = Reader {
            doc: &doc,
            height: size[3],
            lines: vec![],
            curves: vec![],
        };
        let res = r.dict(d.get(b"Resources").unwrap());
        r.run(
            &doc.get_page_content(id),
            &res,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        );
        Page {
            size: (size[2], size[3]),
            lines: r.lines,
            curves: r.curves,
        }
    };
    doc.get_pages().into_values().map(page).collect()
}

fn inches(q: P) -> Point {
    (q.x as f64 / IN as f64, q.y as f64 / IN as f64)
}

/// Every straight line in the scene, where it should be on the page.
fn expected(s: &Scene) -> Vec<(Point, Point)> {
    let mut out = Vec::new();
    for g in &s.groups {
        let mv = |q: P| inches(p(q.x + g.dx, q.y + g.dy));
        for i in &g.items {
            match &i.shape {
                Shape::Line(a, b) => out.push((mv(*a), mv(*b))),
                Shape::Rect(r) => {
                    let c = [p(r.x0, r.y0), p(r.x1, r.y0), p(r.x1, r.y1), p(r.x0, r.y1)];
                    out.extend((0..4).map(|k| (mv(c[k]), mv(c[(k + 1) % 4]))));
                }
                Shape::Poly(v) => {
                    let next = v.iter().cycle().skip(1);
                    out.extend(v.iter().zip(next).map(|(a, b)| (mv(*a), mv(*b))));
                }
                _ => {}
            }
        }
    }
    out
}

/// The left, right, top and bottom of every circle.
fn circle_ends(s: &Scene) -> Vec<Point> {
    let mut out = Vec::new();
    for g in &s.groups {
        for i in &g.items {
            if let Shape::Circle(c, r) = i.shape {
                let (x, y) = (c.x + g.dx, c.y + g.dy);
                let ends = [p(x - r, y), p(x + r, y), p(x, y - r), p(x, y + r)];
                out.extend(ends.map(inches));
            }
        }
    }
    out
}

fn gap(a: (Point, Point), b: (Point, Point)) -> f64 {
    let d = |p: Point, q: Point| (p.0 - q.0).abs().max((p.1 - q.1).abs());
    d(a.0, b.0).max(d(a.1, b.1))
}

/// The largest distance between where a line should be and where it was drawn.
fn worst(scene: &Scene, page: &Page) -> f64 {
    expected(scene)
        .into_iter()
        .map(|e| {
            page.lines
                .iter()
                .map(|l| gap(e, *l))
                .fold(f64::MAX, f64::min)
        })
        .fold(0.0, f64::max)
}

fn check(scene: &Scene, page: &Page) {
    for (pt, nm) in [(page.size.0, scene.w), (page.size.1, scene.h)] {
        assert!((pt - nm_to_pt(nm)).abs() < 0.0001, "page is {pt} pt");
    }
    let w = worst(scene, page);
    assert!(w < LIMIT, "a line is {w} in from where it should be");
    for e in circle_ends(scene) {
        let near = page.curves.iter().map(|c| gap((e, e), (*c, *c)));
        let w = near.fold(f64::MAX, f64::min);
        assert!(w < LIMIT, "a circle is {w} in from where it should be");
    }
}

fn papers() -> Vec<Paper> {
    let mut out = Vec::new();
    for &size in PaperSize::ALL {
        for &orientation in Orientation::ALL {
            out.push(Paper {
                size,
                orientation,
                ..Paper::default()
            });
        }
    }
    out
}

#[test]
fn every_paper_size_and_orientation_is_true_to_size() {
    for paper in papers() {
        let scene = calibration::sheet(&paper);
        let pages = read(&sps_export::pdf(std::slice::from_ref(&scene), 1).unwrap());
        assert_eq!(pages.len(), 1);
        check(&scene, &pages[0]);
    }
}

#[test]
fn rulers_are_symmetric_and_evenly_spaced() {
    for paper in papers() {
        let scene = calibration::sheet(&paper);
        for (role, step) in [(Role::ScaleIn, IN / 10), (Role::ScaleMm, MM)] {
            // Ticks on the ruler that runs across: short upright lines.
            let mut x: Vec<Nm> = scene
                .role(role)
                .iter()
                .filter_map(|i| match i.shape {
                    Shape::Line(a, b) if a.x == b.x && (a.y - b.y).abs() < IN / 2 => Some(a.x),
                    _ => None,
                })
                .collect();
            x.sort();
            assert!(x.len() > 20);
            assert!(
                x.windows(2).all(|w| w[1] - w[0] == step),
                "{role:?} spacing"
            );
            assert_eq!(x[0] + x[x.len() - 1], scene.w, "{role:?} is off centre");
        }
    }
}

/// The committed file is measured on its own terms: no scene, just the PDF.
#[test]
fn golden_file_measures_true() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/golden/calibration-letter.pdf"
    );
    let fresh = sps_export::pdf(&[calibration::sheet(&Paper::default())], 1).unwrap();
    if std::env::var_os("SPS_UPDATE_GOLDEN").is_some() {
        std::fs::write(path, &fresh).unwrap();
    }
    let page = &read(&std::fs::read(path).expect("golden file"))[0];
    assert_eq!(page.size, (612.0, 792.0));
    let near = |a: f64, b: f64| (a - b).abs() < LIMIT;

    // The 1 in and 50 mm squares, both centred on the page's centre line.
    for side in [1.0, 50.0 / 25.4] {
        let (l, r) = (4.25 - side / 2.0, 4.25 + side / 2.0);
        let across = page
            .lines
            .iter()
            .filter(|(a, b)| near(a.1, b.1) && near(a.0.min(b.0), l) && near(a.0.max(b.0), r));
        let mut y: Vec<f64> = across.map(|(a, _)| a.1).collect();
        y.sort_by(f64::total_cmp);
        assert!(y.len() >= 2, "no {side} in square");
        assert!(
            near(y[y.len() - 1] - y[0], side),
            "the {side} in square is {y:?} tall"
        );
    }

    // Inch ticks across the page: 1 in below the margin, 0.1 in apart.
    let mut ticks: Vec<f64> = page
        .lines
        .iter()
        .filter(|(a, b)| near(a.0, b.0) && near(a.1, 1.5) && b.1 < a.1 && a.1 - b.1 < 0.25)
        .map(|(a, _)| a.0)
        .collect();
    ticks.sort_by(f64::total_cmp);
    assert_eq!(ticks.len(), 61);
    for (k, x) in ticks.iter().enumerate() {
        assert!(near(*x, 1.25 + k as f64 / 10.0), "tick {k} is at {x}");
    }

    // A fresh export still draws the same thing.
    let new = &read(&fresh)[0];
    assert_eq!(new.lines.len(), page.lines.len());
    for (a, b) in new.lines.iter().zip(&page.lines) {
        assert!(gap(*a, *b) < 1e-5);
    }
}

/// Every style, paper, orientation, length unit and angle unit, on squares of
/// several sizes, read back from the finished PDF.
#[test]
fn every_target_is_true_to_size() {
    let squares = [
        Size::nm(IN),
        Size::nm(CM),
        Size::angle(1000, AngleUnit::Moa),
        Size::angle(200, AngleUnit::Mil),
    ];
    std::thread::scope(|threads| {
        for &style in Style::ALL {
            threads.spawn(move || {
                let mut n = 0;
                for paper in papers() {
                    for length in [LengthUnit::In, LengthUnit::Cm, LengthUnit::Mm] {
                        for angle in [AngleUnit::Moa, AngleUnit::Mil, AngleUnit::Iphy] {
                            let mut c = Config::with_style(style);
                            c.paper = paper.clone();
                            c.units.length = length;
                            c.set_angle_unit(angle);
                            // Each combination takes the next size in turn.
                            c.grid.square = squares[n % squares.len()];
                            n += 1;
                            let scenes = sheet::build(&c, "2026-12-22").pages;
                            let pages = read(&sps_export::pdf(&scenes, 1).unwrap());
                            assert_eq!(pages.len(), scenes.len());
                            for (scene, page) in scenes.iter().zip(&pages) {
                                check(scene, page);
                            }
                        }
                    }
                }
            });
        }
    });
}

#[test]
fn saving_ink_keeps_every_size() {
    for &style in Style::ALL {
        let mut c = Config::with_style(style);
        c.export.save_ink = true;
        let scenes = sheet::build(&c, "").pages;
        let pages = read(&sps_export::pdf(&scenes, 1).unwrap());
        check(&scenes[0], &pages[0]);
    }
}

#[test]
fn tiled_pages_are_true_to_size() {
    let mut c = Config::with_style(Style::TallTarget);
    c.options.tall.range = 30;
    c.tile.on = true;
    let scenes = sheet::build(&c, "").pages;
    assert!(scenes.len() > 1);
    let pages = read(&sps_export::pdf(&scenes, 1).unwrap());
    for (scene, page) in scenes.iter().zip(&pages) {
        check(scene, page);
    }
}

/// The committed tall target, measured with nothing but trigonometry.
#[test]
fn golden_tall_target_ticks_are_true() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/golden/tall-target-letter.pdf"
    );
    let scenes = sheet::build(&Config::with_style(Style::TallTarget), "").pages;
    let fresh = sps_export::pdf(&scenes, 1).unwrap();
    if std::env::var_os("SPS_UPDATE_GOLDEN").is_some() {
        std::fs::write(path, &fresh).unwrap();
    }
    let page = &read(&std::fs::read(path).expect("golden file"))[0];
    assert_eq!(page.size, (612.0, 792.0));
    let near = |a: f64, b: f64| (a - b).abs() < LIMIT;
    // Heights of level lines this wide, centred on the page's centre line.
    let level = |wide: f64| {
        let mut y: Vec<f64> = page
            .lines
            .iter()
            .filter(|(a, b)| {
                near(a.1, b.1)
                    && near(a.0.min(b.0), 4.25 - wide / 2.0)
                    && near(a.0.max(b.0), 4.25 + wide / 2.0)
            })
            .map(|l| l.0 .1)
            .collect();
        y.sort_by(f64::total_cmp);
        y
    };
    // Lines 1 in wide: the 5 MOA tick, then the top and bottom of the aim box.
    let wide = level(1.0);
    assert_eq!(wide.len(), 3, "{wide:?}");
    assert!(near(wide[2] - wide[1], 1.0), "the aim box is not 1 in tall");
    let zero = (wide[1] + wide[2]) / 2.0;
    let mut ticks: Vec<f64> = level(0.5)
        .into_iter()
        .chain([wide[0]])
        .map(|y| zero - y)
        .collect();
    ticks.sort_by(f64::total_cmp);
    assert_eq!(ticks.len(), 6);
    for (n, at) in (1..).zip(&ticks) {
        let moa = 3600.0 * (n as f64 / 60.0).to_radians().tan();
        assert!(near(*at, moa), "{n} MOA is at {at} in, not {moa}");
    }

    // A fresh export still draws the same thing.
    let new = &read(&fresh)[0];
    assert_eq!(new.lines.len(), page.lines.len());
    for (a, b) in new.lines.iter().zip(&page.lines) {
        assert!(gap(*a, *b) < 1e-5);
    }
}

#[test]
fn viewers_are_told_not_to_scale() {
    let pdf = sps_export::pdf(&[calibration::sheet(&Paper::default())], 1).unwrap();
    let doc = Document::load_mem(&pdf).unwrap();
    let prefs = doc.catalog().unwrap().get(b"ViewerPreferences").unwrap();
    let prefs = doc.dereference(prefs).unwrap().1.as_dict().unwrap();
    assert_eq!(
        prefs.get(b"PrintScaling").unwrap().as_name().unwrap(),
        b"None"
    );
}

#[test]
fn pages_and_copies_keep_their_own_size() {
    let a = calibration::sheet(&Paper::default());
    let b = calibration::sheet(&Paper {
        size: PaperSize::A4,
        ..Paper::default()
    });
    let pages = read(&sps_export::pdf(&[a.clone(), b.clone()], 2).unwrap());
    assert_eq!(pages.len(), 4);
    for (page, scene) in pages.iter().zip([&a, &b, &a, &b]) {
        check(scene, page);
    }
    assert!(sps_export::pdf(&[], 1).is_err());
}

#[test]
fn png_has_the_right_pixels_and_resolution() {
    let mut cv = Canvas::new("#000000");
    let square = Rect {
        x0: IN,
        y0: IN,
        x1: 2 * IN,
        y1: 2 * IN,
    };
    cv.fill_rect(Role::Aim, square, "#000000");
    let scene = Scene::single(17 * IN / 2, 11 * IN, cv.items);
    for dpi in [150u32, 300, 600] {
        let png = sps_export::png(&scene, dpi).unwrap();
        let word = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap());
        assert_eq!((word(16), word(20)), (dpi * 17 / 2, dpi * 11));
        assert_eq!(&png[37..41], b"pHYs");
        assert_eq!(word(41), (dpi as f64 / 0.0254).round() as u32);
        let map = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
        let row = map.width() * (dpi * 3 / 2);
        let dark: Vec<u32> = (0..map.width())
            .filter(|x| map.pixels()[(row + x) as usize].red() < 128)
            .collect();
        assert_eq!(
            (dark[0], dark.len() as u32),
            (dpi, dpi),
            "1 in square at {dpi} dpi"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Any line, on any page size, of any weight, moved and clipped or not.
    #[test]
    fn any_line_lands_where_it_should(
        (w, h) in (3i64..60, 3i64..60),
        lines in prop::collection::vec((0.0f64..1.0, 0.0f64..1.0, 0.0f64..1.0, 0.0f64..1.0, 50u32..20_000), 1..30),
        (dx, dy) in (-IN..IN, -IN..IN),
        clipped in any::<bool>(),
    ) {
        let (w, h) = (w * IN, h * IN);
        let at = |u: f64, size: Nm| (u * size as f64) as Nm;
        let mut cv = Canvas::new("#000000");
        for (a, b, c, d, weight) in lines {
            let (q, r) = (p(at(a, w), at(b, h)), p(at(c, w), at(d, h)));
            // usvg drops lines with no length.
            if (q.x - r.x).abs().max((q.y - r.y).abs()) > MM {
                cv.line(Role::Tick, q, r, weight);
            }
        }
        let clip = clipped.then_some(Rect { x0: 0, y0: 0, x1: w, y1: h });
        let scene = Scene { w, h, groups: vec![Group { dx, dy, clip, items: cv.items }], parts: Vec::new() };
        let pages = read(&sps_export::pdf(std::slice::from_ref(&scene), 1).unwrap());
        check(&scene, &pages[0]);
    }
}
