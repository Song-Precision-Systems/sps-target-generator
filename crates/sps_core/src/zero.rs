//! Where a bullet hits on its way to a zero farther out (or past one).
//!
//! The scope sits above the bore, so the bullet starts below the line of sight
//! and climbs to it. Both the line and the path are measured from the scope:
//! low(x) = h (1 - x/z) + drop(x) - drop(z) x/z, which is 0 at the zero, z.

use crate::units::{Nm, FT, IN};

/// ft/s².
const GRAVITY: f64 = 32.174;
/// The share of its speed a typical centerfire rifle bullet loses per foot:
/// 6.5% in 100 yd. Out to 100 yd, twice this moves the answer by under 0.1 in.
const DRAG: f64 = 0.065 / 300.0;

/// How far a bullet leaving at `fps` falls in `x` feet, in feet.
fn drop(fps: f64, x: f64) -> f64 {
    let k = 2.0 * DRAG * x;
    GRAVITY * x * x / (fps * fps) * (k.exp_m1() - k) / (k * k)
}

/// How far below the aim point to hit at `distance`, for a rifle that will be
/// zeroed at `zero`. Less than 0 is above it.
pub fn low(height: Nm, fps: i64, zero: Nm, distance: Nm) -> Nm {
    let ft = |nm: Nm| nm as f64 / FT as f64;
    let (v, z, x) = (fps.max(1) as f64, ft(zero.max(IN)), ft(distance.max(IN)));
    let there = x / z;
    let feet = ft(height) * (1.0 - there) + drop(v, x) - drop(v, z) * there;
    (feet * FT as f64).round() as Nm
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{M, YD};

    /// Hornady's published trajectories (hornady.com, 24 in barrel): inches high
    /// at 100 yd and low at 300 yd, zeroed at 200 yd, starting 1.5 in low.
    #[test]
    fn agrees_with_factory_ammunition() {
        for (load, fps, high, under, within) in [
            ("6.5 Creedmoor 140 gr ELD Match", 2710, 1.9, 7.8, 0.3),
            ("308 Win 168 gr ELD Match", 2700, 2.0, 8.2, 0.3),
            // Light and quick to slow down, so less like the typical bullet.
            ("223 Rem 55 gr V-MAX", 3240, 1.4, 7.0, 2.0),
        ] {
            let at = |x: Nm| low(3 * IN / 2, fps, 200 * YD, x) as f64 / IN as f64;
            let (near, far) = (-at(100 * YD), at(300 * YD));
            println!("{load}: {near:.2} of {high}, {far:.2} of {under}");
            assert!((near - high).abs() < 0.3, "{load}: {near}");
            assert!((far - under).abs() < within, "{load}: {far}");
        }
    }
    #[test]
    fn meets_the_line_at_the_zero_and_starts_at_the_bore() {
        for zero in [25 * YD, 100 * YD, 100 * M, 200 * YD] {
            assert_eq!(low(2 * IN, 2700, zero, zero), 0);
        }
        let start = low(2 * IN, 2700, 100 * YD, IN);
        assert!((start - 2 * IN).abs() < IN / 100);
        // Between the two places it crosses the line, it is above it.
        assert!(low(2 * IN, 2700, 200 * YD, 100 * YD) < -IN);
        assert!(low(2 * IN, 2700, 100 * YD, 200 * YD) > IN);
        // Without drag this is half g t squared: 1 s at 32.174 ft/s².
        assert!((drop(1e6, 1.0) * 1e12 - GRAVITY / 2.0).abs() < 0.01);
    }
}
