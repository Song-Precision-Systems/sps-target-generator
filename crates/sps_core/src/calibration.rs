//! The printable calibration sheet: ruler lines in inches and millimetres.
//!
//! Every ruler is laid out from its centre outwards, so any printer scaling
//! shows up equally at both ends.

use crate::model::Paper;
use crate::page::{BRAND, BRAND_TRACK, HEADER_BASE, HEADER_RULE, NOTE};
use crate::scene::{p, Anchor, Canvas, Rect, Role, Scene, P};
use crate::text::{self, Font, PT};
use crate::units::{Nm, IN, MM};

/// Which way a ruler's tick marks point.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Up,
    Right,
    Left,
}

struct Ruler {
    role: Role,
    /// Size of one small tick and how many make a numbered one.
    tick: Nm,
    major: i64,
    /// Printed value of one numbered tick.
    value: i64,
    unit: &'static str,
}

const LOGO: Nm = IN * 4 / 15;
const LOGO_GAP: Nm = IN / 9;
/// Type on the rulers and squares.
const SIZE: Nm = 7 * PT;

const INCH: Ruler = Ruler {
    role: Role::ScaleIn,
    tick: IN / 10,
    major: 10,
    value: 1,
    unit: "IN",
};
const METRIC: Ruler = Ruler {
    role: Role::ScaleMm,
    tick: MM,
    major: 10,
    value: 10,
    unit: "MM",
};

impl Ruler {
    /// Numbered ticks that fit on each side of centre.
    fn reach(&self, half: Nm, side: Side) -> i64 {
        let n = (half / (self.tick * self.major)).max(0);
        // Across the sheet, half of the last number sticks out past its tick.
        let last = text::width(Font::Mono, SIZE, 0, &(2 * n * self.value).to_string());
        if side == Side::Up && n * self.major * self.tick + last / 2 > half {
            n - 1
        } else {
            n
        }
    }

    fn draw(&self, cv: &mut Canvas, centre: P, half: Nm, side: Side) {
        let n = self.reach(half, side);
        if n <= 0 {
            return;
        }
        // `along` runs down the ruler, `out` towards its tick marks.
        let at = |along: Nm, out: Nm| match side {
            Side::Up => p(centre.x + along, centre.y - out),
            Side::Right => p(centre.x + out, centre.y + along),
            Side::Left => p(centre.x - out, centre.y + along),
        };
        let end = n * self.major * self.tick;
        cv.line(self.role, at(-end, 0), at(end, 0), 750);
        for k in -n * self.major..=n * self.major {
            let len = if k % self.major == 0 {
                IN / 5
            } else if k % (self.major / 2) == 0 {
                IN * 3 / 20
            } else {
                IN / 10
            };
            cv.line(self.role, at(k * self.tick, 0), at(k * self.tick, len), 500);
        }
        for k in -n..=n {
            let label = ((k + n) * self.value).to_string();
            let room = if side == Side::Up {
                IN * 3 / 10
            } else {
                IN * 7 / 20
            };
            let mut c = at(k * self.major * self.tick, room);
            c.y += Font::Mono.cap(SIZE) / 2;
            cv.text(Role::Label, c, Anchor::Middle, Font::Mono, SIZE, 0, &label);
        }
    }

    fn note(&self, half: Nm) -> String {
        let n = self.reach(half, Side::Up);
        format!("{} {}", 2 * n * self.value, self.unit)
    }
}

pub fn sheet(paper: &Paper) -> Scene {
    let (w, h) = paper.dims();
    let m = paper.margin.max(IN / 4);
    let (cx, half) = (w / 2, w / 2 - m);
    let mut cv = Canvas::new("#000000");

    // At the same height as on every target.
    let base = m + HEADER_BASE;
    cv.logo(p(m + LOGO / 2, base - Font::Display.cap(BRAND) / 2), LOGO);
    let title = cv.text(
        Role::Header,
        p(m + LOGO + LOGO_GAP, base),
        Anchor::Start,
        Font::Display,
        BRAND,
        BRAND_TRACK,
        "CALIBRATION SHEET",
    );
    let note = "PRINT AT 100%, ACTUAL SIZE";
    let used = LOGO + LOGO_GAP + title + IN / 5 + text::width(Font::Mono, NOTE, 0, note);
    if used <= 2 * half {
        cv.text(
            Role::Header,
            p(w - m, base),
            Anchor::End,
            Font::Mono,
            NOTE,
            0,
            note,
        );
    }
    let rule = m + HEADER_RULE;
    cv.line(Role::Header, p(m, rule), p(w - m, rule), 1000);

    // Across the sheet, as many as a small one has space for.
    let mut across = Vec::new();
    for ruler in [INCH, METRIC] {
        let y = m + IN + across.len() as Nm * IN * 7 / 10;
        if ruler.reach(half, Side::Up) > 0 && y < h - m - IN / 5 {
            ruler.draw(&mut cv, p(cx, y), half, Side::Up);
            across.push(ruler.note(half));
        }
    }

    // Down both sides, in the space that is left.
    let (top, bottom) = (m + 2 * IN, h - m - IN * 3 / 5);
    let centre_y = (top + bottom) / 2;
    let tall = ((bottom - top) / 2).max(0);
    INCH.draw(&mut cv, p(m, centre_y), tall, Side::Right);
    METRIC.draw(&mut cv, p(w - m, centre_y), tall, Side::Left);

    // Two squares about one centre.
    let c = p(cx, centre_y);
    if tall > IN * 5 / 4 && half > IN * 2 {
        cv.rect(Role::ScaleMm, Rect::around(c, 25 * MM, 25 * MM), 750);
        cv.rect(Role::ScaleIn, Rect::around(c, IN / 2, IN / 2), 750);
        cv.tag(c, Font::Mono, SIZE, "1 IN");
        cv.tag(p(c.x, c.y + IN * 3 / 4), Font::Mono, SIZE, "50 MM");
    }

    let across = match across.is_empty() {
        true => String::new(),
        false => format!("ACROSS: {}. ", across.join(" AND ")),
    };
    let note = format!("{across}MEASURE WITH A STEEL RULE BEFORE SHOOTING");
    let mut size = 8 * PT;
    while text::width(Font::Label, size, 0, &note) > 2 * half && size > 4 * PT {
        size -= PT / 2;
    }
    cv.text(
        Role::Label,
        p(cx, h - m - size / 4),
        Anchor::Middle,
        Font::Label,
        size,
        0,
        &note,
    );
    Scene::single(w, h, cv.items)
}
