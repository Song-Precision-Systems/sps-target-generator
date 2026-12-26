//! Every setting the panels show can be read, typed and nudged.

use sps_core::fields::*;
use sps_core::model::*;
use sps_core::units::*;

fn everything(c: &Config) -> Vec<Field> {
    [
        units(c),
        grid(c),
        paper(c),
        options(c),
        sheet(c),
        card(c),
        export(c),
    ]
    .concat()
}

/// Typing back exactly what a field shows must change nothing.
#[test]
fn every_field_round_trips() {
    for &style in Style::ALL {
        for unit in ["in", "cm", "mm"] {
            let mut c = Config::with_style(style);
            c.tile.on = true;
            c.paper.size = PaperSize::Custom;
            set(&mut c, "/units/length", unit).unwrap();
            for f in everything(&c) {
                let before = everything(&c);
                set(&mut c, &f.id, &f.value).unwrap_or_else(|e| panic!("{}: {e}", f.id));
                assert_eq!(before, everything(&c), "{} in {unit}", f.id);
            }
        }
    }
}

#[test]
fn every_field_can_be_nudged_both_ways() {
    for &style in Style::ALL {
        let start = Config::with_style(style);
        for f in everything(&start) {
            for steps in [1, -1, 10, -10, i64::MAX, i64::MIN] {
                let mut c = start.clone();
                nudge(&mut c, &f.id, steps).unwrap_or_else(|e| panic!("{}: {e}", f.id));
                let mut again = c.clone();
                again.clean();
                assert_eq!(c, again, "{} left an uncleaned value", f.id);
            }
        }
    }
}

#[test]
fn bad_input_changes_nothing() {
    let start = Config::default();
    for (id, bad) in [
        ("/grid/square", "wide"),
        ("/grid/square", "5 pt"),
        ("/grid/divisions", "2.5"),
        ("/grid/divisions", "3 in"),
        ("/ink", "red"),
        ("/ink", "#00000\"/>"),
        ("/style", "nope"),
        ("/paper/margin", "1 moa"),
        ("/stash", "{}"),
        ("/card/fields/99/on", "true"),
        ("/card/fields/0/id", "notes"),
        ("/nothing", "1"),
    ] {
        let mut c = start.clone();
        assert!(set(&mut c, id, bad).is_err(), "{id} took {bad}");
        assert_eq!(c, start);
    }
}

#[test]
fn units_typed_into_a_field_convert() {
    let mut c = Config::default();
    set(&mut c, "/grid/square", "2.5cm").unwrap();
    assert_eq!(c.grid.square, Size::nm(25 * MM));
    set(&mut c, "/grid/square", "0.1 mil").unwrap();
    assert_eq!(c.grid.square, Size::angle(100, AngleUnit::Mil));
    set(&mut c, "/distance", "100 m").unwrap();
    assert_eq!(c.distance, 100 * M);
    set(&mut c, "/options/dots/step", "1/8").unwrap();
    assert_eq!(c.options.dots.step, Some(Size::nm(IN / 8)));
    set(&mut c, "/options/dots/step", "auto").unwrap();
    assert_eq!(c.options.dots.step, None);
    set(&mut c, "/card/fields/2/on", "true").unwrap();
    assert!(c.card.fields[2].on);
}

#[test]
fn nudges_land_on_round_values() {
    let mut c = Config::default();
    nudge(&mut c, "/grid/square", 1).unwrap();
    assert_eq!(c.grid.square, Size::nm(IN * 21 / 20));
    set(&mut c, "/distance", "103").unwrap();
    nudge(&mut c, "/distance", 1).unwrap();
    assert_eq!(c.distance, 110 * YD);
    set(&mut c, "/distance", "103").unwrap();
    nudge(&mut c, "/distance", -1).unwrap();
    assert_eq!(c.distance, 100 * YD);
}

#[test]
fn the_square_note_is_exact() {
    let mut c = Config::default();
    assert_eq!(square_note(&c, 1), ("1 in".into(), "0.955 MOA".into()));
    set(&mut c, "/grid/square", "1 moa").unwrap();
    assert_eq!(square_note(&c, 1), ("1 MOA".into(), "1.0472 in".into()));
}

