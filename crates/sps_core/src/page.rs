//! What goes around the target: header, data card, footer, crop marks and
//! tiled pages.

use crate::card;
use crate::fields::{small_note, square_note};
use crate::grid;
use crate::model::{Config, FieldId, GridStyle};
use crate::parts::Part;
use crate::place::wt;
use crate::scene::{p, Anchor, Canvas, Group, Item, Rect, Role, Scene};
use crate::targets::{self, Count, Want};
use crate::text::{self, Font, PT};
use crate::units::{fmt_distance, Nm, IN, MM};
use std::borrow::Cow;

const HEADER: Nm = IN / 2;
const FOOTER: Nm = IN / 2;
/// Between the grid and the data card.
const CARD_GAP: Nm = IN / 5;
/// Each extra line of a footer too narrow for one.
const FOOTER_LINE: Nm = IN * 3 / 10;
/// Kept free around the sheet for crop marks.
const CROP: Nm = IN / 5;
/// Tiled pages each way. A 10 ft target on Letter takes 19.
const MOST_TILES: i64 = 20;

/// The paper inside its margins and any crop marks, which go on `marks`.
fn inside(cfg: &Config, marks: &mut Canvas) -> Rect {
    let (w, h) = cfg.paper.dims();
    let m = cfg.paper.margin;
    let body = Rect {
        x0: m,
        y0: m,
        x1: w - m,
        y1: h - m,
    };
    // The smallest paper has no room to spare for them.
    match cfg.sheet.crop_marks && body.w().min(body.h()) >= 2 * IN {
        true => crop(marks, cfg, body),
        false => body,
    }
}

/// How many targets one sheet holds, as [`pages`] draws them.
pub fn count(cfg: &Config) -> Count {
    counted(cfg, Want::Count)
}

/// Only the numbers in it, which takes much less time.
pub fn number(cfg: &Config) -> Count {
    counted(cfg, Want::Number)
}

fn counted(cfg: &Config, want: Want) -> Count {
    let mut body = inside(cfg, &mut Canvas::new(&cfg.ink));
    if cfg.tile.on {
        body = Tiling::new(cfg, body).all;
    } else {
        body = grid::snug(cfg, body);
        body.y1 -= Footer::new(cfg, body, "").height();
    }
    targets::count(cfg, share_out(cfg, body).0, want)
}

/// Every page of one target, and how many targets they show; `ladder` counts
/// load development sheets. `only` picks one of the tiles.
pub fn pages(cfg: &Config, today: &str, ladder: i64, only: Option<i64>) -> (Vec<Scene>, Count) {
    let (w, h) = cfg.paper.dims();
    let mut marks = Canvas::new(&cfg.ink);
    let mut body = inside(cfg, &mut marks);
    if cfg.tile.on {
        return tiles(cfg, today, (ladder, only), body, &marks);
    }
    body = grid::snug(cfg, body);
    let foot = Footer::new(cfg, body, "");
    let mut cv = marks;
    foot.draw(&mut cv, cfg, body);
    body.y1 -= foot.height();
    let count = compose(&mut cv, cfg, body, today, ladder);
    (vec![Scene::drawn(w, h, cv)], count)
}

/// The width there is for the grid, before it is made to end on a line.
pub fn grid_width(cfg: &Config) -> Nm {
    let body = inside(cfg, &mut Canvas::new(&cfg.ink));
    match cfg.tile.on {
        true => Tiling::new(cfg, body).wide,
        false => body.w(),
    }
}

/// How many pages one target takes.
pub fn per_sheet(cfg: &Config) -> i64 {
    if !cfg.tile.on {
        return 1;
    }
    let t = Tiling::new(cfg, inside(cfg, &mut Canvas::new(&cfg.ink)));
    t.across.count * t.down.count
}

fn has_header(r: Rect) -> bool {
    r.h() >= 2 * HEADER
}

/// Header, grid with its targets, and data card, filling `r`.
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

/// The target's part of `r`, and the settings with the card fields that fit.
fn share_out(cfg: &Config, mut r: Rect) -> (Rect, Cow<'_, Config>) {
    if has_header(r) {
        r.y0 += HEADER;
    }
    // The target always keeps some room: card fields that would take it are
    // left out, last ones first.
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
    // An even height puts the centre on a whole nanometre.
    r.y1 = r.y0 + r.h() / 2 * 2;
    (r, card)
}

