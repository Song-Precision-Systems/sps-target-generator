//! Checks on what actually reaches the paper: characters and data card text.

use sps_core::card;
use sps_core::fields;
use sps_core::model::*;
use sps_core::page;
use sps_core::scene::*;
use sps_core::sheet;
use sps_core::text::Font;
use sps_core::units::IN;

#[test]
fn fonts_cover_everything_a_sheet_prints() {
    let list = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/data/cartridges.json");
    let mut words: Vec<String> =
        serde_json::from_str(&std::fs::read_to_string(list).unwrap()).unwrap();
    assert!(words.len() > 20);
    let sheet = Sheet::default();
    words.extend([
        page::NAME.into(),
        sheet.footer_note,
        "0123456789.,:=%@+-/()\"'".into(),
    ]);
    words.extend(Style::ALL.iter().map(|s| s.label().to_string()));
    words.extend(FieldId::ALL.iter().map(|s| s.label().to_string()));
    words.push("in cm mm yd m ft MOA MIL IPHY gr g".into());
    for font in [Font::Display, Font::Label, Font::Mono] {
        for w in &words {
            for c in w.chars().chain(w.to_uppercase().chars()) {
                assert!(font.has(c), "{font:?} cannot draw {c:?} in {w:?}");
            }
        }
    }
}

#[test]
fn long_card_entries_stay_inside_their_box() {
    let mut c = Config::default();
    for f in &mut c.card.fields {
        f.on = true;
        f.value = "A very long entry that cannot possibly fit in one box on the card".repeat(3);
    }
    let mut cv = Canvas::new("#000000");
    let w = 15 * IN / 2;
    card::draw(&mut cv, &c, IN / 2, IN, w, "2026-12-21");
    let of = |text: bool| -> Vec<Rect> {
        cv.items
            .iter()
            .filter(|i| matches!(i.shape, Shape::Text { .. }) == text)
            .map(Item::bounds)
            .collect()
    };
    let boxes = of(false);
    assert_eq!(boxes.len(), FieldId::ALL.len());
    for t in of(true) {
        assert!(boxes.iter().any(|b| b.contains(&t)), "{t:?} leaves its box");
    }
    let all = boxes.into_iter().reduce(Rect::union).unwrap();
    assert_eq!((all.x0, all.w(), all.h()), (IN / 2, w, card::height(&c)));
}

#[test]
fn calibration_text_never_overlaps_or_leaves_the_page() {
    let mut papers = vec![
        (4 * IN, 5 * IN),
        (3 * IN, 3 * IN),
        (6 * IN, 9 * IN),
        (20 * IN, 30 * IN),
    ];
    papers.extend([(17 * IN / 2, 11 * IN), (11 * IN, 17 * IN / 2)]);
    for (width, height) in papers {
        let paper = Paper {
            size: PaperSize::Custom,
            width,
            height,
            ..Paper::default()
        };
        let mut c = Config {
            paper,
            ..Config::default()
        };
        c.clean();
        let scene = sps_core::calibration::sheet(&c.paper);
        let page = Rect {
            x0: 0,
            y0: 0,
            x1: scene.w,
            y1: scene.h,
        };
        let text: Vec<Rect> = scene.groups[0]
            .items
            .iter()
            .filter(|i| matches!(i.shape, Shape::Text { .. }))
            .map(Item::bounds)
            .collect();
        for (n, a) in text.iter().enumerate() {
            assert!(
                page.contains(a),
                "{width} x {height}: {a:?} leaves the page"
            );
            for b in &text[n + 1..] {
                assert!(!a.touches(b), "{width} x {height}: {a:?} meets {b:?}");
            }
        }
    }
}

/// Rulers, squares and centred text are balanced about the page's centre
/// line, to the nanometre, on every paper, both ways up, at every margin.
#[test]
fn calibration_sheet_is_symmetrical() {
    use sps_core::model::Orientation;
    use sps_core::scene::Rect;
    for &size in PaperSize::ALL {
        for &orientation in Orientation::ALL {
            for margin in [0, IN / 4, IN / 2, IN] {
                let paper = Paper {
                    size,
                    orientation,
                    margin,
                    ..Paper::default()
                };
                let (w, _) = paper.dims();
                let s = sps_core::calibration::sheet(&paper);
                let name = format!("{size:?} {orientation:?} {margin}");
                for role in [Role::ScaleIn, Role::ScaleMm] {
                    let all: Vec<Rect> = s.role(role).iter().map(|i| i.bounds()).collect();
                    // The ruler across the top: every tick has a twin.
                    let base = all.iter().find(|r| r.h() == 0).expect("a ruler");
                    assert_eq!(base.x0 + base.x1, w, "{name}");
                    let ticks: Vec<_> = all
                        .iter()
                        .filter(|r| r.w() == 0 && r.y1 == base.y0)
                        .collect();
                    for t in &ticks {
                        assert!(
                            ticks.iter().any(|o| o.x0 == w - t.x0 && o.y0 == t.y0),
                            "{name}: tick at {} has no twin",
                            t.x0
                        );
                    }
                    for r in all.iter().filter(|r| r.w() > 0 && r.w() == r.h()) {
                        assert_eq!(r.centre().x, w / 2, "{name}");
                    }
                }
                // The two side rulers share one centre.
                let middle = |x: i64| {
                    [Role::ScaleIn, Role::ScaleMm]
                        .iter()
                        .flat_map(|r| s.role(*r))
                        .map(|i| i.bounds())
                        .filter(|b| b.w() == 0 && b.x0 == x && b.h() > IN / 4)
                        .map(|b| b.y0 + b.y1)
                        .collect::<Vec<_>>()
                };
                let m = margin.max(IN / 4);
                let sides = [middle(m), middle(w - m)].concat();
                assert!(sides.windows(2).all(|p| p[0] == p[1]), "{name}: {sides:?}");
            }
        }
    }
}

