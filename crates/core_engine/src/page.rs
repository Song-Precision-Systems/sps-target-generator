use crate::card;
use crate::fields::{small_note, square_note};
use crate::grid;
use crate::model::{Config, FieldId, GridStyle, LARGEST};
use crate::parts::Part;
use crate::place::wt;
use crate::scene::{p, Anchor, Canvas, Group, Item, Rect, Role, Scene};
use crate::targets::{self, Count, Want};
use crate::text::{self, Font, PT};
use crate::units::{Nm, IN, MM};
use std::borrow::Cow;

const HEADER: Nm = IN / 2;
const FOOTER: Nm = IN / 2;
const CARD_GAP: Nm = IN / 5;
const FOOTER_LINE: Nm = IN * 3 / 10;
const CROP: Nm = IN / 5;
const MOST_TILES: i64 = 20;
const SHEET_NAME: Nm = IN * 3 / 16;

fn inside(cfg: &Config, marks: &mut Canvas) -> Rect {
    let (w, h) = cfg.paper.dims();
    let m = cfg.paper.margin;
    let body = Rect {
        x0: m,
        y0: m,
        x1: w - m,
        y1: h - m,
    };
    match cfg.sheet.crop_marks && body.w().min(body.h()) >= 2 * IN {
        true => crop(marks, cfg, body),
        false => body,
    }
}

pub fn count(cfg: &Config) -> Count {
    counted(cfg, Want::Count)
}

pub fn number(cfg: &Config) -> Count {
    counted(cfg, Want::Number)
}

fn counted(cfg: &Config, want: Want) -> Count {
    let mut body = inside(cfg, &mut Canvas::new(&cfg.ink));
    if cfg.tile.on {
        body = Tiling::new(cfg, body).all;
    } else {
        body = grid::snug(cfg, body);
    }
    body.y1 -= Footer::new(cfg, body).height();
    targets::count(cfg, share_out(cfg, body).0, want)
}

pub fn pages(cfg: &Config, today: &str, ladder: i64, only: Option<i64>) -> (Vec<Scene>, Count) {
    let (w, h) = cfg.paper.dims();
    let mut marks = Canvas::new(&cfg.ink);
    let mut body = inside(cfg, &mut marks);
    if cfg.tile.on {
        return tiles(cfg, today, (ladder, only), body, &marks);
    }
    body = grid::snug(cfg, body);
    let count = with_footer(&mut marks, cfg, body, today, ladder);
    (vec![Scene::drawn(w, h, marks)], count)
}

fn with_footer(cv: &mut Canvas, cfg: &Config, mut r: Rect, today: &str, ladder: i64) -> Count {
    let foot = Footer::new(cfg, r);
    foot.draw(cv, cfg, r);
    r.y1 -= foot.height();
    compose(cv, cfg, r, today, ladder)
}

pub fn grid_width(cfg: &Config) -> Nm {
    let body = inside(cfg, &mut Canvas::new(&cfg.ink));
    match cfg.tile.on {
        true => Tiling::new(cfg, body).wide,
        false => body.w(),
    }
}

pub fn tiled(cfg: &Config) -> (i64, i64) {
    if !cfg.tile.on {
        return (1, 1);
    }
    let t = Tiling::new(cfg, inside(cfg, &mut Canvas::new(&cfg.ink)));
    (t.across.count, t.down.count)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub step: Nm,
    pub over: Nm,
}

impl Fit {
    pub fn size(self, sheets: i64) -> Nm {
        sheets * self.step + self.over
    }
    pub fn range(self) -> (i64, i64) {
        let least = (3 * IN - self.over + self.step - 1) / self.step;
        let most = ((LARGEST - self.over) / self.step).min(MOST_TILES);
        (least.max(1), most.max(1))
    }
    pub fn nearest(self, size: Nm) -> i64 {
        let (least, most) = self.range();
        ((size - self.over + self.step / 2) / self.step).clamp(least.min(most), most)
    }
    pub fn exact(self, size: Nm) -> Option<i64> {
        let n = self.nearest(size);
        (self.size(n) / 2 * 2 == size).then_some(n)
    }
}

pub fn tile_fits(cfg: &Config) -> (Fit, Fit) {
    let t = Tiling::new(cfg, inside(cfg, &mut Canvas::new(&cfg.ink)));
    let fit = |l: &Tiles| Fit {
        step: l.step,
        over: l.over,
    };
    (fit(&t.across), fit(&t.down))
}

