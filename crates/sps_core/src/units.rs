//! Exact physical units.
//!
//! Every length is a whole number of nanometres. 1 in = 25 400 000 nm and
//! 1 mm = 1 000 000 nm, so inch and metric sizes are both exact integers.
//! (In micro-inches 1 mm would be 39 370.0787..., which is not.)

use serde::{Deserialize, Serialize};

/// A length in nanometres.
pub type Nm = i64;

pub const MM: Nm = 1_000_000;
pub const CM: Nm = 10 * MM;
pub const M: Nm = 1_000 * MM;
pub const IN: Nm = 25_400_000;
pub const FT: Nm = 12 * IN;
pub const YD: Nm = 36 * IN;

/// Points per nanometre: 1 in = 72 pt exactly.
pub fn nm_to_pt(nm: Nm) -> f64 {
    nm as f64 * 72.0 / IN as f64
}

/// Round to the nearest even nanometre, so half of any size is still exact.
pub fn even(v: f64) -> Nm {
    (v / 2.0).round() as Nm * 2
}

/// `k * num / den`, rounded symmetrically about zero.
pub fn scaled(k: i64, num: Nm, den: i64) -> Nm {
    let n = k as i128 * num as i128;
    let d = den.max(1) as i128;
    let half = d / 2;
    (if n >= 0 {
        (n + half) / d
    } else {
        -((-n + half) / d)
    }) as Nm
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LengthUnit {
    #[default]
    In,
    Cm,
    Mm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DistanceUnit {
    #[default]
    Yd,
    M,
    Ft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AngleUnit {
    #[default]
    Moa,
    Mil,
    Iphy,
}

impl LengthUnit {
    pub fn nm(self) -> Nm {
        match self {
            Self::In => IN,
            Self::Cm => CM,
            Self::Mm => MM,
        }
    }
    /// Decimal places worth showing.
    fn places(self) -> usize {
        match self {
            Self::In => 4,
            Self::Cm => 3,
            Self::Mm => 2,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Cm => "cm",
            Self::Mm => "mm",
        }
    }
}

impl DistanceUnit {
    pub fn nm(self) -> Nm {
        match self {
            Self::Yd => YD,
            Self::M => M,
            Self::Ft => FT,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Yd => "yd",
            Self::M => "m",
            Self::Ft => "ft",
        }
    }
}

impl AngleUnit {
    pub fn label(self) -> &'static str {
        match self {
            Self::Moa => "MOA",
            Self::Mil => "MIL",
            Self::Iphy => "IPHY",
        }
    }

    /// Length subtended by `value` of this unit at `distance`, by real trigonometry.
    pub fn subtend(self, value: f64, distance: Nm) -> f64 {
        let d = distance as f64;
        match self {
            Self::Moa => d * (value / 60.0).to_radians().tan(),
            Self::Mil => d * (value / 1000.0).tan(),
            // 1 in per 100 yd is defined as a ratio, not an angle: 1/3600.
            Self::Iphy => d * value / 3600.0,
        }
    }

    /// The inverse of [`subtend`](Self::subtend).
    pub fn measure(self, length: Nm, distance: Nm) -> f64 {
        let r = length as f64 / distance.max(1) as f64;
        match self {
            Self::Moa => r.atan().to_degrees() * 60.0,
            Self::Mil => r.atan() * 1000.0,
            Self::Iphy => r * 3600.0,
        }
    }
}

/// A size that is either a fixed length or an angle at the shooting distance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Size {
    Length {
        nm: Nm,
    },
    /// `micro` is millionths of `unit`.
    Angle {
        micro: i64,
        unit: AngleUnit,
    },
}

impl Size {
    pub const fn nm(nm: Nm) -> Self {
        Self::Length { nm }
    }
    /// Thousandths of an inch.
    pub const fn thou(thou: i64) -> Self {
        Self::Length { nm: thou * 25_400 }
    }
    /// Thousandths of an angular unit.
    pub const fn angle(milli: i64, unit: AngleUnit) -> Self {
        Self::Angle {
            micro: milli * 1000,
            unit,
        }
    }
    pub fn at(self, distance: Nm) -> Nm {
        self.offset(1, distance)
    }
    /// Distance from the aim point to the `n`th step. For angles this is
    /// `D * tan(n * a)`, the real impact shift after dialling `n` steps.
    pub fn offset(self, n: i64, distance: Nm) -> Nm {
        match self {
            Self::Length { nm } => nm * n,
            Self::Angle { micro, unit } => {
                even(unit.subtend(micro as f64 * n as f64 / 1e6, distance))
            }
        }
    }
    pub fn is_angle(self) -> bool {
        matches!(self, Self::Angle { .. })
    }
    pub fn raw(self) -> i64 {
        match self {
            Self::Length { nm } => nm,
            Self::Angle { micro, .. } => micro,
        }
    }
    pub fn with_raw(self, v: i64) -> Self {
        match self {
            Self::Length { .. } => Self::Length { nm: v },
            Self::Angle { unit, .. } => Self::Angle { micro: v, unit },
        }
    }
    pub fn format(self, unit: LengthUnit) -> String {
        match self {
            Self::Length { nm } => fmt_length(nm, unit),
            Self::Angle { micro, unit } => {
                format!("{} {}", trim(micro as f64 / 1e6, 4), unit.label())
            }
        }
    }
    /// `n` steps, as printed next to a tick ("5", "2.5").
    pub fn step_label(self, n: i64, unit: LengthUnit) -> String {
        match self {
            Self::Length { nm } => trim((nm * n) as f64 / unit.nm() as f64, unit.places().max(3)),
            Self::Angle { micro, .. } => trim((micro * n) as f64 / 1e6, 3),
        }
    }
    pub fn unit_label(self, unit: LengthUnit) -> &'static str {
        match self {
            Self::Length { .. } => unit.label(),
            Self::Angle { unit, .. } => unit.label(),
        }
    }
}

