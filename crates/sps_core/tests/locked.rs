//! The locked reference sheets: what every style measures on every paper, to
//! the nanometre. A change that moves, resizes or adds anything fails here, and
//! a release is not built until the new measurements are saved on purpose:
//!
//!     SPS_UPDATE_LOCKED=1 cargo test -p sps_core --test locked
//!
//! Each line of a sheet is one kind of shape: how many there are, the box
//! around them all in nanometres, and a fingerprint of every single position,
//! size and line weight.

use sps_core::fields::set;
use sps_core::model::*;
use sps_core::scene::*;
use sps_core::sheet;
use sps_core::units::*;
use std::fmt::Write;
use std::path::Path;

/// One change at a time from the sheet a style starts with. Those that don't
/// belong to a style must leave its sheet as it was.
const CHANGES: &[(&str, &str)] = &[
    ("/distance", "25"),
    ("/grid/style", "dotted_minor"),
    ("/grid/style", "dots"),
    ("/grid/style", "crosses"),
    ("/grid/style", "edge_ticks"),
    ("/grid/style", "none"),
    ("/grid/square", "0.7 in"),
    ("/grid/square", "1 cm"),
    ("/grid/divisions", "4"),
    ("/grid/major_every", "3"),
    ("/grid/extent", "target"),
    ("/grid/edge", "division"),
    ("/grid/edge", "square"),
    ("/paper/margin", "0.25 in"),
    ("/layout/rows", "2"),
    ("/layout/cols", "2"),
    ("/layout/spacing_x", "2 in"),
    ("/layout/spacing_y", "2 in"),
    ("/layout/snap", "false"),
    ("/layout/numbering", "true"),
    ("/layout/numbering", "false"),
    ("/layout/custom", "true"),
    ("/layout/line_weight", "3"),
    ("/layout/text_size", "12"),
    ("/aim/shape", "diamond"),
    ("/aim/shape", "dot"),
    ("/aim/shape", "square"),
    ("/aim/shape", "cross"),
    ("/aim/shape", "ring"),
    ("/aim/shape", "none"),
    ("/aim/size", "0.5 in"),
    ("/aim/size", "2 MOA"),
    ("/aim/weight", "3"),
    ("/aim/filled", "true"),
    ("/aim/dot", "0.2 in"),
    ("/aim/centre/shape", "ring"),
    ("/aim/centre/size", "1.5 in"),
    ("/options/sight/fill", "false"),
    ("/options/sight/cross", "false"),
    ("/options/dots/smallest", "0.25 in"),
    ("/options/dots/order", "each_dot"),
    ("/options/dots/order", "each_row_up"),
    ("/options/dots/order", "each_dot_up"),
    ("/options/dots/number_side", "above"),
    ("/options/load/kind", "seating"),
    ("/options/load/bull", "0.75 in"),
    ("/options/load/rings", "3"),
    ("/options/load/label_side", "above"),
    ("/options/tall/tick", "0.2 MIL"),
    ("/options/tall/line_height", "0.5 in"),
    ("/options/box/size", "3 MOA"),
    ("/options/box/start", "top_right"),
    ("/options/box/turn", "counter"),
    ("/options/bull/count", "4"),
    ("/options/bull/pattern", "grid"),
    ("/options/bull/pattern", "diamond"),
    ("/options/bull/pattern", "row"),
    ("/options/bull/outer", "2 in"),
    ("/options/bull/rings", "5"),
    ("/options/ladder/tick", "0.2 MIL"),
    ("/options/ladder/halves", "false"),
    ("/options/ladder/horizontal", "false"),
    ("/options/steel/shape", "gong"),
    ("/options/steel/shape", "square"),
    ("/options/steel/shape", "diamond"),
    ("/options/steel/plate", "2 in"),
    ("/options/rack/shape", "torso"),
    ("/options/rack/shape", "square"),
    ("/options/rack/shape", "diamond"),
    ("/options/rack/plate", "4 in"),
    ("/tile/on", "true"),
    ("/sheet/scale_bars", "false"),
    ("/sheet/scale_note", "false"),
    ("/sheet/small_note", "true"),
    ("/sheet/crop_marks", "true"),
    ("/card/on", "false"),
    ("/export/save_ink", "true"),
];

