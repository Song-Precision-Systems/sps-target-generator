use crate::units::Nm;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use ttf_parser::{Face, GlyphId, OutlineBuilder, Tag};

pub const PT: Nm = 352_778;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Display,
    Label,
    Mono,
}

fn faces() -> &'static [Face<'static>; 3] {
    static FACES: OnceLock<[Face<'static>; 3]> = OnceLock::new();
    FACES.get_or_init(|| {
        let load = |b: &'static [u8]| Face::parse(b, 0).expect("bundled font");
        let mut inter = load(include_bytes!("../assets/fonts/inter.ttf"));
        inter.set_variation(Tag::from_bytes(b"wght"), 600.0);
        [
            load(include_bytes!("../assets/fonts/tomorrow-700.ttf")),
            inter,
            load(include_bytes!("../assets/fonts/mono-500.ttf")),
        ]
    })
}

impl Font {
    fn face(self) -> &'static Face<'static> {
        &faces()[self as usize]
    }

    pub fn cap(self, size: Nm) -> Nm {
        let f = self.face();
        let h = f.capital_height().filter(|h| *h > 0).unwrap_or(700);
        size * h as i64 / f.units_per_em() as i64
    }

    pub fn has(self, c: char) -> bool {
        [self, Font::Label, Font::Mono]
            .iter()
            .any(|f| f.face().glyph_index(c).is_some())
    }

    fn glyph(self, c: char) -> Option<(&'static Face<'static>, GlyphId)> {
        let own = self.face();
        std::iter::once(own)
            .chain([Font::Label.face(), Font::Mono.face()])
            .find_map(|f| f.glyph_index(c).map(|g| (f, g)))
            .or_else(|| own.glyph_index('?').map(|g| (own, g)))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Outline {
    glyphs: Vec<(Arc<Glyph>, f64)>,
    pub width: Nm,
    pub blank: (Nm, Nm),
}

#[derive(Debug)]
struct Glyph {
    start: (i64, i64),
    path: String,
}

fn milli(nm: f64) -> i64 {
    (nm / 25.4).round() as i64
}

pub(crate) fn write_fixed(out: &mut String, v: i64, one: u64) {
    let mut text = [0u8; 28];
    let mut at = text.len();
    let mut put = |b: u8| {
        at -= 1;
        text[at] = b;
    };
    let (mut whole, mut part) = (v.unsigned_abs() / one, v.unsigned_abs() % one);
    if part > 0 {
        let mut left = one;
        while part % 10 == 0 {
            (part, left) = (part / 10, left / 10);
        }
        while left > 1 {
            put(b'0' + (part % 10) as u8);
            (part, left) = (part / 10, left / 10);
        }
        put(b'.');
    }
    loop {
        put(b'0' + (whole % 10) as u8);
        whole /= 10;
        if whole == 0 {
            break;
        }
    }
    if v < 0 {
        put(b'-');
    }
    out.push_str(std::str::from_utf8(&text[at..]).unwrap_or_default());
}

fn write_milli(out: &mut String, v: i64) {
    write_fixed(out, v, 1000);
}

struct Pen {
    k: f64,
    start: Option<(i64, i64)>,
    at: (i64, i64),
    from: (i64, i64),
    path: String,
}

impl Pen {
    fn point(&self, x: f32, y: f32) -> (i64, i64) {
        let round = |v: f32| milli(f64::from(v) * self.k / 10.0) * 10;
        (round(x), round(-y))
    }

    fn put(&mut self, command: char, points: &[(f32, f32)]) {
        self.path.push(command);
        let mut last = self.at;
        for (n, &(x, y)) in points.iter().enumerate() {
            last = self.point(x, y);
            for (m, v) in [last.0 - self.at.0, last.1 - self.at.1]
                .into_iter()
                .enumerate()
            {
                if n + m > 0 && v >= 0 {
                    self.path.push(' ');
                }
                write_milli(&mut self.path, v);
            }
        }
        self.at = last;
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        if self.start.is_none() {
            self.at = self.point(x, y);
            self.start = Some(self.at);
        } else {
            self.put('m', &[(x, y)]);
        }
        self.from = self.at;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.put('l', &[(x, y)]);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.put('q', &[(a, b), (x, y)]);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.put('c', &[(a, b), (c, d), (x, y)]);
    }
    fn close(&mut self) {
        self.path.push('z');
        self.at = self.from;
    }
}

type Found = Option<(&'static Face<'static>, GlyphId, u16)>;

thread_local! {
    static FOUND: RefCell<HashMap<(Font, char), Found>> = RefCell::default();
    static PLAIN: RefCell<[[Option<Found>; 128]; 3]> = const { RefCell::new([[None; 128]; 3]) };
    static GLYPHS: RefCell<HashMap<(Font, char, Nm), Arc<Glyph>>> = RefCell::default();
}

const MOST_GLYPHS: usize = 2000;

fn found(font: Font, c: char) -> Found {
    let look = || {
        let (face, g) = font.glyph(c)?;
        Some((face, g, face.glyph_hor_advance(g).unwrap_or(0)))
    };
    if c.is_ascii() {
        PLAIN.with_borrow_mut(|all| *all[font as usize][c as usize].get_or_insert_with(look))
    } else {
        FOUND.with_borrow_mut(|all| *all.entry((font, c)).or_insert_with(look))
    }
}

fn glyph(font: Font, c: char, size: Nm, face: &Face, g: GlyphId) -> Arc<Glyph> {
    GLYPHS.with_borrow_mut(|all| {
        if all.len() > MOST_GLYPHS {
            all.clear();
        }
        let made = all.entry((font, c, size)).or_insert_with(|| {
            let mut pen = Pen {
                k: size as f64 / f64::from(face.units_per_em()),
                start: None,
                at: (0, 0),
                from: (0, 0),
                path: String::new(),
            };
            face.outline_glyph(g, &mut pen);
            Arc::new(Glyph {
                start: pen.start.unwrap_or_default(),
                path: pen.path,
            })
        });
        Arc::clone(made)
    })
}

fn advance(
    font: Font,
    size: Nm,
    tracking: i64,
    text: &str,
    mut each: impl FnMut(char, f64, &Face, GlyphId),
) -> Nm {
    let track = size as f64 * tracking as f64 / 1000.0;
    let mut x = 0.0;
    for c in text.chars() {
        let Some((face, g, wide)) = found(font, c) else {
            continue;
        };
        each(c, x, face, g);
        x += f64::from(wide) * (size as f64 / f64::from(face.units_per_em())) + track;
    }
    if x > 0.0 {
        x -= track;
    }
    x.round() as Nm
}

pub fn outline(font: Font, size: Nm, tracking: i64, text: &str) -> Outline {
    let mut glyphs = Vec::with_capacity(text.len());
    let width = advance(font, size, tracking, text, |c, x, face, g| {
        let g = glyph(font, c, size, face, g);
        if !g.path.is_empty() {
            glyphs.push((g, x));
        }
    });
    Outline {
        glyphs,
        width,
        blank: (0, 0),
    }
}

pub fn width(font: Font, size: Nm, tracking: i64, text: &str) -> Nm {
    advance(font, size, tracking, text, |_, _, _, _| {})
}

pub fn sides(font: Font, size: Nm, text: &str) -> (Nm, Nm) {
    let side = |c: Option<char>, end: bool| {
        let (face, g, wide) = c.and_then(|c| found(font, c))?;
        let ink = face.glyph_bounding_box(g)?;
        let blank = match end {
            true => i64::from(wide) - i64::from(ink.x_max),
            false => i64::from(ink.x_min),
        };
        Some(size * blank / i64::from(face.units_per_em()))
    };
    let (first, last) = (text.chars().next(), text.chars().last());
    (
        side(first, false).unwrap_or(0),
        side(last, true).unwrap_or(0),
    )
}

impl Outline {
    pub fn write(&self, d: &mut String, x: Nm, y: Nm) {
        let size = |g: &Glyph| g.path.len() + 24;
        d.reserve(self.glyphs.iter().map(|g| size(&g.0)).sum());
        let y = milli(y as f64);
        for (g, at) in &self.glyphs {
            d.push('M');
            write_milli(d, milli(x as f64 + at) + g.start.0);
            d.push(' ');
            write_milli(d, y + g.start.1);
            d.push_str(&g.path);
        }
    }
}
