//! Checks on the settings model, units and drawing code.

use proptest::prelude::*;
use sps_core::model::*;
use sps_core::scene::*;
use sps_core::text::{Font, PT};
use sps_core::units::*;

#[test]
fn paper_sizes_are_exact_and_even() {
    for (size, w, h) in [
        (PaperSize::Letter, 215_900_000, 279_400_000),
        (PaperSize::Legal, 215_900_000, 355_600_000),
        (PaperSize::Tabloid, 279_400_000, 431_800_000),
        (PaperSize::A4, 210_000_000, 297_000_000),
        (PaperSize::A3, 297_000_000, 420_000_000),
    ] {
        let mut paper = Paper {
            size,
            ..Paper::default()
        };
        assert_eq!(paper.dims(), (w, h), "{size:?}");
        assert_eq!((w % 2, h % 2), (0, 0));
        paper.orientation = Orientation::Landscape;
        assert_eq!(paper.dims(), (h, w), "{size:?} landscape");
    }
}

#[test]
fn every_style_survives_cleaning_and_json() {
    for &style in Style::ALL {
        let start = Config::with_style(style);
        let mut cleaned = start.clone();
        cleaned.clean();
        assert_eq!(
            cleaned, start,
            "defaults for {style:?} must already be valid"
        );
        let json = serde_json::to_string(&start).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), start);
    }
}

#[test]
fn old_or_empty_settings_load_with_defaults() {
    let c: Config = serde_json::from_str("{}").unwrap();
    assert_eq!(c, Config::default());
    let mut c: Config =
        serde_json::from_str(r#"{"card":{"fields":[{"id":"notes","on":true}]}}"#).unwrap();
    c.clean();
    assert_eq!(c.card.fields.len(), FieldId::ALL.len());
}

#[test]
fn switching_styles_loses_nothing() {
    let mut c = Config::default();
    c.grid.square = Size::nm(CM);
    c.aim.size = Size::nm(2 * IN);
    let before = (c.grid.clone(), c.layout.clone(), c.aim.clone());
    for &s in Style::ALL {
        c.switch_style(s);
        assert_eq!(c.style, s);
    }
    c.switch_style(Style::SightIn);
    assert_eq!((c.grid, c.layout, c.aim), before);
}

#[test]
fn unsafe_colours_are_replaced() {
    for bad in ["red", "#fff", "#00000g", "\"/><script>", "", "#0000\u{e9}"] {
        let mut c = Config {
            ink: bad.into(),
            ..Config::default()
        };
        c.clean();
        assert_eq!(c.ink, "#000000", "{bad:?}");
    }
}

#[test]
fn angle_units_switch_to_round_numbers() {
    let mut c = Config::with_style(Style::TallTarget);
    c.set_angle_unit(AngleUnit::Mil);
    assert_eq!(c.grid.square, Size::angle(200, AngleUnit::Mil));
    assert_eq!(c.options.tall.tick, Size::angle(200, AngleUnit::Mil));
    // Fixed lengths are left alone.
    assert_eq!(c.aim.size, Size::nm(IN));
}

#[test]
fn a_one_inch_square_is_1000_units_whatever_its_line_weight() {
    for weight in [50, 1000, 20_000] {
        let mut cv = Canvas::new("#000000");
        cv.rect(
            Role::Aim,
            Rect {
                x0: IN,
                y0: IN,
                x1: 2 * IN,
                y1: 2 * IN,
            },
            weight,
        );
        let svg = Scene::single(17 * IN / 2, 11 * IN, cv.items).to_svg();
        assert!(
            svg.contains("M1000 1000L2000 1000L2000 2000L1000 2000Z"),
            "{svg}"
        );
        assert!(
            svg.contains(r#"width="8.5in" height="11in" viewBox="0 0 8500 11000""#),
            "{svg}"
        );
    }
}

#[test]
fn text_is_outlined_and_centred() {
    for font in [Font::Display, Font::Label, Font::Mono] {
        let mut cv = Canvas::new("#000000");
        let w = cv.text(
            Role::Label,
            p(4 * IN, IN),
            Anchor::Middle,
            font,
            10 * PT,
            50,
            "SQ 1 IN = 0.955 MOA",
        );
        assert!(w > IN / 2, "{font:?} has no width");
        let b = cv.items[0].bounds();
        assert!((b.x0 + b.x1 - 8 * IN).abs() <= 1, "{font:?} is off centre");
        let svg = Scene::single(8 * IN, 2 * IN, cv.items).to_svg();
        assert!(!svg.contains("<text"));
    }
}

proptest! {
    #[test]
    fn subtend_and_measure_are_inverses(v in 0.01f64..60.0, yards in 10i64..2000) {
        for unit in [AngleUnit::Moa, AngleUnit::Mil, AngleUnit::Iphy] {
            let d = yards * YD;
            let length = unit.subtend(v, d).round() as Nm;
            prop_assert!((unit.measure(length, d) - v).abs() < 1e-5);
        }
    }

    #[test]
    fn typed_sizes_are_exact(thou in 1i64..100_000) {
        let text = format!("{}.{:03} in", thou / 1000, thou % 1000);
        prop_assert_eq!(parse_size(&text, Size::nm(IN), LengthUnit::Mm).unwrap(), Size::thou(thou));
        let text = format!("{}.{:03} mm", thou / 1000, thou % 1000);
        prop_assert_eq!(parse_size(&text, Size::nm(IN), LengthUnit::In).unwrap(), Size::nm(thou * 1000));
    }

    #[test]
    fn parser_never_panics(s in "\\PC{0,40}") {
        let _ = parse_quantity(&s);
        let _ = parse_length(&s, IN);
    }

    #[test]
    fn cleaning_twice_changes_nothing(nm in any::<i64>(), micro in any::<i64>(), n in any::<i64>(), d in any::<i64>()) {
        let mut c = Config { distance: d, ..Config::default() };
        c.grid.square = Size::nm(nm);
        c.aim.size = Size::Angle { micro, unit: AngleUnit::Moa };
        c.layout.rows = n;
        c.paper.margin = nm;
        c.paper.size = PaperSize::Custom;
        c.paper.width = n;
        c.clean();
        let once = c.clone();
        c.clean();
        prop_assert_eq!(c, once);
    }
}

/// Settings saved by the version before counts could be automatic. Numbers
/// nobody had changed become automatic; the others stay.
#[test]
fn old_counts_are_kept_unless_never_changed() {
    let old = include_str!("saved/before-automatic-counts.json");
    let mut c: Config = serde_json::from_str(old).unwrap();
    let read = c.clone();
    c.clean();
    assert_eq!(c, read, "old settings must still be valid");
    assert_eq!((c.style, c.distance), (Style::DotDrill, 200 * YD));
    assert_eq!((c.layout.rows, c.layout.cols), (0, 0));
    assert_eq!(c.options.bull.count, 0);
    assert_eq!(c.options.rack.per_row, 7);
    let counts = |s: Style| (c.stash[&s].layout.rows, c.stash[&s].layout.cols);
    assert_eq!(counts(Style::LoadDev), (2, 4));
    assert_eq!(counts(Style::AimGrid), (0, 0));
    assert_eq!(counts(Style::SightIn), (0, 0));

    // Once saved again, the same number means what it says.
    (c.layout.rows, c.layout.cols, c.options.bull.count) = (3, 3, 5);
    let saved = serde_json::to_string(&c).unwrap();
    assert_eq!(serde_json::from_str::<Config>(&saved).unwrap(), c);
}