fn has_header(r: Rect) -> bool {
    r.h() >= 2 * HEADER
}

fn compose(cv: &mut Canvas, cfg: &Config, r: Rect, today: &str, ladder: i64) -> Count {
    let (target, card) = share_out(cfg, r);
    let mut inside = Canvas::new(&cfg.ink);
    let (count, every) = targets::draw(&mut inside, cfg, target, ladder);
    if has_header(r) {
        header(cv, cfg, r, every);
    }
    let height = card::height(&card);
    if height > 0 {
        card::draw(cv, &card, r.x0, r.y1 - height, r.w(), today);
    }
    cv.take(inside);
    count
}

fn share_out(cfg: &Config, mut r: Rect) -> (Rect, Cow<'_, Config>) {
    if has_header(r) {
        r.y0 += HEADER;
    }
    let least = (2 * IN).min(r.h() * 3 / 4);
    let mut card = Cow::Borrowed(cfg);
    let mut height = card::height(&card);
    while height > 0 && height + CARD_GAP + least > r.h() {
        let fields = card::card_fields(&card);
        let last = fields
            .iter()
            .find(|f| **f == FieldId::Notes)
            .or(fields.last());
        match last.and_then(|id| card.to_mut().card.field_mut(*id)) {
            Some(f) => f.on = false,
            None => break,
        }
        height = card::height(&card);
    }
    if height > 0 {
        r.y1 -= height + CARD_GAP;
    }
    r.y1 = r.y0 + r.h() / 2 * 2;
    (r, card)
}

fn header(cv: &mut Canvas, cfg: &Config, r: Rect, every: i64) {
    let s = &cfg.sheet;
    let note = if s.scale_note {
        let (square, equals) = square_note(cfg, every);
        let what = match cfg.grid.style {
            GridStyle::None => "",
            _ => "SQ ",
        };
        let small = small_note(cfg).filter(|_| s.small_note && every == 1);
        let small = small.map_or(String::new(), |(size, _)| format!(", SMALL {size}"));
        format!("{what}{square} = {equals}{small}").to_uppercase()
    } else {
        String::new()
    };

    let name_w = |k: Nm| text::width(Font::Display, BRAND * k / 100, BRAND_TRACK, NAME);
    let note_w = |k: Nm| text::width(Font::Mono, NOTE * k / 100, 0, &note);
    let both = |k: &Nm| name_w(*k) + IN / 5 + note_w(*k) <= r.w();
    let beside = match note.is_empty() {
        true => None,
        false => (65..=100).rev().step_by(5).find(both),
    };
    let alone = || (20..=100).rev().find(|k| name_w(*k) <= r.w());
    let k = beside.or_else(alone).unwrap_or(20);

    let mid = r.y0 + HEADER_BASE - Font::Display.cap(BRAND) / 2;
    let base = mid + Font::Display.cap(BRAND * k / 100) / 2;
    let rule = r.y0 + HEADER_RULE;
    cv.flush_text(
        Role::Header,
        p(r.x0, base),
        Anchor::Start,
        Font::Display,
        BRAND * k / 100,
        BRAND_TRACK,
        NAME,
    );
    if beside.is_some() {
        let wide = cv.flush_text(
            Role::Header,
            p(r.x1, base),
            Anchor::End,
            Font::Mono,
            NOTE * k / 100,
            0,
            &note,
        );
        let at = Rect {
            x0: r.x1 - wide,
            y0: r.y0,
            x1: r.x1,
            y1: rule,
        };
        cv.mark("/sheet/scale_note", at);
    }
    cv.line(Role::Header, p(r.x0, rule), p(r.x1, rule), s.rule_weight);
}

pub const NAME: &str = "SONG PRECISION SYSTEMS";
pub const BRAND: Nm = 19 * PT / 2;
pub const BRAND_TRACK: i64 = 140;
pub const HEADER_BASE: Nm = IN * 23 / 100;
pub const HEADER_RULE: Nm = IN * 9 / 25;
pub const NOTE: Nm = 9 * PT;

struct Footer {
    bars: usize,
    beside: bool,
    note: String,
    note_size: Nm,
    lines: Nm,
}

const BAR_TEXT: Nm = 9 * PT;
const SECOND_BAR: Nm = IN * 173 / 100;

