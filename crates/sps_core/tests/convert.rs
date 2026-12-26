//! The converter: right at every distance, and the same both ways.

use sps_core::convert::{read, rows};
use sps_core::model::Config;
use sps_core::units::*;

fn at(distance: Nm) -> Config {
    Config {
        distance,
        ..Config::default()
    }
}

fn list(c: &Config, text: &str) -> Vec<String> {
    let size = read(text, Size::nm(IN), c).unwrap();
    rows(size, c).into_iter().map(|r| r.value).collect()
}

#[test]
fn known_sizes_come_out_right() {
    let c = at(100 * YD);
    let moa = ["1.0472", "26.6", "1", "0.291", "1.047", "4", "2.9"];
    assert_eq!(list(&c, "1 moa")[..7], moa);
    assert_eq!(list(&c, "1 moa")[7], "91.44 m, 300 ft");
    let mil = ["3.6", "91.44", "3.438", "1", "3.6", "13.8", "10"];
    assert_eq!(list(&c, "1 mil")[..7], mil);
    let inch = ["1", "25.4", "0.955", "0.278", "1", "3.8", "2.8"];
    assert_eq!(list(&c, "1")[..7], inch);
    // A mil is a thousandth of the distance, in any unit.
    assert_eq!(list(&at(100 * M), "0.1 mil")[1], "10");
    // Real trigonometry: atan(1 / 36), which is not quite 1 in 36.
    assert_eq!(list(&at(YD), "1 in")[2], "95.468");
}

/// Converting an answer back gives what was typed, at every distance.
#[test]
fn it_goes_both_ways() {
    for yards in [1, 25, 50, 100, 333, 1000, 5000] {
        let d = yards * YD;
        for unit in [AngleUnit::Moa, AngleUnit::Mil, AngleUnit::Iphy] {
            for v in [0.1, 0.25, 1.0, 5.5, 30.0] {
                let nm = unit.subtend(v, d).round() as Nm;
                let back = unit.measure(nm, d);
                assert!(
                    (back - v).abs() < 1e-3,
                    "{v} {unit:?} at {yards} yd: {back}"
                );
            }
        }
    }
}

#[test]
fn what_makes_no_sense_is_refused() {
    let c = at(100 * YD);
    for text in ["", "x", "0", "-1 in", "41 gr", "90000 moa", "99999999 in"] {
        assert!(read(text, Size::nm(IN), &c).is_err(), "{text}");
    }
    assert_eq!(
        read("2", Size::angle(1000, AngleUnit::Mil), &c),
        Ok(Size::angle(2000, AngleUnit::Mil))
    );
}
