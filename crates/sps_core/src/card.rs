//! Data card packing.
//!
//! The card is 6 units wide. Fields are packed row by row in order; when the
//! next one won't fit, the last field in the row stretches to fill it. Notes
//! goes last: it fills the final row, or takes its own taller row if that
//! would leave it under half the width.

use crate::model::{Config, FieldId, Style};
use crate::scene::{p, Anchor, Canvas, Rect, Role};
use crate::text::{self, Font, PT};
use crate::units::{fmt_distance, scaled, Nm};

pub const UNITS: i64 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub id: FieldId,
    pub start: i64,
    pub span: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// A row holding nothing but Notes, printed taller.
    pub notes_only: bool,
}

pub fn pack(fields: &[FieldId]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut cells: Vec<Cell> = Vec::new();
    let mut used = 0;
    let mut close = |cells: &mut Vec<Cell>, used: &mut i64| {
        if let Some(last) = cells.last_mut() {
            last.span = UNITS - last.start;
            rows.push(Row {
                cells: std::mem::take(cells),
                notes_only: false,
            });
        }
        *used = 0;
    };
    for &id in fields.iter().filter(|f| **f != FieldId::Notes) {
        let span = id.units();
        if used + span > UNITS {
            close(&mut cells, &mut used);
        }
        cells.push(Cell {
            id,
            start: used,
            span,
        });
        used += span;
    }
    if fields.contains(&FieldId::Notes) && used > 0 && (UNITS - used) * 2 >= UNITS {
        cells.push(Cell {
            id: FieldId::Notes,
            start: used,
            span: UNITS - used,
        });
        close(&mut cells, &mut used);
    } else {
        close(&mut cells, &mut used);
        if fields.contains(&FieldId::Notes) {
            rows.push(Row {
                cells: vec![Cell {
                    id: FieldId::Notes,
                    start: 0,
                    span: UNITS,
                }],
                notes_only: true,
            });
        }
    }
    rows
}

/// Fields printed under each bull instead of in the card.
pub fn per_load(cfg: &Config) -> Vec<FieldId> {
    if cfg.style != Style::LoadDev || !cfg.options.load.fields {
        return Vec::new();
    }
    let printed = match cfg.options.load.kind {
        crate::model::LadderKind::Charge => FieldId::Charge,
        crate::model::LadderKind::Seating => FieldId::Cbto,
    };
    cfg.card
        .fields
        .iter()
        .filter(|f| f.on && f.id.is_per_load() && f.id != printed)
        .map(|f| f.id)
        .collect()
}

/// Fields that go in the card itself.
pub fn card_fields(cfg: &Config) -> Vec<FieldId> {
    if !cfg.card.on {
        return Vec::new();
    }
    let moved = cfg.style == Style::LoadDev && cfg.options.load.fields;
    cfg.card
        .fields
        .iter()
        .filter(|f| f.on && !(moved && f.id.is_per_load()))
        .map(|f| f.id)
        .collect()
}

fn row_height(cfg: &Config, r: &Row) -> Nm {
    if r.notes_only {
        cfg.card.notes_height
    } else {
        cfg.card.row_height
    }
}

pub fn height(cfg: &Config) -> Nm {
    pack(&card_fields(cfg))
        .iter()
        .map(|r| row_height(cfg, r))
        .sum()
}

pub fn prefill(cfg: &Config, id: FieldId, today: &str) -> String {
    let typed = cfg
        .card
        .field(id)
        .map(|f| f.value.trim())
        .unwrap_or_default();
    match id {
        _ if !typed.is_empty() => typed.to_string(),
        FieldId::Date if cfg.card.fill_date => today.to_string(),
        FieldId::Distance if cfg.card.fill_distance => {
            fmt_distance(cfg.distance, cfg.units.distance)
        }
        _ => String::new(),
    }
}

/// Shorten text to fit, ending in "...".
pub fn fit(font: Font, size: Nm, s: &str, room: Nm) -> String {
    if text::width(font, size, 0, s) <= room {
        return s.into();
    }
    let mut t: Vec<char> = s.chars().collect();
    while t.pop().is_some() {
        let cut = format!("{}...", t.iter().collect::<String>().trim_end());
        if text::width(font, size, 0, &cut) <= room {
            return cut;
        }
    }
    String::new()
}

/// Break text between words into at most `lines` lines. What is left over is
/// shortened into the last one.
fn wrap(font: Font, size: Nm, s: &str, room: Nm, lines: i64) -> Vec<String> {
    let mut out = Vec::new();
    let mut words = s.split_whitespace().peekable();
    while words.peek().is_some() {
        if out.len() as i64 + 1 == lines {
            let rest: Vec<&str> = words.collect();
            out.push(fit(font, size, &rest.join(" "), room));
            break;
        }
        let mut line = words.next().unwrap_or_default().to_string();
        while let Some(next) = words.peek() {
            let longer = format!("{line} {next}");
            if text::width(font, size, 0, &longer) > room {
                break;
            }
            line = longer;
            words.next();
        }
        out.push(fit(font, size, &line, room));
    }
    out
}