impl Footer {
    fn new(cfg: &Config, body: Rect) -> Self {
        let note = cfg.sheet.footer_note.trim().to_uppercase();
        let label = |s| IN / 12 + text::width(Font::Mono, BAR_TEXT, 0, s);
        let both = SECOND_BAR + 25 * MM + label("25 MM");
        let long = 25 * MM + label("25 MM") <= body.w();
        let bars = match cfg.sheet.scale_bars {
            true => 1 + usize::from(long),
            false => 0,
        };
        let beside = both <= body.w();
        let mut f = Self {
            bars,
            beside,
            note,
            note_size: 42 * PT / 5,
            lines: 0,
        };
        let used = if bars > 0 { both + IN / 5 } else { 0 };
        let width = |f: &Self| text::width(Font::Mono, f.note_size, 0, &f.note);
        let shared = body.w() - used;
        while width(&f) > shared.max(IN) && f.note_size > 6 * PT {
            f.note_size -= PT / 2;
        }
        let own_line = bars > 0 && width(&f) > shared;
        let room = if own_line { body.w() } else { shared };
        f.note = card::fit(Font::Mono, f.note_size, &f.note, room);
        let bar_lines = match (bars, beside) {
            (0, _) => 0,
            (1, _) | (_, true) => 1,
            _ => 2,
        };
        let note_lines = Nm::from(!f.note.is_empty() && (own_line || bars == 0));
        f.lines = bar_lines + note_lines;
        let most = body.h() * 11 / 20;
        if f.height() > most && note_lines > 0 && bars > 0 {
            f.note.clear();
            f.lines -= 1;
        }
        if f.height() > most && f.lines > 1 {
            f.bars = 1;
            f.lines = 1;
        }
        f
    }

    fn height(&self) -> Nm {
        match self.lines {
            0 => 0,
            n => FOOTER + (n - 1) * FOOTER_LINE,
        }
    }

    fn draw(&self, cv: &mut Canvas, cfg: &Config, body: Rect) {
        let first = body.y1 - self.height() + IN * 17 / 50;
        let x0 = body.x0;
        if self.bars > 0 {
            let ticks: Vec<(Nm, Nm)> = (0..=10)
                .map(|k| {
                    let len = match k {
                        0 | 10 => IN / 6,
                        5 => IN / 8,
                        _ => IN / 15,
                    };
                    (k * IN / 10, len)
                })
                .collect();
            bar(cv, cfg, Role::ScaleIn, (x0, first), &ticks, "1 IN");
        }
        if self.bars > 1 {
            let at = if self.beside {
                (x0 + SECOND_BAR, first)
            } else {
                (x0, first + FOOTER_LINE)
            };
            let ticks = [(0, IN / 6), (25 * MM / 2, IN / 10), (25 * MM, IN / 6)];
            bar(cv, cfg, Role::ScaleMm, at, &ticks, "25 MM");
        }
        if !self.note.is_empty() {
            let base = first + (self.lines - 1) * FOOTER_LINE - IN / 50;
            let wide = cv.flush_text(
                Role::Header,
                p(body.x1, base),
                Anchor::End,
                Font::Mono,
                self.note_size,
                0,
                &self.note,
            );
            let at = Rect {
                x0: body.x1 - wide,
                y0: base - self.note_size,
                x1: body.x1,
                y1: base,
            };
            cv.mark("/sheet/footer_note", at);
        }
    }
}

fn bar(
    cv: &mut Canvas,
    cfg: &Config,
    role: Role,
    (x, y): (Nm, Nm),
    ticks: &[(Nm, Nm)],
    name: &str,
) {
    let len = ticks.last().map_or(0, |t| t.0);
    let label = IN / 12 + text::width(Font::Mono, BAR_TEXT, 0, name);
    let all = Rect {
        x0: x,
        y0: y - IN / 6,
        x1: x + len + label,
        y1: y,
    };
    cv.mark("/sheet/scale_bars", all);
    let weight = cfg.sheet.rule_weight.min(750);
    cv.line(role, p(x, y), p(x + len, y), weight);
    for (at, up) in ticks {
        cv.line(role, p(x + at, y), p(x + at, y - up), weight);
    }
    cv.text(
        Role::Label,
        p(x + len + IN / 12, y - IN / 50),
        Anchor::Start,
        Font::Mono,
        BAR_TEXT,
        0,
        name,
    );
}