#[test]
fn card_fields_reorder() {
    let mut c = Config::default();
    reorder(&mut c, FieldId::Wind, FieldId::Date);
    assert_eq!(c.card.fields[0].id, FieldId::Wind);
    assert_eq!(c.card.fields[1].id, FieldId::Date);
    assert_eq!(c.card.fields.len(), FieldId::ALL.len());
}

#[test]
fn file_names_are_safe() {
    let p = Export::default().name;
    assert_eq!(
        file_name(&p, "Sight-In Grid", "100 yd", "2026-12-21"),
        "SPS_Sight-In-Grid_100-yd_2026-12-21"
    );
    assert_eq!(file_name("a/b\\..:c", "", "", ""), "a-b-..-c");
    assert_eq!(file_name(" ", "", "", ""), "SPS_Target");
    assert_eq!(file_name("a. .", "", "", ""), "a");
    for device in ["CON", "nul", "com1.x", "Lpt9"] {
        assert_eq!(file_name(device, "", "", ""), format!("_{device}"));
    }
    assert_eq!(file_name("COM10", "", "", ""), "COM10");
    assert_eq!(file_name(&"x".repeat(300), "", "", "").len(), 150);
}

/// A charge is the same weight whichever unit it is typed or shown in.
#[test]
fn charges_keep_their_weight() {
    let mut c = Config::with_style(Style::LoadDev);
    let start = "/options/load/charge_start";
    set(&mut c, start, "2.7 g").unwrap();
    assert_eq!(c.options.load.charge_start, 41_667);
    set(&mut c, start, "41").unwrap();
    set(&mut c, "/options/load/charge_step", "0.3").unwrap();
    set(&mut c, "/options/load/unit", "g").unwrap();
    assert_eq!(c.options.load.charge_start, 2_657);
    assert_eq!(c.options.load.charge_step, 19);
    set(&mut c, "/options/load/unit", "gr").unwrap();
    assert_eq!(c.options.load.charge_start, 41_000);
    assert_eq!(c.options.load.charge_step, 300);
}

/// Past 90 degrees the length an angle covers starts again from nothing.
#[test]
fn huge_angles_stop_at_the_largest_size() {
    for typed in ["5401 moa", "10801 moa", "10860 moa", "3142.6 mil"] {
        let mut c = Config::default();
        set(&mut c, "/grid/square", typed).unwrap();
        let size = c.grid.square.at(c.distance);
        assert!((LARGEST - IN..=LARGEST).contains(&size), "{typed}: {size}");
    }
}

#[test]
fn a_set_range_never_becomes_automatic() {
    let mut c = Config::with_style(Style::TallTarget);
    set(&mut c, "/options/tall/tick", "0.5 moa").unwrap();
    set(&mut c, "/options/tall/range", "1").unwrap();
    set(&mut c, "/units/angle", "mil").unwrap();
    assert_eq!(c.options.tall.range, 1);
}

#[test]
fn settings_that_do_nothing_are_not_shown() {
    let ids = |c: &Config| -> Vec<String> { options(c).into_iter().map(|f| f.id).collect() };
    let mut c = Config::with_style(Style::Blank);
    assert_eq!(ids(&c), ["/ink"]);
    set(&mut c, "/grid/extent", "target").unwrap();
    assert!(ids(&c).contains(&"/layout/rows".into()));
    let c = Config::with_style(Style::DotDrill);
    assert!(ids(&c).contains(&"/aim/shape".into()));
    assert!(!ids(&c).contains(&"/aim/weight".into()));
}

#[test]
fn switching_angle_units_back_restores_every_value() {
    for &style in Style::ALL {
        let mut c = Config::with_style(style);
        set(&mut c, "/options/tall/range", "15").unwrap();
        let start = serde_json::to_value(&c).unwrap();
        for unit in ["mil", "moa", "iphy", "mil", "iphy", "moa"] {
            set(&mut c, "/units/angle", unit).unwrap();
        }
        assert_eq!(serde_json::to_value(&c).unwrap(), start, "{style:?}");

        // A value changed in between is kept; the others still go back.
        set(&mut c, "/units/angle", "mil").unwrap();
        set(&mut c, "/options/box/size", "2 mil").unwrap();
        set(&mut c, "/distance", "200").unwrap();
        set(&mut c, "/units/angle", "moa").unwrap();
        assert_eq!(c.options.box_test.size, Size::angle(7000, AngleUnit::Moa));
        assert_eq!(c.options.tall.tick, Size::angle(1000, AngleUnit::Moa));
        assert_eq!(c.distance, 200 * YD);
    }
}