/// Words are set apart by commas and space, on sheets and in the settings.
#[test]
fn nothing_is_split_by_slashes() {
    let mut seen = 0;
    let mut check = |s: &str| {
        seen += 1;
        assert!(!s.contains("//"), "{s}");
    };
    for &style in Style::ALL {
        for tile in [false, true] {
            let mut c = Config::with_style(style);
            c.tile.on = tile;
            for s in sheet::build(&c, "").pages {
                for i in s.groups.iter().flat_map(|g| &g.items) {
                    if let Shape::Text { text, .. } = &i.shape {
                        check(text);
                    }
                }
            }
            check(&fields::summary(&c, style, &fields::count(&c, style)));
        }
    }
    PaperSize::ALL.iter().for_each(|p| check(p.label()));
    assert!(seen > 500);
}

/// The logo and name can't be turned off, renamed or crowded out, even by
/// settings saved when they could be.
#[test]
fn the_brand_is_on_every_target() {
    for f in ["header", "logo", "brand"] {
        assert!(fields::set(&mut Config::default(), &format!("/sheet/{f}"), "").is_err());
    }
    let mark = |s: &Scene| format!("{:?}", s).matches("Logo(").count();
    for &style in Style::ALL {
        for width in [3 * IN, 4 * IN, 17 * IN / 2, 60 * IN] {
            for title in ["", "A title much too long for the space beside the name"] {
                let mut saved = serde_json::to_value(Config::with_style(style)).unwrap();
                saved["sheet"]["header"] = false.into();
                saved["sheet"]["logo"] = false.into();
                saved["sheet"]["brand"] = "Other".into();
                let mut c: Config = serde_json::from_value(saved).unwrap();
                c.paper.size = PaperSize::Custom;
                (c.paper.width, c.paper.height) = (width, 11 * IN);
                if width == 3 * IN {
                    c.paper.margin = width / 4;
                }
                c.sheet.title = title.into();
                let s = &sheet::build(&c, "").pages[0];
                let edge = width - c.paper.margin.min(width / 4);
                let names: Vec<_> = s
                    .role(Role::Header)
                    .into_iter()
                    .filter(|i| matches!(&i.shape, Shape::Text { text, .. } if text == page::NAME))
                    .collect();
                assert_eq!((names.len(), mark(s)), (1, 1), "{style:?} {width}");
                for i in s.role(Role::Header) {
                    assert!(i.bounds().x1 <= edge, "{style:?} {width} {title:?}");
                }
            }
        }
    }
}

/// The title and the distance can each be left out; the name always stays.
#[test]
fn the_title_and_distance_can_be_turned_off() {
    for (title, distance, want) in [
        (true, true, Some("SIGHT-IN GRID, 100 YD")),
        (true, false, Some("SIGHT-IN GRID")),
        (false, true, Some("100 YD")),
        (false, false, None),
    ] {
        let mut c = Config::with_style(Style::SightIn);
        (c.sheet.show_title, c.sheet.show_distance) = (title, distance);
        c.sheet.scale_note = false;
        c.sheet.footer_note = String::new();
        let s = &sheet::build(&c, "").pages[0];
        let words: Vec<_> = s
            .role(Role::Header)
            .into_iter()
            .filter_map(|i| match &i.shape {
                Shape::Text { text, .. } => Some(&**text),
                _ => None,
            })
            .collect();
        let all: Vec<_> = std::iter::once(page::NAME).chain(want).collect();
        assert_eq!(words, all);
    }
}

/// The title and distance sit on the sheet's centre line, to the nanometre,
/// or halfway between the name and the scale note where those are in the way.
#[test]
fn the_title_is_centred() {
    let mut on_centre = 0;
    for &style in Style::ALL {
        for &size in PaperSize::ALL {
            for margin in [0, IN / 4, IN / 2] {
                // 4 is a long title of the user's own.
                for shown in 1..5 {
                    for note in [false, true] {
                        let mut c = Config::with_style(style);
                        c.paper.size = size;
                        c.paper.margin = margin;
                        c.sheet.show_title = shown != 2;
                        c.sheet.show_distance = shown != 1;
                        if shown == 4 {
                            c.sheet.title = "Zero check, cold barrel".into();
                        }
                        c.sheet.scale_note = note;
                        c.sheet.footer_note = String::new();
                        let s = &sheet::build(&c, "").pages[0];
                        let words: Vec<Rect> = s
                            .role(Role::Header)
                            .into_iter()
                            .filter(|i| matches!(i.shape, Shape::Text { .. }))
                            .map(|i| i.bounds())
                            .collect();
                        let name = format!("{style:?} {size:?} {margin} {shown} {note}");
                        // On small paper a long title leaves no room for the note.
                        assert!(words.len() == 3 || !note || shown == 4, "{name}");
                        let title = words[words.len() - 1];
                        let end = match words.len() {
                            3 => words[1].x0,
                            _ => c.paper.dims().0 - margin,
                        };
                        let (left, right) = (title.x0 - words[0].x1, end - title.x1);
                        assert!(left >= IN / 8 && right >= 0, "{name}: {left} {right}");
                        let off = (title.x0 + title.x1 - c.paper.dims().0).abs();
                        if off <= 1 {
                            on_centre += 1;
                        } else {
                            assert!((left - right).abs() <= 2, "{name}: {left} {right}");
                        }
                        // Every target's own title has room in the middle.
                        assert!(off <= 1 || shown == 4, "{name}: {off}");
                    }
                }
            }
        }
    }
    assert!(on_centre > 500, "{on_centre}");
}