fn header(cv: &mut Canvas, cfg: &Config, r: Rect, every: i64) {
    let s = &cfg.sheet;
    let name = match s.title.trim() {
        "" => cfg.style.label(),
        t => t,
    };
    let distance = fmt_distance(cfg.distance, cfg.units.distance).to_uppercase();
    let title = match (s.show_title, s.show_distance) {
        (true, true) => format!("{name}, {distance}"),
        (true, false) => name.into(),
        (false, true) => distance.clone(),
        (false, false) => String::new(),
    }
    .to_uppercase();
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

    // The logo and name are always there. On narrow paper the type gets smaller,
    // then the note goes, then the title is cut short or left out.
    struct Piece<'a>(Font, Nm, i64, &'a str);
    let logo = LOGO + LOGO_GAP;
    let gap = |k: Nm| IN / 4 * k / 100;
    let sizes = |k: Nm, note: &str| {
        let brand_w = text::width(Font::Display, BRAND * k / 100, BRAND_TRACK, NAME);
        let title_w = text::width(Font::Label, TITLE * k / 100, TITLE_TRACK, &title);
        let note_w = text::width(Font::Mono, NOTE * k / 100, 0, note);
        (brand_w + gap(k) + title_w, note_w)
    };
    let fits = |k: Nm, note: &str| {
        let (left, right) = sizes(k, note);
        logo + left + if note.is_empty() { 0 } else { right + IN / 5 } <= r.w()
    };
    // Slightly smaller type is better than a title off the centre line.
    let centred = |k: Nm, note: &str| {
        let title_w = text::width(Font::Label, TITLE * k / 100, TITLE_TRACK, &title);
        let (left, right) = sizes(k, note);
        let beside = (logo + left - gap(k) - title_w).max(right);
        !title.is_empty() && title_w / 2 + beside + TITLE_CLEAR <= r.w() / 2
    };
    let largest = |least: Nm, note, ok: &dyn Fn(Nm, &str) -> bool| {
        let k = (least..=20).rev().map(|k| k * 5).find(|k| ok(*k, note))?;
        Some((k, note))
    };
    let (k, note) = largest(16, note.as_str(), &centred)
        .or_else(|| largest(13, note.as_str(), &fits))
        .or_else(|| largest(13, "", &fits))
        .unwrap_or_else(|| {
            let name = |k: Nm| text::width(Font::Display, BRAND * k / 100, BRAND_TRACK, NAME);
            let k = (20..=65).rev().find(|k| logo + name(*k) <= r.w());
            (k.unwrap_or(20), "")
        });

    let base = r.y0 + HEADER_BASE;
    let mid = base - Font::Display.cap(BRAND) / 2;
    cv.logo(p(r.x0 + LOGO / 2, mid), LOGO);
    let base = mid + Font::Display.cap(BRAND * k / 100) / 2;
    let mut x = r.x0 + logo;
    let mut put = |x: Nm, anchor, t: Piece| {
        let Piece(font, size, track, s) = t;
        let size = size * k / 100;
        cv.text(Role::Header, p(x, base), anchor, font, size, track, s)
    };
    let brand = x + put(
        x,
        Anchor::Start,
        Piece(Font::Display, BRAND, BRAND_TRACK, NAME),
    );
    x = brand + gap(k);
    let title = card::fit(
        Font::Label,
        TITLE * k / 100,
        &title,
        // `fit` leaves out letter spacing.
        (r.x1 - x) - TITLE * k / 100 * TITLE_TRACK / 1000 * title.chars().count() as Nm,
    );
    let note_w = match note {
        "" => 0,
        _ => put(r.x1, Anchor::End, Piece(Font::Mono, NOTE, 0, note)),
    };
    let rule = r.y0 + HEADER_RULE;
    let line = |x0: Nm, x1: Nm| Rect {
        x0,
        y0: r.y0,
        x1,
        y1: rule,
    };
    let mut parts = Vec::new();
    if note_w > 0 {
        parts.push(("/sheet/scale_note", line(r.x1 - note_w, r.x1)));
    }
    if !title.is_empty() {
        // Centred on the sheet, or between its neighbours if they are in the way.
        let half = text::width(Font::Label, TITLE * k / 100, TITLE_TRACK, &title) / 2;
        let end = r.x1 - note_w;
        let middle = r.centre().x;
        let at = if centred(k, note) {
            middle
        } else {
            ((brand + end) / 2).max(x + half)
        };
        put(
            at,
            Anchor::Middle,
            Piece(Font::Label, TITLE, TITLE_TRACK, &title),
        );
        // The distance is the last part of it, unless that was cut off.
        let (x0, x1) = (at - half, at + half);
        let from = match s.show_distance && title.ends_with(&distance) {
            true => {
                let size = TITLE * k / 100;
                x1 - text::width(Font::Label, size, TITLE_TRACK, &distance)
            }
            false => x1,
        };
        if from > x0 && s.show_title {
            parts.push(("/sheet/show_title", line(x0, from)));
        }
        if from < x1 {
            parts.push(("/sheet/show_distance", line(from.max(x0), x1)));
        }
    }
    parts.iter().for_each(|(id, at)| cv.mark(id, *at));
    let at = Rect {
        y0: rule,
        ..line(r.x0, r.x1)
    };
    cv.mark("/sheet/rule_weight", at);
    cv.line(Role::Header, p(r.x0, rule), p(r.x1, rule), s.rule_weight);
}

