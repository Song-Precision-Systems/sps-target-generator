//! Every setting on a sheet. A built-in target is only a preset of these.

use crate::units::*;
use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

macro_rules! choices {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $var:ident = $label:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$vm])* $var),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$var),+];
            pub fn label(self) -> &'static str {
                match self { $(Self::$var => $label),+ }
            }
            /// The stored name, as it appears in JSON.
            pub fn key(self) -> String {
                Self::options()[self as usize].0.clone()
            }
            /// Every stored name and label, in order.
            pub fn options() -> &'static [(String, String)] {
                static ALL: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
                    let key = |v| match serde_json::to_value(v) {
                        Ok(Value::String(s)) => s,
                        _ => String::new(),
                    };
                    $name::ALL.iter().map(|v| (key(v), v.label().to_string())).collect()
                });
                &ALL
            }
        }
    };
}

choices!(Style {
    #[default] SightIn = "Sight-In Grid",
    DotDrill = "Dot Drill",
    LoadDev = "Load Development",
    TallTarget = "Tall Target",
    BoxTest = "Box Test",
    MultiBull = "Multi-Bull",
    AimGrid = "Diamond Grid",
    Ladder = "Angular Ladder",
    Steel = "Reduced Steel",
    PlateRack = "ELR Plate Rack",
    Blank = "Blank Grid",
});
choices!(PaperSize {
    #[default] Letter = "Letter 8.5 \u{d7} 11 in",
    Legal = "Legal 8.5 \u{d7} 14 in",
    Tabloid = "Tabloid 11 \u{d7} 17 in",
    A4 = "A4 210 \u{d7} 297 mm",
    A3 = "A3 297 \u{d7} 420 mm",
    Custom = "Custom",
});
choices!(Orientation { #[default] Portrait = "Portrait", Landscape = "Landscape" });
choices!(GridStyle {
    #[default] Solid = "Solid",
    DottedMinor = "Dotted Minor",
    Dots = "Dots",
    Crosses = "Crosses",
    EdgeTicks = "Edge Ticks",
    None = "None",
});
choices!(GridExtent { #[default] Sheet = "Full Sheet", Target = "Per Target" });
choices!(
    /// What the grid ends on. Squares are never stretched: the grid is made a
    /// little smaller to end on a line.
    GridEdge {
        #[default] Cut = "Edge",
        Division = "Divisions",
        Square = "Squares",
    }
);
choices!(AimShape {
    #[default] Diamond = "Diamond",
    Dot = "Dot",
    Square = "Square",
    Cross = "Cross",
    Ring = "Circle",
    None = "None",
});
choices!(DotOrder {
    #[default] EachRow = "Smaller Each Row",
    EachDot = "Smaller Each Dot",
    EachRowUp = "Larger Each Row",
    EachDotUp = "Larger Each Dot",
});
choices!(LabelSide { #[default] Below = "Below", Above = "Above" });
choices!(LadderKind { #[default] Charge = "Charge", Seating = "Seating Depth" });
choices!(ChargeUnit { #[default] Gr = "gr", G = "g" });

impl ChargeUnit {
    /// As [`UnitToken::Weight`](crate::units::UnitToken::Weight) counts it.
    pub fn weight(self) -> i64 {
        match self {
            Self::Gr => GRAIN,
            Self::G => GRAM,
        }
    }
}
choices!(Pattern { #[default] X = "X", Grid = "Grid", Diamond = "Diamond", Row = "Row" });
choices!(Corner {
    #[default] BottomLeft = "Bottom Left",
    TopLeft = "Top Left",
    TopRight = "Top Right",
    BottomRight = "Bottom Right",
});
choices!(Turn { #[default] Clockwise = "Clockwise", Counter = "Counter-Clockwise" });
choices!(PlateShape {
    #[default] Torso = "Torso",
    Gong = "Gong",
    Square = "Square",
    Diamond = "Diamond",
});
choices!(Format { #[default] Pdf = "PDF", Png = "PNG", Svg = "SVG" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Units {
    pub length: LengthUnit,
    pub distance: DistanceUnit,
    pub angle: AngleUnit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Paper {
    pub size: PaperSize,
    /// Used when `size` is Custom.
    pub width: Nm,
    pub height: Nm,
    pub orientation: Orientation,
    pub margin: Nm,
}

impl Default for Paper {
    fn default() -> Self {
        Self {
            size: PaperSize::Letter,
            width: 8 * IN,
            height: 10 * IN,
            orientation: Orientation::Portrait,
            margin: IN / 2,
        }
    }
}

impl Paper {
    /// Width and height in the chosen orientation. Always even, so the centre
    /// line is an exact position.
    pub fn dims(&self) -> (Nm, Nm) {
        let (a, b) = match self.size {
            PaperSize::Letter => (17 * IN / 2, 11 * IN),
            PaperSize::Legal => (17 * IN / 2, 14 * IN),
            PaperSize::Tabloid => (11 * IN, 17 * IN),
            PaperSize::A4 => (210 * MM, 297 * MM),
            PaperSize::A3 => (297 * MM, 420 * MM),
            PaperSize::Custom => (self.width / 2 * 2, self.height / 2 * 2),
        };
        match self.orientation {
            // Custom sizes are typed as width x height, so portrait keeps them as typed.
            Orientation::Portrait => (a, b),
            Orientation::Landscape => (b, a),
        }
    }
}

/// Splits one large target across several sheets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tile {
    pub on: bool,
    pub width: Nm,
    pub height: Nm,
    pub overlap: Nm,
    pub marks: bool,
}

impl Default for Tile {
    fn default() -> Self {
        Self {
            on: false,
            width: 15 * IN,
            height: 20 * IN,
            overlap: IN / 2,
            marks: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grid {
    pub style: GridStyle,
    pub square: Size,
    pub divisions: i64,
    pub major_every: i64,
    pub extent: GridExtent,
    pub edge: GridEdge,
    pub border: bool,
    pub minor_weight: u32,
    pub square_weight: u32,
    pub major_weight: u32,
    pub border_weight: u32,
    pub minor_color: String,
    pub major_color: String,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            style: GridStyle::Solid,
            square: Size::nm(IN),
            divisions: 5,
            major_every: 1,
            extent: GridExtent::Sheet,
            edge: GridEdge::Cut,
            border: true,
            minor_weight: 100,
            square_weight: 250,
            major_weight: 500,
            border_weight: 750,
            minor_color: "#000000".into(),
            major_color: "#000000".into(),
        }
    }
}

/// Rows or columns. A 120 in tiled sheet has room for about 60 of 1 in dots.
pub const MOST_ROWS: i64 = 100;
/// The longest side of a sheet, and the largest anything on one can be: 10 ft.
pub const LARGEST: Nm = 120 * IN;

/// Targets that can be placed by hand on one sheet.
pub const MOST_SPOTS: usize = 400;

/// One target placed by hand. What is None is as it is for all of them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    /// Right of and below the middle of the target area.
    pub x: Nm,
    pub y: Nm,
    pub size: Option<Size>,
    pub line: Option<u32>,
    pub shape: Option<AimShape>,
    pub dot: Option<Size>,
}

/// Where targets sit. Shared by every style.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    /// 0 = as many as the sheet has room for, or one if one target fills it.
    pub rows: i64,
    pub cols: i64,
    /// None = spread evenly over the sheet.
    pub spacing_x: Option<Size>,
    pub spacing_y: Option<Size>,
    pub snap: bool,
    pub auto_centre: bool,
    pub offset_x: Nm,
    pub offset_y: Nm,
    pub numbering: bool,
    pub line_weight: u32,
    pub text_size: u32,
    /// Every target is where `spots` says, instead of in rows and columns.
    pub custom: bool,
    pub spots: Vec<Spot>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            rows: 0,
            cols: 0,
            spacing_x: None,
            spacing_y: None,
            snap: true,
            auto_centre: true,
            offset_x: 0,
            offset_y: 0,
            numbering: false,
            line_weight: 1000,
            text_size: 8000,
            custom: false,
            spots: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aim {
    pub shape: AimShape,
    pub size: Size,
    pub weight: u32,
    pub filled: bool,
    /// Dot at the exact centre; 0 = none.
    pub dot: Size,
    /// What the one in the middle of the others has of its own. Its place is
    /// not used.
    pub centre: Spot,
}

impl Default for Aim {
    fn default() -> Self {
        Self {
            shape: AimShape::Diamond,
            size: Size::nm(IN),
            weight: 2000,
            filled: false,
            dot: Size::thou(130),
            centre: Spot::default(),
        }
    }
}

macro_rules! options {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $f:ident : $t:ty = $d:expr),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $name { $($(#[$fm])* pub $f: $t),+ }
        impl Default for $name { fn default() -> Self { Self { $($f: $d),+ } } }
    };
}

options!(SightOpts {
    /// As many aim points as suit the sheet, or else one.
    fill: bool = true,
    cross: bool = true,
    cross_weight: u32 = 1000,
    /// A dot where shots should land at this distance for a zero farther out.
    zero: bool = false,
    zero_dot: Size = Size::nm(IN / 4),
    /// Centre of the bore to centre of the scope.
    scope_height: Nm = 2 * IN,
    /// Feet per second.
    speed: i64 = 2700,
    zero_distance: Nm = 100 * YD
});
options!(DotOpts {
    largest: Size = Size::nm(IN),
    smallest: Size = Size::nm(IN / 2),
    /// None = even steps from largest to smallest.
    step: Option<Size> = None,
    order: DotOrder = DotOrder::EachRow,
    number_side: LabelSide = LabelSide::Below,
});
options!(LoadOpts {
    kind: LadderKind = LadderKind::Charge,
    unit: ChargeUnit = ChargeUnit::Gr,
    /// Thousandths of a grain (or gram).
    charge_start: i64 = 41_000,
    charge_step: i64 = 300,
    seat_start: Nm = 71_120_000,
    seat_step: Nm = 76_200,
    bull: Size = Size::nm(IN),
    rings: i64 = 1,
    label_side: LabelSide = LabelSide::Below,
    shots: i64 = 3,
    round_robin: bool = true,
    fields: bool = true,
});
options!(TallOpts {
    tick: Size = Size::angle(1000, AngleUnit::Moa),
    /// 0 = as many as the sheet holds.
    range: i64 = 0,
    line_height: Option<Size> = None,
    label_every: i64 = 5,
    tick_width: Size = Size::thou(500),
    major_width: Size = Size::nm(IN),
    line_weight: u32 = 1500,
});
options!(BoxOpts {
    size: Size = Size::angle(4000, AngleUnit::Moa),
    start: Corner = Corner::BottomLeft,
    turn: Turn = Turn::Clockwise,
    ring: Size = Size::thou(750),
    zero_mark: bool = true,
    labels: bool = true,
    clicks: bool = true,
    click: Size = Size::angle(250, AngleUnit::Moa),
    text_1: String = String::new(),
    text_2: String = String::new(),
    text_3: String = String::new(),
    text_4: String = String::new(),
});
options!(BullOpts {
    /// 0 = as many as the sheet has room for.
    count: i64 = 0,
    pattern: Pattern = Pattern::X,
    spacing: Option<Size> = None,
    outer: Size = Size::thou(1500),
    inner: Size = Size::thou(500),
    rings: i64 = 3,
});
options!(LadderOpts {
    tick: Size = Size::angle(1000, AngleUnit::Moa),
    range: i64 = 0,
    label_every: i64 = 1,
    halves: bool = true,
    horizontal: bool = true,
    vertical: bool = true,
    tick_width: Size = Size::thou(300),
});
options!(SteelOpts {
    shape: PlateShape = PlateShape::Torso,
    plate: Size = Size::nm(3 * IN),
    sim_start: Nm = 100 * YD,
    sim_step: Nm = 100 * YD,
    /// How many distances. The set repeats down the sheet where there is room.
    sims: i64 = 3,
    /// 0 = as many as there is room for, with more on each smaller row.
    per_row: i64 = 0,
    filled: bool = false,
    labels: bool = true,
});
options!(RackOpts {
    shape: PlateShape = PlateShape::Gong,
    plate: Size = Size::nm(6 * IN),
    sim_start: Nm = 600 * YD,
    sim_step: Nm = 200 * YD,
    /// How many distances. The set repeats down the sheet where there is room.
    sims: i64 = 4,
    /// 0 = as many as there is room for.
    per_row: i64 = 0,
    beam: bool = true,
    filled: bool = true,
    labels: bool = true,
});

/// Each style keeps its own options, so switching back loses nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Options {
    pub sight: SightOpts,
    pub dots: DotOpts,
    pub load: LoadOpts,
    pub tall: TallOpts,
    #[serde(rename = "box")]
    pub box_test: BoxOpts,
    pub bull: BullOpts,
    pub ladder: LadderOpts,
    pub steel: SteelOpts,
    pub rack: RackOpts,
}

/// The part of the settings that belongs to one style.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StyleState {
    pub grid: Grid,
    pub layout: Layout,
    pub aim: Aim,
}

choices!(FieldId {
    #[default] Date = "Date",
    Distance = "Distance",
    TempDa = "Temp / DA",
    Wind = "Wind",
    GroupSize = "Group Size",
    Charge = "Charge",
    Velocity = "Velocity",
    EsSd = "ES / SD",
    Coal = "COAL",
    Cbto = "CBTO",
    Jump = "Jump / Jam",
    Primer = "Primer",
    Shooter = "Shooter",
    Rifle = "Rifle",
    Cartridge = "Cartridge",
    Brass = "Brass / Firings",
    Powder = "Powder",
    Bullet = "Bullet",
    Notes = "Notes",
});

impl FieldId {
    /// Width on the 6-unit card.
    pub fn units(self) -> i64 {
        use FieldId::*;
        match self {
            Shooter | Rifle | Cartridge | Brass | Powder | Bullet => 2,
            _ => 1,
        }
    }
    pub fn is_reloading(self) -> bool {
        use FieldId::*;
        matches!(
            self,
            Charge | Velocity | EsSd | Coal | Cbto | Jump | Primer | Brass | Powder | Bullet
        )
    }
    /// Recorded once per load rather than once per sheet.
    pub fn is_per_load(self) -> bool {
        use FieldId::*;
        matches!(self, Charge | Velocity | EsSd | Coal | Cbto | Jump)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardField {
    pub id: FieldId,
    #[serde(default)]
    pub on: bool,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    pub on: bool,
    /// In print order. Notes always prints last.
    pub fields: Vec<CardField>,
    pub fill_date: bool,
    pub fill_distance: bool,
    pub row_height: Nm,
    pub notes_height: Nm,
    pub weight: u32,
}

impl Default for Card {
    fn default() -> Self {
        use FieldId::*;
        let on = [Date, Distance, Shooter, Rifle, Cartridge, Notes];
        Self {
            on: true,
            fields: FieldId::ALL
                .iter()
                .map(|&id| CardField {
                    id,
                    on: on.contains(&id),
                    value: String::new(),
                })
                .collect(),
            fill_date: false,
            fill_distance: false,
            row_height: IN * 2 / 5,
            notes_height: IN * 2 / 3 / 2 * 2,
            weight: 750,
        }
    }
}

impl Card {
    pub fn field(&self, id: FieldId) -> Option<&CardField> {
        self.fields.iter().find(|f| f.id == id)
    }
    pub fn field_mut(&mut self, id: FieldId) -> Option<&mut CardField> {
        self.fields.iter_mut().find(|f| f.id == id)
    }
}

/// Header, footer and other things around the target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    /// Blank = the target's own name.
    pub title: String,
    pub show_title: bool,
    pub show_distance: bool,
    pub scale_note: bool,
    /// Adds the size of the small squares to the scale note.
    pub small_note: bool,
    pub scale_bars: bool,
    pub footer_note: String,
    pub rule_weight: u32,
    pub crop_marks: bool,
}

impl Default for Sheet {
    fn default() -> Self {
        Self {
            title: String::new(),
            show_title: true,
            show_distance: true,
            scale_note: true,
            small_note: false,
            scale_bars: true,
            footer_note: "Print at 100%, actual size".into(),
            rule_weight: 1000,
            crop_marks: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Export {
    pub format: Format,
    pub dpi: i64,
    pub copies: i64,
    pub name: String,
    pub open_after: bool,
    /// Load development only: pages that carry the ladder on.
    pub ladder_pages: i64,
}

impl Default for Export {
    fn default() -> Self {
        Self {
            format: Format::Pdf,
            dpi: 300,
            copies: 1,
            name: "SPS_{Style}_{Distance}_{YYYY-MM-DD}".into(),
            open_after: true,
            ladder_pages: 1,
        }
    }
}

/// Saved settings without a version are from before counts could be automatic.
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, remote = "Self")]
pub struct Config {
    /// Which version of the app's settings these are, for reading old ones.
    pub version: u32,
    pub style: Style,
    pub units: Units,
    pub distance: Nm,
    pub paper: Paper,
    pub tile: Tile,
    pub grid: Grid,
    pub layout: Layout,
    pub aim: Aim,
    pub ink: String,
    pub options: Options,
    pub stash: BTreeMap<Style, StyleState>,
    pub card: Card,
    pub sheet: Sheet,
    pub export: Export,
    /// Lets a switch of angle unit be switched back exactly. Not saved.
    #[serde(skip)]
    pub angle_was: Vec<Arc<AngleWas>>,
}

impl Serialize for Config {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        // The one that serde derived, not this one.
        Self::serialize(self, to)
    }
}

impl<'de> Deserialize<'de> for Config {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Self::from_json(Value::deserialize(from)?).map_err(D::Error::custom)
    }
}

impl Config {
    pub(crate) fn from_json(mut v: Value) -> serde_json::Result<Self> {
        if v.get("version").is_none() {
            free_counts(&mut v);
        }
        // The footer as it was first written, if nobody changed it.
        if let Some(note) = v.pointer_mut("/sheet/footer_note") {
            if note == "Print at 100% // Actual size" {
                *note = Sheet::default().footer_note.into();
            }
        }
        Self::deserialize(v)
    }
}

/// Settings from before counts could be automatic: numbers nobody changed
/// become automatic, and any others stay.
fn free_counts(v: &mut Value) {
    let free = |v: Option<&mut Value>, names: &[&str], start: i64| {
        let Some(v) = v else { return };
        let same = |k: &str| v.get(k).and_then(Value::as_i64) == Some(start);
        if names.iter().all(|k| same(k)) {
            names.iter().for_each(|k| v[*k] = 0.into());
        }
    };
    let start = |style: &str| match style {
        "dot_drill" | "load_dev" | "aim_grid" => 3,
        _ => 1,
    };
    let count = &["rows", "cols"];
    let style = v.get("style").and_then(Value::as_str).map_or(1, start);
    free(v.get_mut("layout"), count, style);
    if let Some(Value::Object(stash)) = v.get_mut("stash") {
        for (style, s) in stash {
            free(s.get_mut("layout"), count, start(style));
        }
    }
    free(v.pointer_mut("/options/bull"), &["count"], 5);
    free(v.pointer_mut("/options/rack"), &["per_row"], 5);
}

/// How the settings read in `unit`, and what they were turned into.
#[derive(Debug, Clone, PartialEq)]
pub struct AngleWas {
    unit: AngleUnit,
    was: Value,
    now: Value,
}

impl Default for Config {
    fn default() -> Self {
        let s = StyleState::for_style(Style::SightIn);
        Self {
            version: VERSION,
            style: Style::SightIn,
            units: Units::default(),
            distance: 100 * YD,
            paper: Paper::default(),
            tile: Tile::default(),
            grid: s.grid,
            layout: s.layout,
            aim: s.aim,
            ink: "#000000".into(),
            options: Options::default(),
            stash: BTreeMap::new(),
            card: Card::default(),
            sheet: Sheet::default(),
            export: Export::default(),
            angle_was: Vec::new(),
        }
    }
}

impl StyleState {
    /// The settings a style starts with.
    pub fn for_style(style: Style) -> Self {
        let mut grid = Grid::default();
        let mut layout = Layout::default();
        let mut aim = Aim::default();
        let angular = |g: &mut Grid| {
            g.square = Size::angle(1000, AngleUnit::Moa);
            g.divisions = 2;
            g.major_every = 5;
        };
        match style {
            Style::SightIn | Style::Blank => {}
            Style::DotDrill => {
                layout.numbering = true;
                aim.shape = AimShape::Dot;
                aim.dot = Size::nm(0);
            }
            Style::LoadDev => {
                layout.numbering = true;
                aim.shape = AimShape::Dot;
                aim.size = Size::thou(250);
                aim.weight = 1500;
                aim.dot = Size::nm(0);
                layout.line_weight = 1500;
            }
            Style::TallTarget => {
                angular(&mut grid);
                aim.shape = AimShape::Square;
                aim.dot = Size::thou(130);
            }
            Style::BoxTest => {
                angular(&mut grid);
                aim.shape = AimShape::Diamond;
                aim.size = Size::thou(400);
                aim.weight = 1500;
                aim.dot = Size::thou(100);
            }
            Style::MultiBull => {
                layout.numbering = true;
                layout.line_weight = 1500;
                aim.shape = AimShape::Dot;
                aim.size = Size::thou(200);
                aim.dot = Size::nm(0);
            }
            Style::AimGrid => {
                layout.numbering = true;
                aim.size = Size::thou(800);
            }
            Style::Ladder => {
                angular(&mut grid);
                aim.shape = AimShape::Dot;
                aim.size = Size::thou(150);
                aim.dot = Size::nm(0);
            }
            Style::Steel | Style::PlateRack => {
                aim.shape = AimShape::Dot;
                aim.size = Size::thou(100);
                aim.dot = Size::nm(0);
                layout.line_weight = 1500;
                if style == Style::PlateRack {
                    aim.shape = AimShape::None;
                }
            }
        }
        Self { grid, layout, aim }
    }
}

impl Style {
    /// Whether it is made of separate targets that can go anywhere.
    pub fn has_spots(self) -> bool {
        use Style::*;
        matches!(self, SightIn | DotDrill | LoadDev | MultiBull | AimGrid)
    }
}

impl Config {
    /// Whether the targets are where someone put them.
    pub fn by_hand(&self) -> bool {
        self.layout.custom && self.style.has_spots()
    }

    /// The settings that one target placed by hand is drawn with.
    pub fn look(&self, s: &Spot) -> Self {
        let mut c = self.clone();
        let (o, d) = (&mut c.options, self.distance);
        if let Some(size) = s.size {
            match self.style {
                Style::DotDrill => o.dots.largest = size,
                Style::LoadDev => o.load.bull = size,
                Style::MultiBull => {
                    // The rings inside keep their share of it.
                    let (inner, outer) = (o.bull.inner.at(d), o.bull.outer.at(d));
                    o.bull.inner = Size::nm(scaled(inner / 2, size.at(d), outer) * 2);
                    o.bull.outer = size;
                }
                _ => c.aim.size = size,
            }
        }
        if let Some(line) = s.line {
            match self.style {
                Style::LoadDev | Style::MultiBull => c.layout.line_weight = line,
                _ => c.aim.weight = line,
            }
        }
        c.aim.shape = s.shape.unwrap_or(c.aim.shape);
        c.aim.dot = s.dot.unwrap_or(c.aim.dot);
        c
    }

    pub fn with_style(style: Style) -> Self {
        let mut c = Self::default();
        c.switch_style(style);
        c.stash.clear();
        c
    }

    /// Whether every style but the open one would look the same with either of
    /// these. What is left out below is the open target's own, or can't change
    /// how many targets fit.
    pub fn same_elsewhere(&self, other: &Self) -> bool {
        let Self {
            version: _,
            style,
            units,
            distance,
            paper,
            tile,
            grid: _,
            layout: _,
            aim: _,
            ink: _,
            options,
            stash,
            card,
            sheet,
            export: _,
            angle_was: _,
        } = other;
        self.style == *style
            && self.units == *units
            && self.distance == *distance
            && self.paper == *paper
            && self.tile == *tile
            && self.options == *options
            && self.stash == *stash
            && self.card == *card
            && self.sheet == *sheet
    }

    /// Change target, keeping paper, units, data card and header, and
    /// remembering this style's own settings for later.
    pub fn switch_style(&mut self, style: Style) {
        if style == self.style {
            return;
        }
        self.stash.insert(
            self.style,
            StyleState {
                grid: std::mem::take(&mut self.grid),
                layout: std::mem::take(&mut self.layout),
                aim: std::mem::take(&mut self.aim),
            },
        );
        let next = self.stash.remove(&style).unwrap_or_else(|| {
            let mut s = StyleState::for_style(style);
            s.convert_angles(self.units.angle);
            s
        });
        self.style = style;
        self.grid = next.grid;
        self.layout = next.layout;
        self.aim = next.aim;
    }

    /// Switch grains and grams. The charges stay the same weight, to the
    /// nearest 0.05 gr or 0.001 g.
    pub fn set_charge_unit(&mut self, unit: ChargeUnit) {
        let o = &mut self.options.load;
        let (from, to) = (o.unit.weight(), unit.weight());
        if from == to {
            return;
        }
        let round = match unit {
            ChargeUnit::Gr => 50,
            ChargeUnit::G => 1,
        };
        for v in [&mut o.charge_start, &mut o.charge_step] {
            *v = scaled(*v, from, to * round) * round;
        }
        o.unit = unit;
    }

    /// Switch MOA / MIL / IPHY. Angular settings move to the nearest round
    /// value in the new unit, so a 1 MOA grid becomes a 0.2 MIL grid. Going
    /// back restores the first value, unless it was changed in between.
    pub fn set_angle_unit(&mut self, unit: AngleUnit) {
        let old = self.units.angle;
        if unit == old {
            return;
        }
        let read = |c: &Self| serde_json::to_value(c).unwrap_or_default();
        let before = read(self);
        self.convert_angle_unit(unit);
        let mut after = read(self);
        if let Some(n) = self.angle_was.iter().position(|w| w.unit == unit) {
            let w = self.angle_was.remove(n);
            replace_unchanged(&mut after, &before, &w.now, &w.was);
            if let Ok(c) = serde_json::from_value(after.clone()) {
                let angle_was = std::mem::take(&mut self.angle_was);
                *self = Self { angle_was, ..c };
            }
        }
        for w in self.angle_was.iter_mut().map(Arc::make_mut) {
            let now = w.now.clone();
            replace_unchanged(&mut w.now, &before, &now, &after);
        }
        self.angle_was.push(Arc::new(AngleWas {
            unit: old,
            was: before,
            now: after,
        }));
    }

    fn convert_angle_unit(&mut self, unit: AngleUnit) {
        self.units.angle = unit;
        let mut s = StyleState {
            grid: std::mem::take(&mut self.grid),
            layout: std::mem::take(&mut self.layout),
            aim: std::mem::take(&mut self.aim),
        };
        s.convert_angles(unit);
        (self.grid, self.layout, self.aim) = (s.grid, s.layout, s.aim);
        for s in self.stash.values_mut() {
            s.convert_angles(unit);
        }
        let o = &mut self.options;
        let tall_range = o.tall.tick.at(self.distance) * o.tall.range;
        let ladder_range = o.ladder.tick.at(self.distance) * o.ladder.range;
        for s in [
            &mut o.sight.zero_dot,
            &mut o.dots.largest,
            &mut o.dots.smallest,
            &mut o.load.bull,
            &mut o.tall.tick,
            &mut o.tall.tick_width,
            &mut o.tall.major_width,
            &mut o.box_test.size,
            &mut o.box_test.ring,
            &mut o.box_test.click,
            &mut o.bull.outer,
            &mut o.bull.inner,
            &mut o.ladder.tick,
            &mut o.ladder.tick_width,
            &mut o.steel.plate,
            &mut o.rack.plate,
        ] {
            convert(s, unit);
        }
        for s in [
            &mut o.dots.step,
            &mut o.tall.line_height,
            &mut o.bull.spacing,
        ]
        .into_iter()
        .flatten()
        {
            convert(s, unit);
        }
        // Ranges are counted in ticks: keep the same reach, never a longer one.
        // 0 means automatic, so a set range keeps at least one tick.
        let count = |range: Nm, tick: Size| match range {
            0 => 0,
            _ => (range / tick.at(self.distance).max(1)).max(1),
        };
        o.tall.range = count(tall_range, o.tall.tick);
        o.ladder.range = count(ladder_range, o.ladder.tick);
    }

    /// Bring every number into a range that can be drawn.
    pub fn clean(&mut self) {
        let clamp = |v: &mut i64, lo: i64, hi: i64| *v = (*v).clamp(lo, hi);
        let size = |s: &mut Size, lo: Nm, dist: Nm| {
            let hi = LARGEST;
            match s {
                Size::Length { nm } => *nm = (*nm / 2 * 2).clamp(lo, hi),
                Size::Angle { micro, unit } => {
                    // Compared as angles: past 90 degrees the length starts again.
                    let most = (unit.measure(hi, dist) * 1e6) as i64;
                    *micro = (*micro).clamp(0, most);
                    if unit.subtend(*micro as f64 / 1e6, dist) < lo as f64 {
                        *micro = (unit.measure(lo, dist) * 1e6).ceil() as i64;
                    }
                }
            }
        };
        self.version = VERSION;
        clamp(&mut self.distance, YD, 5000 * YD);
        let d = self.distance;
        clamp(&mut self.paper.width, 3 * IN, LARGEST);
        clamp(&mut self.paper.height, 3 * IN, LARGEST);
        let (w, h) = self.paper.dims();
        self.paper.margin = (self.paper.margin / 2 * 2).clamp(0, w.min(h) / 8 * 2);
        clamp(&mut self.tile.width, 3 * IN, LARGEST);
        clamp(&mut self.tile.height, 3 * IN, LARGEST);
        self.tile.width = self.tile.width / 2 * 2;
        self.tile.height = self.tile.height / 2 * 2;
        self.tile.overlap = (self.tile.overlap / 2 * 2).clamp(0, IN);

        let g = &mut self.grid;
        size(&mut g.square, MM, d);
        clamp(&mut g.divisions, 1, 20);
        clamp(&mut g.major_every, 1, 100);
        let l = &mut self.layout;
        clamp(&mut l.rows, 0, MOST_ROWS);
        clamp(&mut l.cols, 0, MOST_ROWS);
        for s in [&mut l.spacing_x, &mut l.spacing_y].into_iter().flatten() {
            size(s, MM, d);
        }
        clamp(&mut l.offset_x, -LARGEST / 2, LARGEST / 2);
        clamp(&mut l.offset_y, -LARGEST / 2, LARGEST / 2);
        l.text_size = l.text_size.clamp(4_000, 72_000);
        l.spots.truncate(MOST_SPOTS);
        l.custom &= !l.spots.is_empty();
        for s in l.spots.iter_mut().chain([&mut self.aim.centre]) {
            clamp(&mut s.x, -LARGEST, LARGEST);
            clamp(&mut s.y, -LARGEST, LARGEST);
            if let Some(size_of) = &mut s.size {
                size(size_of, MM / 2, d);
            }
            if let Some(dot) = &mut s.dot {
                size(dot, 0, d);
            }
            s.line = s.line.map(|w| w.clamp(50, 20_000));
        }
        size(&mut self.aim.size, 0, d);
        size(&mut self.aim.dot, 0, d);
        let o = &mut self.options;
        size(&mut o.sight.zero_dot, MM, d);
        clamp(&mut o.sight.scope_height, 0, 6 * IN);
        clamp(&mut o.sight.speed, 300, 5000);
        clamp(&mut o.sight.zero_distance, 10 * YD, 500 * YD);
        size(&mut o.dots.largest, MM / 2, d);
        size(&mut o.dots.smallest, MM / 2, d);
        if let Some(s) = &mut o.dots.step {
            size(s, 0, d);
        }
        size(&mut o.load.bull, MM, d);
        clamp(&mut o.load.rings, 1, 20);
        clamp(&mut o.load.shots, 0, 20);
        clamp(&mut o.load.charge_start, 0, 1_000_000);
        clamp(&mut o.load.charge_step, -100_000, 100_000);
        clamp(&mut o.load.seat_start, -20 * IN, 20 * IN);
        clamp(&mut o.load.seat_step, -IN, IN);
        size(&mut o.tall.tick, MM / 2, d);
        clamp(&mut o.tall.range, 0, 1000);
        clamp(&mut o.tall.label_every, 1, 100);
        size(&mut o.tall.tick_width, 0, d);
        size(&mut o.tall.major_width, 0, d);
        if let Some(s) = &mut o.tall.line_height {
            size(s, 0, d);
        }
        size(&mut o.box_test.size, CM, d);
        size(&mut o.box_test.ring, 0, d);
        size(&mut o.box_test.click, 100, d);
        clamp(&mut o.bull.count, 0, 1000);
        if let Some(s) = &mut o.bull.spacing {
            size(s, MM, d);
        }
        size(&mut o.bull.outer, MM, d);
        size(&mut o.bull.inner, 0, d);
        clamp(&mut o.bull.rings, 1, 20);
        size(&mut o.ladder.tick, MM / 2, d);
        clamp(&mut o.ladder.range, 0, 1000);
        clamp(&mut o.ladder.label_every, 1, 100);
        size(&mut o.ladder.tick_width, 0, d);
        size(&mut o.steel.plate, MM, d);
        clamp(&mut o.steel.sims, 1, 20);
        clamp(&mut o.steel.per_row, 0, MOST_ROWS);
        clamp(&mut o.steel.sim_start, YD, 5000 * YD);
        clamp(&mut o.steel.sim_step, 0, 1000 * YD);
        size(&mut o.rack.plate, MM, d);
        clamp(&mut o.rack.sims, 1, 20);
        clamp(&mut o.rack.per_row, 0, MOST_ROWS);
        clamp(&mut o.rack.sim_start, YD, 5000 * YD);
        clamp(&mut o.rack.sim_step, 0, 1000 * YD);
        clamp(&mut self.card.row_height, IN / 5, 2 * IN);
        clamp(&mut self.card.notes_height, IN / 5, 12 * IN);
        // Settings saved by an older version may lack newer fields.
        for &id in FieldId::ALL {
            if self.card.field(id).is_none() {
                self.card.fields.push(CardField {
                    id,
                    on: false,
                    value: String::new(),
                });
            }
        }
        let mut seen = Vec::new();
        self.card.fields.retain(|f| {
            let new = !seen.contains(&f.id);
            seen.push(f.id);
            new
        });
        clamp(&mut self.export.dpi, 72, 1200);
        clamp(&mut self.export.copies, 1, 99);
        clamp(&mut self.export.ladder_pages, 1, 50);
        for c in [
            &mut self.ink,
            &mut self.grid.minor_color,
            &mut self.grid.major_color,
        ] {
            if !is_color(c) {
                *c = "#000000".into();
            }
        }
        for w in [
            &mut self.grid.minor_weight,
            &mut self.grid.square_weight,
            &mut self.grid.major_weight,
            &mut self.grid.border_weight,
            &mut self.layout.line_weight,
            &mut self.aim.weight,
            &mut self.options.sight.cross_weight,
            &mut self.options.tall.line_weight,
            &mut self.card.weight,
            &mut self.sheet.rule_weight,
        ] {
            *w = (*w).clamp(50, 20_000);
        }
    }
}

/// Wherever `seen` still equals `then`, set `out` to `value`.
fn replace_unchanged(out: &mut Value, seen: &Value, then: &Value, value: &Value) {
    match (&mut *out, seen, then, value) {
        // A size is one value, not a set of settings.
        (Value::Object(o), Value::Object(s), Value::Object(t), Value::Object(v))
            if !s.contains_key("nm") && !s.contains_key("micro") =>
        {
            for (k, o) in o.iter_mut() {
                if let (Some(s), Some(t), Some(v)) = (s.get(k), t.get(k), v.get(k)) {
                    replace_unchanged(o, s, t, v);
                }
            }
        }
        _ if seen == then => *out = value.clone(),
        _ => {}
    }
}

/// Only `#rrggbb` is allowed: colours are written straight into the SVG.
pub fn is_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

impl StyleState {
    fn convert_angles(&mut self, unit: AngleUnit) {
        convert(&mut self.grid.square, unit);
        convert(&mut self.aim.size, unit);
        convert(&mut self.aim.dot, unit);
        for s in [&mut self.layout.spacing_x, &mut self.layout.spacing_y]
            .into_iter()
            .flatten()
        {
            convert(s, unit);
        }
        for s in self.layout.spots.iter_mut().chain([&mut self.aim.centre]) {
            for s in [&mut s.size, &mut s.dot].into_iter().flatten() {
                convert(s, unit);
            }
        }
    }
}

fn convert(s: &mut Size, to: AngleUnit) {
    let Size::Angle { micro, unit } = *s else {
        return;
    };
    if unit == to || micro == 0 {
        *s = Size::Angle { micro, unit: to };
        return;
    }
    let small = |u| matches!(u, AngleUnit::Moa | AngleUnit::Iphy);
    let v = if small(unit) && small(to) {
        micro // 1 MOA and 1 IPHY are used interchangeably as round numbers
    } else {
        // Through the real angle, then to a round number: 1-2-5 below one
        // unit, halves above it.
        let d = 100 * YD;
        let raw = to.measure(unit.subtend(micro as f64 / 1e6, d) as Nm, d);
        let round = if raw >= 1.0 {
            (raw * 2.0).round() / 2.0
        } else {
            let e = 10f64.powf(raw.log10().floor());
            [1.0, 2.0, 5.0, 10.0]
                .map(|m| m * e)
                .into_iter()
                .min_by(|a, b| (a / raw).ln().abs().total_cmp(&(b / raw).ln().abs()))
                .unwrap_or(raw)
        };
        (round * 1e6).round() as i64
    };
    *s = Size::Angle { micro: v, unit: to };
}