/// FNV-1a. Written out here so that it can never change.
struct Print(u64);

impl Print {
    fn bytes(&mut self, b: &[u8]) {
        for b in b {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    fn nums(&mut self, v: &[Nm]) {
        v.iter().for_each(|n| self.bytes(&n.to_le_bytes()));
    }
}

/// All shapes of one kind on a page.
struct Kind {
    name: String,
    count: usize,
    around: Rect,
    print: Print,
}

fn measure(kind: &mut Kind, i: &Item) {
    let print = &mut kind.print;
    print.nums(&[i.weight.into(), i.fill.is_some().into(), i.dotted.into()]);
    if let Some(d) = i.dash {
        print.nums(&[d.on, d.off, d.skip]);
    }
    match &i.shape {
        Shape::Line(a, b) => print.nums(&[a.x, a.y, b.x, b.y]),
        Shape::Rect(r) => print.nums(&[r.x0, r.y0, r.x1, r.y1]),
        Shape::Circle(c, size) | Shape::Logo(c, size) => print.nums(&[c.x, c.y, *size]),
        Shape::Poly(v) => {
            print.nums(&[v.len() as Nm]);
            v.iter().for_each(|q| print.nums(&[q.x, q.y]));
        }
        Shape::Text {
            at,
            outline,
            text,
            size,
        } => {
            print.nums(&[at.x, at.y, *size, outline.width, text.len() as Nm]);
            print.bytes(text.as_bytes());
            let mut letters = String::new();
            outline.write(&mut letters, 0, 0);
            print.bytes(letters.as_bytes());
        }
    }
    kind.count += 1;
    kind.around = kind.around.union(i.bounds());
}

fn box_of(r: Rect) -> String {
    format!("{} {} {} {}", r.x0, r.y0, r.x1, r.y1)
}

fn write_pages(out: &mut String, pages: &[Scene]) {
    for (n, page) in pages.iter().enumerate() {
        writeln!(out, "  page {} is {} x {}", n + 1, page.w, page.h).unwrap();
        for g in &page.groups {
            if g.dx != 0 || g.dy != 0 || g.clip.is_some() {
                let clip = g.clip.map_or("none".into(), box_of);
                writeln!(out, "  moved {} {}, cut to {clip}", g.dx, g.dy).unwrap();
            }
            let mut kinds: Vec<Kind> = Vec::new();
            for i in &g.items {
                let shape = match i.shape {
                    Shape::Line(..) => "line",
                    Shape::Rect(_) => "rect",
                    Shape::Circle(..) => "circle",
                    Shape::Poly(_) => "poly",
                    Shape::Text { .. } => "text",
                    Shape::Logo(..) => "logo",
                };
                let name = format!("{:?} {shape}", i.role);
                let at = kinds.iter().position(|k| k.name == name);
                let at = at.unwrap_or_else(|| {
                    kinds.push(Kind {
                        name,
                        count: 0,
                        around: i.bounds(),
                        print: Print(0xcbf2_9ce4_8422_2325),
                    });
                    kinds.len() - 1
                });
                measure(&mut kinds[at], i);
            }
            for k in kinds {
                let around = box_of(k.around);
                writeln!(
                    out,
                    "  {} x{}: {around} #{:016x}",
                    k.name, k.count, k.print.0
                )
                .unwrap();
            }
        }
    }
}

fn pages_of(c: &Config) -> String {
    let mut out = String::new();
    write_pages(&mut out, &sheet::build(c, "2026-12-27").pages);
    out
}

fn papers() -> impl Iterator<Item = Paper> {
    PaperSize::ALL.iter().flat_map(|&size| {
        Orientation::ALL.iter().map(move |&orientation| Paper {
            size,
            orientation,
            ..Paper::default()
        })
    })
}

fn name_of(paper: &Paper) -> String {
    format!("{} {}", paper.size.key(), paper.orientation.key())
}

fn style_sheets(style: Style) -> String {
    let mut out = String::new();
    for paper in papers() {
        for (units, length, angle) in [
            ("in moa", LengthUnit::In, AngleUnit::Moa),
            ("cm mil", LengthUnit::Cm, AngleUnit::Mil),
            ("mm iphy", LengthUnit::Mm, AngleUnit::Iphy),
        ] {
            let mut c = Config::with_style(style);
            c.paper = paper.clone();
            c.units.length = length;
            c.set_angle_unit(angle);
            writeln!(out, "{} {units}", name_of(&paper)).unwrap();
            out += &pages_of(&c);
        }
    }
    let start = Config::with_style(style);
    let first = pages_of(&start);
    for (id, to) in CHANGES {
        let mut c = start.clone();
        writeln!(out, "{id} = {to}").unwrap();
        // A style without separate targets has no custom layout, for one.
        match set(&mut c, id, to) {
            Err(_) => out += "  not for this style\n",
            Ok(()) => match pages_of(&c) {
                same if same == first => out += "  no change\n",
                other => out += &other,
            },
        }
    }
    out
}

/// The first line that differs, with the sheet it is on.
fn difference(saved: &str, now: &str) -> Option<String> {
    if saved == now {
        return None;
    }
    let (mut a, mut b) = (saved.lines(), now.lines());
    let mut on = "";
    loop {
        let (was, is) = (a.next(), b.next());
        if was != is || was.is_none() {
            let text = |l: Option<&str>| l.unwrap_or("nothing").trim().to_string();
            return Some(format!(
                "{on}\n    locked: {}\n    now:    {}",
                text(was),
                text(is)
            ));
        }
        on = was.filter(|l| !l.starts_with(' ')).unwrap_or(on);
    }
}

/// Compares with the saved file, or saves it when told to.
fn check(name: &str, now: &str) -> Option<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/locked")
        .join(format!("{name}.txt"));
    if std::env::var_os("SPS_UPDATE_LOCKED").is_some() {
        std::fs::write(&path, now).unwrap();
    }
    let saved = std::fs::read_to_string(&path).unwrap_or_default();
    difference(&saved, now).map(|d| format!("{name}: {d}"))
}

#[test]
fn every_sheet_measures_what_was_locked() {
    let mut wrong: Vec<String> = std::thread::scope(|threads| {
        let all: Vec<_> = Style::ALL
            .iter()
            .map(|&s| threads.spawn(move || check(&s.key(), &style_sheets(s))))
            .collect();
        all.into_iter().filter_map(|t| t.join().unwrap()).collect()
    });
    let mut rulers = String::new();
    for paper in papers() {
        writeln!(rulers, "{}", name_of(&paper)).unwrap();
        write_pages(&mut rulers, &[sps_core::calibration::sheet(&paper)]);
    }
    wrong.extend(check("calibration", &rulers));
    assert!(
        wrong.is_empty(),
        "these sheets no longer measure what was locked. If that is on purpose, \
         save them as the top of tests/locked.rs says.\n{}",
        wrong.join("\n")
    );
}

/// The smallest possible mistake, one nanometre, on every kind of shape.
#[test]
fn one_nanometre_is_noticed() {
    let mut kinds = Vec::new();
    for &style in Style::ALL {
        let page = sheet::build(&Config::with_style(style), "").pages.remove(0);
        let text = |s: &Scene| {
            let mut out = String::new();
            write_pages(&mut out, std::slice::from_ref(s));
            out
        };
        let was = text(&page);
        for (g, group) in page.groups.iter().enumerate() {
            for (n, i) in group.items.iter().enumerate() {
                let kind = (i.role, std::mem::discriminant(&i.shape));
                if kinds.contains(&kind) {
                    continue;
                }
                kinds.push(kind);
                let mut off = page.clone();
                match &mut off.groups[g].items[n].shape {
                    Shape::Line(a, _) => a.x += 1,
                    Shape::Rect(r) => r.x1 += 1,
                    Shape::Circle(_, size) | Shape::Logo(_, size) => *size += 1,
                    Shape::Poly(v) => v[0].y += 1,
                    Shape::Text { at, .. } => at.x += 1,
                }
                assert!(difference(&was, &text(&off)).is_some(), "{:?}", i.role);
            }
        }
    }
    assert!(kinds.len() > 15, "only {} kinds", kinds.len());
}