fn crop(cv: &mut Canvas, cfg: &Config, r: Rect) -> Rect {
    let t = Rect {
        x0: r.x0 + CROP,
        y0: r.y0 + CROP,
        x1: r.x1 - CROP,
        y1: r.y1 - CROP,
    };
    let w = cfg.sheet.rule_weight.min(500);
    let gap = CROP / 4;
    for (x0, x1) in [(r.x0, t.x0), (t.x1, r.x1)] {
        for (y0, y1) in [(r.y0, t.y0), (t.y1, r.y1)] {
            cv.mark("/sheet/crop_marks", Rect { x0, y0, x1, y1 });
        }
    }
    for y in [t.y0, t.y1] {
        cv.line(Role::Crop, p(r.x0, y), p(t.x0 - gap, y), w);
        cv.line(Role::Crop, p(r.x1, y), p(t.x1 + gap, y), w);
    }
    for x in [t.x0, t.x1] {
        cv.line(Role::Crop, p(x, r.y0), p(x, t.y0 - gap), w);
        cv.line(Role::Crop, p(x, r.y1), p(x, t.y1 + gap), w);
    }
    t
}

struct Tiles {
    count: i64,
    step: Nm,
    over: Nm,
    start: Nm,
}

impl Tiles {
    fn new(size: Nm, page: Nm, overlap: Nm) -> Self {
        let step = (page - overlap).max(page / 2) / 2 * 2;
        let over = page - step;
        let count = if size <= page {
            1
        } else {
            ((size - over + step - 1) / step).min(MOST_TILES)
        };
        let start = ((size - (count * step + over)) / 2).max(0);
        Self {
            count,
            step,
            over,
            start,
        }
    }
}

struct Tiling {
    window: Rect,
    across: Tiles,
    down: Tiles,
    all: Rect,
    wide: Nm,
}

impl Tiling {
    fn new(cfg: &Config, body: Rect) -> Self {
        let window = Rect {
            y1: body.y0 + body.h() / 2 * 2,
            ..body
        };
        let t = &cfg.tile;
        let across = Tiles::new(t.width, window.w(), t.overlap);
        let down = Tiles::new(t.height, window.h(), t.overlap);
        let whole = |size: Nm, l: &Tiles| size.min(l.count * l.step + l.over);
        let (tw, th) = (whole(t.width, &across), whole(t.height, &down));
        let all = Rect {
            x0: (t.width - tw) / 2,
            y0: (t.height - th) / 2,
            x1: (t.width + tw) / 2,
            y1: (t.height + th) / 2,
        };
        let (all, wide) = (grid::snug(cfg, all), all.w());
        Self {
            window,
            across,
            down,
            all,
            wide,
        }
    }
}

fn tiles(
    cfg: &Config,
    today: &str,
    (ladder, only): (i64, Option<i64>),
    body: Rect,
    marks: &Canvas,
) -> (Vec<Scene>, Count) {
    let (w, h) = cfg.paper.dims();
    let Tiling {
        window,
        across,
        down,
        all,
        ..
    } = Tiling::new(cfg, body);
    let mut big = Canvas::new(&cfg.ink);
    let count = with_footer(&mut big, cfg, all, today, ladder);

    let total = across.count * down.count;
    let mut out = Vec::new();
    for j in 0..down.count {
        for i in 0..across.count {
            if only.is_some_and(|n| n != j * across.count + i) {
                continue;
            }
            let dx = window.x0 - (across.start + i * across.step);
            let dy = window.y0 - (down.start + j * down.step);
            let seen = Rect {
                x0: window.x0 - dx,
                y0: window.y0 - dy,
                x1: window.x1 - dx,
                y1: window.y1 - dy,
            };
            let on_page = |item: &&Item| {
                let (b, r) = (item.bounds(), wt(item.weight));
                Rect::around(b.centre(), b.w() / 2 + r + 1, b.h() / 2 + r + 1).touches(&seen)
            };
            let target = Group {
                dx,
                dy,
                clip: Some(window),
                items: big.items.iter().filter(on_page).cloned().collect(),
            };
            let mut seams = Canvas::new(&cfg.ink);
            if cfg.tile.marks {
                let ends = [j > 0, j + 1 < down.count];
                let sides = [i > 0, i + 1 < across.count];
                align(&mut seams, cfg, window, (&across, &down), (ends, sides));
            }
            let mut around = marks.clone();
            if total > 1 && h - window.y1 >= IN / 4 {
                around.text(
                    Role::Label,
                    p(w / 2, window.y1 + SHEET_NAME),
                    Anchor::Middle,
                    Font::Mono,
                    7 * PT,
                    0,
                    &format!(
                        "SHEET {}/{total}, ROW {}, COLUMN {}",
                        j * across.count + i + 1,
                        j + 1,
                        i + 1
                    ),
                );
            }
            let plain = |items, clip| Group {
                dx: 0,
                dy: 0,
                clip,
                items,
            };
            let mut parts = moved(&big.parts, (dx, dy), window);
            parts.append(&mut seams.parts);
            parts.append(&mut around.parts);
            out.push(Scene {
                w,
                h,
                parts,
                groups: vec![
                    target,
                    plain(seams.items, Some(window)),
                    plain(around.items, None),
                ],
            });
        }
    }
    (out, count)
}