#[test]
fn counts_are_automatic_until_typed() {
    for (style, id) in [
        (Style::DotDrill, "/layout/rows"),
        (Style::DotDrill, "/layout/cols"),
        (Style::MultiBull, "/options/bull/count"),
        (Style::Steel, "/options/steel/per_row"),
        (Style::PlateRack, "/options/rack/per_row"),
    ] {
        let mut c = Config::with_style(style);
        let shown = |c: &Config| {
            let f = options(c).into_iter().find(|f| f.id == id).unwrap();
            (f.value, f.empty)
        };
        assert_eq!(shown(&c), ("Auto".into(), "Auto"), "{id}");
        set(&mut c, id, "4").unwrap();
        assert_eq!(shown(&c).0, "4");
        set(&mut c, id, "").unwrap();
        assert_eq!(shown(&c).0, "Auto");
    }
}

#[test]
fn summaries_show_the_real_count() {
    let line = |c: &Config, s: Style| summary(c, s, &count(c, s));
    let mut c = Config::with_style(Style::DotDrill);
    assert_eq!(line(&c, Style::DotDrill), "9 dots, 1 to 0.5 in");
    assert_eq!(line(&c, Style::MultiBull), "5 bulls");
    assert_eq!(line(&c, Style::Steel), "6 plates, 3 distances");
    assert_eq!(line(&c, Style::PlateRack), "20 plates, 4 distances");
    set(&mut c, "/layout/cols", "1").unwrap();
    assert_eq!(line(&c, Style::DotDrill), "3 dots, 1 to 0.5 in");
    // Tiles and paper count for the styles that are not on show too.
    for s in Style::ALL {
        set(&mut c, "/style", &s.key()).unwrap();
        set(&mut c, "/tile/on", "true").unwrap();
        let built = sps_core::sheet::build(&c, "").count;
        assert_eq!(count(&c, *s), built, "{s:?}");
        let mut other = c.clone();
        set(&mut other, "/style", "blank").unwrap();
        assert_eq!(count(&other, *s), built, "{s:?} from elsewhere");
    }
}

/// The arrow keys carry on from the number on the sheet.
#[test]
fn automatic_counts_nudge_from_what_is_shown() {
    for (style, id, shown) in [
        (Style::DotDrill, "/layout/rows", 3),
        (Style::AimGrid, "/layout/cols", 3),
        (Style::MultiBull, "/options/bull/count", 5),
        (Style::PlateRack, "/options/rack/per_row", 5),
    ] {
        for by in [1, -1, -10] {
            let mut c = Config::with_style(style);
            nudge(&mut c, id, by).unwrap();
            let f = options(&c).into_iter().find(|f| f.id == id).unwrap();
            assert_eq!(f.value, (shown + by).max(1).to_string(), "{id} {by}");
        }
    }
}

/// The info icons have something plain to say about everything.
#[test]
fn everything_is_explained() {
    let mut said: Vec<(String, &str)> = Vec::new();
    for &style in Style::ALL {
        for kind in [LadderKind::Charge, LadderKind::Seating] {
            for format in [Format::Pdf, Format::Png] {
                let mut c = Config::with_style(style);
                c.tile.on = true;
                c.options.sight.zero = true;
                c.paper.size = PaperSize::Custom;
                c.layout.auto_centre = false;
                c.options.load.kind = kind;
                c.export.format = format;
                said.extend(everything(&c).into_iter().map(|f| (f.id, f.help)));
            }
        }
        said.push((style.key(), sps_core::help::style(style)));
    }
    for &id in FieldId::ALL {
        said.push((id.key(), sps_core::help::card(id)));
    }
    for (id, help) in said {
        assert!(help.ends_with('.'), "{id} is not explained: {help:?}");
        assert!(help.len() <= 150, "{id} says too much: {help}");
        assert!(!help.contains("//"), "{id}: {help}");
    }
}