/// On every target; not a setting.
pub const NAME: &str = "SONG PRECISION SYSTEMS";
pub const BRAND: Nm = 19 * PT / 2;
pub const BRAND_TRACK: i64 = 140;
pub const LOGO: Nm = IN * 4 / 15;
pub const LOGO_GAP: Nm = IN / 9;
/// From the top margin to the header's text and its line.
pub const HEADER_BASE: Nm = IN * 23 / 100;
pub const HEADER_RULE: Nm = IN * 9 / 25;
const TITLE: Nm = 19 * PT / 2;
const TITLE_TRACK: i64 = 100;
/// Kept free on both sides of a title on the centre line.
const TITLE_CLEAR: Nm = IN / 6;
pub const NOTE: Nm = 9 * PT;

/// The scale bars and the note about printing at 100%.
struct Footer {
    /// 0 = none, 1 = the 1 in bar, 2 = both.
    bars: usize,
    /// Both bars side by side.
    beside: bool,
    note: String,
    note_size: Nm,
    note_room: Nm,
    lines: Nm,
}

const BAR_TEXT: Nm = 9 * PT;
/// Where the 25 mm bar starts when it shares a line.
const SECOND_BAR: Nm = IN * 173 / 100;

impl Footer {
    fn new(cfg: &Config, body: Rect, sheet: &str) -> Self {
        let note = Self::note(cfg, sheet);
        let label = |s| IN / 12 + text::width(Font::Mono, BAR_TEXT, 0, s);
        let both = SECOND_BAR + 25 * MM + label("25 MM");
        let bars = if cfg.sheet.scale_bars { 2 } else { 0 };
        let beside = both <= body.w();
        let mut f = Self {
            bars,
            beside,
            note,
            note_size: 42 * PT / 5,
            note_room: 0,
            lines: 0,
        };
        let used = if bars > 0 { both + IN / 5 } else { 0 };
        let width = |f: &Self| text::width(Font::Mono, f.note_size, 0, &f.note);
        let shared = body.w() - used;
        while width(&f) > shared.max(IN) && f.note_size > 6 * PT {
            f.note_size -= PT / 2;
        }
        let own_line = bars > 0 && width(&f) > shared;
        f.note_room = if own_line { body.w() } else { shared };
        f.note = card::fit(Font::Mono, f.note_size, &f.note, f.note_room);
        let bar_lines = match (bars, beside) {
            (0, _) => 0,
            (_, true) => 1,
            _ => 2,
        };
        let note_lines = Nm::from(!f.note.is_empty() && (own_line || bars == 0));
        f.lines = bar_lines + note_lines;
        // A very small sheet keeps the bars and gives up the rest.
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

    fn note(cfg: &Config, sheet: &str) -> String {
        let typed = cfg.sheet.footer_note.trim().to_uppercase();
        match (typed.is_empty(), sheet.is_empty()) {
            (false, false) => format!("{}. {sheet}", typed.trim_end_matches('.')),
            _ => typed + sheet,
        }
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
            let wide = cv.text(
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
    // Heavy settings for other lines would hide the ticks.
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

/// Marks at the corners of what is left, all inside the margins.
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

/// How one direction of a tiled target is shared out.
struct Tiles {
    count: i64,
    step: Nm,
    /// The first page's edge, in the target's own coordinates.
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
        // The pages as a whole are centred on the target.
        let start = (size - (count * step + over)) / 2;
        Self { count, step, start }
    }
}

/// A target shared out over several pages.
struct Tiling {
    foot: Footer,
    /// The part of each page that shows the target.
    window: Rect,
    across: Tiles,
    down: Tiles,
    /// The whole target, in its own coordinates.
    all: Rect,
    /// Its width before the grid is made to end on a line.
    wide: Nm,
}

impl Tiling {
    fn new(cfg: &Config, body: Rect) -> Self {
        // The note's length changes with the page number; make room for the longest.
        let longest = "SHEET 888/888, ROW 88, COLUMN 88";
        let foot = Footer::new(cfg, body, longest);
        let window = Rect {
            y1: body.y0 + (body.h() - foot.height()) / 2 * 2,
            ..body
        };
        let t = &cfg.tile;
        let across = Tiles::new(t.width, window.w(), t.overlap);
        let down = Tiles::new(t.height, window.h(), t.overlap);
        let whole = |size: Nm, l: &Tiles, page: Nm| size.min(l.count * l.step + page - l.step);
        let (tw, th) = (
            whole(t.width, &across, window.w()),
            whole(t.height, &down, window.h()),
        );
        let all = Rect {
            x0: (t.width - tw) / 2,
            y0: (t.height - th) / 2,
            x1: (t.width + tw) / 2,
            y1: (t.height + th) / 2,
        };
        let (all, wide) = (grid::snug(cfg, all), all.w());
        Self {
            foot,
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
        mut foot,
        window,
        across,
        down,
        all,
        ..
    } = Tiling::new(cfg, body);
    let mut big = Canvas::new(&cfg.ink);
    let count = compose(&mut big, cfg, all, today, ladder);

    let total = across.count * down.count;
    let mut out = Vec::new();
    for j in 0..down.count {
        for i in 0..across.count {
            if only.is_some_and(|n| n != j * across.count + i) {
                continue;
            }
            let dx = window.x0 - (across.start + i * across.step);
            let dy = window.y0 - (down.start + j * down.step);
            // Only what this page shows, so files stay small.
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
                align(&mut seams, cfg, window, &across, &down, (i, j));
            }
            let mut around = marks.clone();
            if !foot.note.is_empty() {
                let sheet = format!(
                    "SHEET {}/{total}, ROW {}, COLUMN {}",
                    j * across.count + i + 1,
                    j + 1,
                    i + 1
                );
                let note = Footer::note(cfg, &sheet);
                foot.note = card::fit(Font::Mono, foot.note_size, &note, foot.note_room);
            }
            foot.draw(&mut around, cfg, body);
            let plain = |items, clip| Group {
                dx: 0,
                dy: 0,
                clip,
                items,
            };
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
            let mut parts: Vec<Part> = big.parts.iter().filter_map(seen).collect();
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

/// Crosses along the middle of each overlap. Both sheets print the same ones,
/// so the sheets are lined up when the crosses meet.
fn align(cv: &mut Canvas, cfg: &Config, r: Rect, across: &Tiles, down: &Tiles, (i, j): (i64, i64)) {
    let weight = cfg.sheet.rule_weight.min(500);
    let c = r.centre();
    let arm = (IN / 8).min(r.w() / 8).min(r.h() / 8);
    let mut cross = |x: Nm, y: Nm| {
        cv.line(Role::Align, p(x - arm, y), p(x + arm, y), weight);
        cv.line(Role::Align, p(x, y - arm), p(x, y + arm), weight);
        cv.circle(Role::Align, p(x, y), arm / 2, weight);
        cv.mark("/tile/marks", Rect::around(p(x, y), arm, arm));
    };
    let ends = [(j > 0, -1, 0), (j + 1 < down.count, 1, 0)];
    let sides = [(i > 0, 0, -1), (i + 1 < across.count, 0, 1)];
    for (on, v, u) in ends.into_iter().chain(sides) {
        if !on {
            continue;
        }
        for k in [-1, 1] {
            // Half a step from the centre is the middle of the overlap.
            if v != 0 {
                cross(c.x + k * r.w() / 4, c.y + v * (down.step / 2));
            } else {
                cross(c.x + u * (across.step / 2), c.y + k * r.h() / 4);
            }
        }
    }
}