pub fn draw(cv: &mut Canvas, cfg: &Config, x0: Nm, y0: Nm, w: Nm, today: &str) {
    let mut y = y0;
    for row in pack(&card_fields(cfg)) {
        let h = row_height(cfg, &row);
        for c in &row.cells {
            let r = Rect {
                x0: x0 + scaled(c.start, w, UNITS),
                y0: y,
                x1: x0 + scaled(c.start + c.span, w, UNITS),
                y1: y + h,
            };
            cv.rect(Role::Card, r, cfg.card.weight);
            if let Some(n) = cfg.card.fields.iter().position(|f| f.id == c.id) {
                cv.mark(&format!("/card/fields/{n}/value"), r);
            }
            let pad = 6 * PT;
            let label = 5 * PT + PT / 2;
            let room = r.w() - 2 * pad;
            let name = c.id.label().to_uppercase();
            let base = r.y0 + (4 * PT).min(h / 5) + Font::Label.cap(label);
            let low = r.y1 - (5 * PT).min(h / 5);
            // Narrow cells tighten the label rather than cut it.
            let track = if text::width(Font::Label, label, 80, &name) <= room {
                80
            } else {
                0
            };
            let name = fit(Font::Label, label, &name, room);
            cv.text(
                Role::Card,
                p(r.x0 + pad, base),
                Anchor::Start,
                Font::Label,
                label,
                track,
                &name,
            );
            let value = prefill(cfg, c.id, today);
            if !value.is_empty() {
                let size = (9 * PT).min(h / 3);
                let step = size * 3 / 2;
                let first = match row.notes_only {
                    true => (base + step).min(low),
                    false => low,
                };
                let lines = (low - first) / step + 1;
                for (n, line) in (0..).zip(wrap(Font::Label, size, &value, room, lines)) {
                    cv.text(
                        Role::Card,
                        p(r.x0 + pad, first + n * step),
                        Anchor::Start,
                        Font::Label,
                        size,
                        0,
                        &line,
                    );
                }
            }
        }
        y += h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use FieldId::*;

    fn spans(rows: &[Row]) -> Vec<Vec<(FieldId, i64)>> {
        rows.iter()
            .map(|r| r.cells.iter().map(|c| (c.id, c.span)).collect())
            .collect()
    }

    /// From the lowest boxes to roomy ones, a value is inside its box and
    /// clear of the field's name.
    #[test]
    fn values_clear_their_names() {
        for tenths in 20..=60 {
            let h = tenths * crate::units::IN / 100;
            let mut c = Config::default();
            (c.card.row_height, c.card.notes_height) = (h, h);
            for f in &mut c.card.fields {
                f.on = matches!(f.id, Shooter | Rifle | Cartridge | Notes);
                f.value = "Hg".into();
            }
            let mut cv = Canvas::new("#000000");
            draw(&mut cv, &c, 0, 0, 540 * PT, "");
            let mut boxed = None;
            let mut name: Option<Nm> = None;
            for i in &cv.items {
                match &i.shape {
                    crate::scene::Shape::Rect(r) => (boxed, name) = (Some(*r), None),
                    crate::scene::Shape::Text { at, size, .. } => {
                        let r: Rect = boxed.unwrap();
                        assert!(r.y0 < at.y && at.y + size / 4 <= r.y1, "{tenths}");
                        let top = at.y - Font::Label.cap(*size);
                        assert!(name.is_none_or(|base| base + PT < top), "{tenths}");
                        name = Some(at.y);
                    }
                    _ => unreachable!(),
                }
            }
        }
    }

    #[test]
    fn long_notes_run_over_several_lines() {
        let words = "wind from the left at three o'clock, mirage boiling ".repeat(6);
        let lines = |n| wrap(Font::Label, 9 * PT, &words, 400 * PT, n);
        let all = lines(20);
        assert!(all.len() > 2);
        assert_eq!(all.join(" "), words.trim());
        assert_eq!(lines(2)[0], all[0]);
        assert!(lines(2)[1].ends_with("..."));
    }

    /// The card in the design screenshot.
    #[test]
    fn matches_the_design() {
        let rows = pack(&[
            Date, Distance, Charge, Velocity, Coal, Shooter, Rifle, Cartridge, Powder, Bullet,
            Notes,
        ]);
        assert_eq!(
            spans(&rows),
            vec![
                vec![
                    (Date, 1),
                    (Distance, 1),
                    (Charge, 1),
                    (Velocity, 1),
                    (Coal, 2)
                ],
                vec![(Shooter, 2), (Rifle, 2), (Cartridge, 2)],
                vec![(Powder, 2), (Bullet, 4)],
                vec![(Notes, 6)],
            ]
        );
        assert!(rows[3].notes_only);
    }

    #[test]
    fn notes_shares_the_last_row_when_it_gets_half() {
        assert_eq!(
            spans(&pack(&[Date, Distance, Notes])),
            vec![vec![(Date, 1), (Distance, 1), (Notes, 4)]]
        );
        assert_eq!(
            spans(&pack(&[Date, Wind, Distance, Notes])),
            vec![vec![(Date, 1), (Wind, 1), (Distance, 1), (Notes, 3)]]
        );
        assert_eq!(pack(&[Shooter, Rifle, Notes]).len(), 2);
        assert_eq!(spans(&pack(&[Notes])), vec![vec![(Notes, 6)]]);
        assert!(pack(&[]).is_empty());
    }

    /// Every possible set of ticked fields: no gaps, no overlaps, nothing lost.
    #[test]
    fn every_combination_fills_every_row() {
        for mask in 0u32..1 << FieldId::ALL.len() {
            let on: Vec<FieldId> = FieldId::ALL
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, f)| *f)
                .collect();
            let rows = pack(&on);
            let mut n = 0;
            for r in &rows {
                let mut at = 0;
                for c in &r.cells {
                    assert_eq!(c.start, at);
                    assert!(c.span >= c.id.units());
                    at += c.span;
                    n += 1;
                    if c.id == Notes {
                        assert!(c.span * 2 >= UNITS);
                    }
                }
                assert_eq!(at, UNITS);
            }
            assert_eq!(n, on.len());
        }
    }
}
