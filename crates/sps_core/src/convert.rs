//! One size in every unit, at the shooting distance.

use crate::model::Config;
use crate::units::*;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Conversion {
    pub label: &'static str,
    pub value: String,
    /// For the info icon.
    pub help: &'static str,
}

/// Read a size to convert. A bare number is in the unit of `now`.
pub fn read(input: &str, now: Size, cfg: &Config) -> Result<Size, String> {
    let size = parse_size(input, now, cfg.units.length)?;
    // Half a right angle; past that a small angle is a very long way.
    let most = match size {
        Size::Length { .. } => 1000 * FT,
        Size::Angle { unit, .. } => (unit.measure(IN, IN) * 1e6) as i64,
    };
    match size.raw() {
        ..=0 => Err("Use a size above 0".into()),
        n if n > most => Err("That size is too large".into()),
        _ => Ok(size),
    }
}

/// `size` in every unit, and the distance in the units it is not set in.
pub fn rows(size: Size, cfg: &Config) -> Vec<Conversion> {
    let d = cfg.distance;
    let nm = match size {
        Size::Length { nm } => nm as f64,
        Size::Angle { micro, unit } => unit.subtend(micro as f64 / 1e6, d),
    };
    let angle = |to: AngleUnit| match size {
        Size::Angle { micro, unit } if unit == to => micro as f64 / 1e6,
        _ => to.measure(nm.round() as Nm, d),
    };
    let row = |label, value, help| Conversion { label, value, help };
    let others: Vec<String> = [DistanceUnit::Yd, DistanceUnit::M, DistanceUnit::Ft]
        .into_iter()
        .filter(|u| *u != cfg.units.distance)
        .map(|u| fmt_distance(d, u))
        .collect();
    let (moa, mil) = (angle(AngleUnit::Moa), angle(AngleUnit::Mil));
    vec![
        row(
            "Inches",
            trim(nm / IN as f64, 4),
            "The size on paper at your distance, in inches.",
        ),
        row(
            "Millimeters",
            trim(nm / MM as f64, 2),
            "The size on paper at your distance, in millimeters.",
        ),
        row(
            "MOA",
            trim(moa, 3),
            "Minutes of angle. There are 60 in a degree.",
        ),
        row(
            "MIL",
            trim(mil, 3),
            "Milliradians. 1 MIL covers 1 m at 1000 m.",
        ),
        row(
            "IPHY",
            trim(angle(AngleUnit::Iphy), 3),
            "Inches per hundred yards.",
        ),
        row(
            "0.25 MOA Clicks",
            trim(moa * 4.0, 1),
            "Clicks to move this far on a scope with 0.25 MOA clicks.",
        ),
        row(
            "0.1 MIL Clicks",
            trim(mil * 10.0, 1),
            "Clicks to move this far on a scope with 0.1 MIL clicks.",
        ),
        row(
            "Distance",
            others.join(", "),
            "Your distance in the other units.",
        ),
    ]
}