fn moved(parts: &[Part], (dx, dy): (Nm, Nm), window: Rect) -> Vec<Part> {
    let seen = |q: &Part| {
        let r = Rect {
            x0: (q.at.x0 + dx).max(window.x0),
            y0: (q.at.y0 + dy).max(window.y0),
            x1: (q.at.x1 + dx).min(window.x1),
            y1: (q.at.y1 + dy).min(window.y1),
        };
        let id = q.id.clone();
        (r.x0 <= r.x1 && r.y0 <= r.y1).then_some(Part { id, at: r })
    };
    parts.iter().filter_map(seen).collect()
}

pub struct Joined {
    pub scene: Scene,
    pub count: Count,
    pub sheets: Vec<Rect>,
}

pub fn joined(cfg: &Config, today: &str, ladder: i64) -> Joined {
    let Tiling {
        window,
        across,
        down,
        all,
        ..
    } = Tiling::new(cfg, inside(cfg, &mut Canvas::new(&cfg.ink)));
    let mut big = Canvas::new(&cfg.ink);
    let count = with_footer(&mut big, cfg, all, today, ladder);
    let (w, h) = cfg.paper.dims();
    let wide = |l: &Tiles, size: Nm| size.min(l.count * l.step + l.over);
    let clip = Rect {
        x1: window.x0 + wide(&across, cfg.tile.width),
        y1: window.y0 + wide(&down, cfg.tile.height),
        ..window
    };
    let mut sheets = Vec::new();
    let mut seams = Canvas::new(&cfg.ink);
    for j in 0..down.count {
        for i in 0..across.count {
            let (x0, y0) = (window.x0 + i * across.step, window.y0 + j * down.step);
            let at = Rect {
                x0,
                y0,
                x1: x0 + window.w(),
                y1: y0 + window.h(),
            };
            if cfg.tile.marks {
                let ends = [false, j + 1 < down.count];
                let sides = [false, i + 1 < across.count];
                align(&mut seams, cfg, at, (&across, &down), (ends, sides));
            }
            sheets.push(at);
        }
    }
    let (dx, dy) = (window.x0 - across.start, window.y0 - down.start);
    let mut parts = moved(&big.parts, (dx, dy), clip);
    parts.append(&mut seams.parts);
    let group = |(dx, dy), items| Group {
        dx,
        dy,
        clip: Some(clip),
        items,
    };
    Joined {
        scene: Scene {
            w: clip.x1 + w - window.x1,
            h: clip.y1 + h - window.y1,
            parts,
            groups: vec![group((dx, dy), big.items), group((0, 0), seams.items)],
        },
        count,
        sheets,
    }
}

fn align(
    cv: &mut Canvas,
    cfg: &Config,
    r: Rect,
    (across, down): (&Tiles, &Tiles),
    (ends, sides): ([bool; 2], [bool; 2]),
) {
    let weight = cfg.sheet.rule_weight.min(500);
    let c = r.centre();
    let arm = (IN / 8).min(r.w() / 8).min(r.h() / 8);
    let mut cross = |x: Nm, y: Nm| {
        cv.line(Role::Align, p(x - arm, y), p(x + arm, y), weight);
        cv.line(Role::Align, p(x, y - arm), p(x, y + arm), weight);
        cv.circle(Role::Align, p(x, y), arm / 2, weight);
        cv.mark("/tile/marks", Rect::around(p(x, y), arm, arm));
    };
    let ends = [(ends[0], -1, 0), (ends[1], 1, 0)];
    let sides = [(sides[0], 0, -1), (sides[1], 0, 1)];
    for (on, v, u) in ends.into_iter().chain(sides) {
        if !on {
            continue;
        }
        for k in [-1, 1] {
            if v != 0 {
                cross(c.x + k * r.w() / 4, c.y + v * (down.step / 2));
            } else {
                cross(c.x + u * (across.step / 2), c.y + k * r.h() / 4);
            }
        }
    }
}