/// Fixed-point text with trailing zeros removed.
pub fn trim(v: f64, places: usize) -> String {
    let s = format!("{v:.places$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        &s
    };
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

pub fn fmt_length(nm: Nm, unit: LengthUnit) -> String {
    let v = nm as f64 / unit.nm() as f64;
    format!("{} {}", trim(v, unit.places()), unit.label())
}

pub fn fmt_distance(nm: Nm, unit: DistanceUnit) -> String {
    format!("{} {}", trim(nm as f64 / unit.nm() as f64, 2), unit.label())
}

/// A length as an angle at `distance`, such as "0.955 MOA".
pub fn fmt_measured(length: Nm, distance: Nm, unit: AngleUnit) -> String {
    let v = unit.measure(length, distance);
    let v = if (v - v.round()).abs() < 5e-7 {
        v.round()
    } else {
        v
    };
    format!("{} {}", trim(v, 3), unit.label())
}

/// An exact fraction read from user input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio {
    pub num: i128,
    pub den: i128,
}

impl Ratio {
    /// `self * scale`, rounded to the nearest integer.
    pub fn times(self, scale: i64) -> Option<i64> {
        let n = self.num.checked_mul(scale as i128)?;
        let half = self.den / 2;
        let r = if n >= 0 {
            (n + half) / self.den
        } else {
            -((-n + half) / self.den)
        };
        i64::try_from(r).ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitToken {
    Length(Nm),
    Angle(AngleUnit),
    Points,
    /// Hundred-thousandths of a milligram in one of the unit.
    Weight(i64),
    /// Nanometres per second in one of the unit.
    Speed(Nm),
}

pub const GRAIN: i64 = 6_479_891;
pub const GRAM: i64 = 100_000_000;

fn decimal(s: &str) -> Option<Ratio> {
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    if whole.is_empty() && frac.is_empty()
        || whole.len() > 12
        || frac.len() > 12
        || !whole
            .chars()
            .chain(frac.chars())
            .all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let num: i128 = format!("{whole}{frac}").parse().ok()?;
    Some(Ratio {
        num: if neg { -num } else { num },
        den: 10i128.pow(frac.len() as u32),
    })
}

fn fraction(s: &str) -> Option<Ratio> {
    let Some((a, b)) = s.split_once('/') else {
        return decimal(s);
    };
    let (a, b) = (decimal(a.trim())?, decimal(b.trim())?);
    if b.num <= 0 {
        return None;
    }
    Some(Ratio {
        num: a.num * b.den,
        den: a.den * b.num,
    })
}

/// Take out commas between thousands. Any other comma could be a decimal
/// point, and guessing wrong would print the wrong size.
fn plain_commas(s: &str) -> Option<String> {
    let mut groups = s.split(',');
    let first = groups.next().unwrap_or_default();
    let rest: Vec<&str> = groups.collect();
    let digits = |s: &str| s.chars().take_while(char::is_ascii_digit).count();
    let whole = |s: &str| s.len() == digits(s);
    let good = rest.is_empty()
        || first != "0"
            && whole(first)
            && (1..=3).contains(&first.len())
            && rest.iter().all(|g| digits(g) == 3)
            && rest[..rest.len() - 1].iter().all(|g| whole(g))
            && !rest[rest.len() - 1][3..].contains('/');
    good.then(|| s.replace(',', ""))
}

/// Read "2.5cm", "1/2 in", "1 1/2\"", "0.1 mil" or a bare number.
pub fn parse_quantity(input: &str) -> Result<(Ratio, Option<UnitToken>), String> {
    let bad = || {
        format!(
            "\u{201c}{}\u{201d} is not a number with a unit",
            input.trim()
        )
    };
    // Signs that word processors and phones put in.
    let mut s = input.trim().to_lowercase();
    for (from, to) in [
        ("\u{bd}", " 1/2"),
        ("\u{bc}", " 1/4"),
        ("\u{be}", " 3/4"),
        ("\u{2033}", "\""),
        ("\u{2032}", "'"),
        ("\u{2212}", "-"),
    ] {
        s = s.replace(from, to);
    }
    let s = s.trim();
    let split = s
        .find(|c: char| !(c.is_ascii_digit() || " ./+-,".contains(c)))
        .unwrap_or(s.len());
    let (number, unit) = (s[..split].trim(), s[split..].trim().trim_end_matches('.'));
    let number = plain_commas(number).ok_or_else(bad)?;
    // "1 / 2" is one part, not three.
    let number = number.split('/').map(str::trim).collect::<Vec<_>>();
    let number = number.join("/");
    let ratio = match number.split_whitespace().collect::<Vec<_>>()[..] {
        [one] => fraction(one),
        [whole, frac] if frac.contains('/') && !frac.starts_with(['-', '+']) => decimal(whole)
            .zip(fraction(frac))
            .filter(|(w, _)| w.den == 1)
            .and_then(|(w, f)| {
                let part = match whole.starts_with('-') {
                    true => -f.num,
                    false => f.num,
                };
                let num = w.num.checked_mul(f.den)?.checked_add(part)?;
                Some(Ratio { num, den: f.den })
            }),
        _ => None,
    }
    .ok_or_else(bad)?;
    let token = match unit {
        "" => None,
        "in" | "inch" | "inches" | "\"" | "\u{201d}" => Some(UnitToken::Length(IN)),
        "mm" | "millimetre" | "millimetres" | "millimeter" | "millimeters" => {
            Some(UnitToken::Length(MM))
        }
        "cm" | "centimetre" | "centimetres" | "centimeter" | "centimeters" => {
            Some(UnitToken::Length(CM))
        }
        "m" | "metre" | "metres" | "meter" | "meters" => Some(UnitToken::Length(M)),
        "ft" | "foot" | "feet" | "'" => Some(UnitToken::Length(FT)),
        "yd" | "yds" | "yard" | "yards" => Some(UnitToken::Length(YD)),
        "moa" => Some(UnitToken::Angle(AngleUnit::Moa)),
        "mil" | "mils" | "mrad" => Some(UnitToken::Angle(AngleUnit::Mil)),
        "iphy" => Some(UnitToken::Angle(AngleUnit::Iphy)),
        "pt" | "pts" => Some(UnitToken::Points),
        "gr" | "grain" | "grains" => Some(UnitToken::Weight(GRAIN)),
        "g" | "gram" | "grams" => Some(UnitToken::Weight(GRAM)),
        "fps" | "ft/s" => Some(UnitToken::Speed(FT)),
        "m/s" => Some(UnitToken::Speed(M)),
        _ => return Err(bad()),
    };
    Ok((ratio, token))
}

/// Parse a size field. A bare number keeps the field's current kind of unit.
pub fn parse_size(input: &str, current: Size, length: LengthUnit) -> Result<Size, String> {
    let too_big = || "That number is too large".to_string();
    let (r, unit) = parse_quantity(input)?;
    let unit = unit.unwrap_or(match current {
        Size::Length { .. } => UnitToken::Length(length.nm()),
        Size::Angle { unit, .. } => UnitToken::Angle(unit),
    });
    match unit {
        UnitToken::Length(u) => Ok(Size::Length {
            nm: r.times(u).ok_or_else(too_big)?,
        }),
        UnitToken::Angle(unit) => Ok(Size::Angle {
            micro: r.times(1_000_000).ok_or_else(too_big)?,
            unit,
        }),
        _ => Err("Use a length (in, cm, mm) or an angle (MOA, MIL, IPHY)".into()),
    }
}

/// Parse a plain length or distance; `default` is the size of one bare unit.
pub fn parse_length(input: &str, default: Nm) -> Result<Nm, String> {
    let (r, unit) = parse_quantity(input)?;
    let u = match unit {
        None => default,
        Some(UnitToken::Length(u)) => u,
        Some(_) => return Err("Use a length unit such as in, mm, yd or m".into()),
    };
    r.times(u).ok_or_else(|| "That number is too large".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_angles_at_100_yards() {
        let d = 100 * YD;
        assert_eq!(fmt_measured(IN, d, AngleUnit::Moa), "0.955 MOA");
        assert_eq!(fmt_measured(IN, d, AngleUnit::Mil), "0.278 MIL");
        assert_eq!(fmt_measured(IN, d, AngleUnit::Iphy), "1 IPHY");
        let moa = AngleUnit::Moa.subtend(1.0, d) / IN as f64;
        assert!((moa - 1.047_197_58).abs() < 1e-7, "{moa}");
        let mil = AngleUnit::Mil.subtend(1.0, d) / IN as f64;
        assert!((mil - 3.600_001_2).abs() < 1e-7, "{mil}");
        assert_eq!(AngleUnit::Iphy.subtend(1.0, d), IN as f64);
    }

    #[test]
    fn suffixes_convert_exactly() {
        let p = |s| parse_size(s, Size::nm(IN), LengthUnit::In).unwrap();
        assert_eq!(p("2.5cm"), Size::nm(25 * MM));
        assert_eq!(p("1/2 in"), Size::nm(IN / 2));
        assert_eq!(p("1 1/2\""), Size::nm(IN * 3 / 2));
        assert_eq!(p("1 / 4"), Size::nm(IN / 4));
        for half in ["1 1 / 2", "1 1/ 2", "1 1 /2", "1\u{bd}\u{2033}"] {
            assert_eq!(p(half), Size::nm(IN * 3 / 2), "{half}");
        }
        assert_eq!(p("\u{bc}"), Size::nm(IN / 4));
        assert_eq!(p("1,000.5 mm"), Size::nm(1000 * MM + MM / 2));
        assert_eq!(p("0.75"), Size::nm(IN * 3 / 4));
        assert_eq!(p("0.1 mil"), Size::angle(100, AngleUnit::Mil));
        assert_eq!(p("25 mm"), Size::nm(25 * MM));
        assert_eq!(parse_length("100 m", YD).unwrap(), 100 * M);
        assert_eq!(parse_length("100", YD).unwrap(), 100 * YD);
        for bad in [
            "",
            "in",
            "1/0",
            "abc",
            "1 2",
            "1..2",
            "5 furlongs",
            "1,5",
            "0,500",
            "1,5cm",
            "1,0000",
            "1/2/3",
            "1 -1/2",
        ] {
            assert!(
                parse_size(bad, Size::nm(IN), LengthUnit::In).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn scaling_is_symmetric() {
        for k in 0..200 {
            assert_eq!(scaled(k, IN, 3), -scaled(-k, IN, 3));
        }
    }
}
