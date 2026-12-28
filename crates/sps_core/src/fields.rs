//! The settings as editable fields.
//!
//! One table names every setting the panels can change. A field's id is its
//! JSON pointer inside [`Config`], so reading, typing and nudging all work the
//! same way for every setting, and the frontend holds no unit maths.

use crate::grid;
use crate::hand;
use crate::help;
use crate::model::*;
use crate::page;
use crate::slide::{self, angle_step, length_step, Slide, Slider};
use crate::targets::{some, Count};
use crate::units::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::LazyLock;

/// Stored names and what the panels call them.
type Labels = [(String, String)];
type Choices = fn() -> &'static Labels;

#[derive(Clone, Copy)]
enum Kind {
    /// A length or an angle.
    Measure,
    /// The same, or left on automatic.
    AutoMeasure,
    Length,
    Distance,
    Count,
    /// A count where 0 means automatic.
    AutoCount,
    /// Thousandths of a point; the number is one nudge.
    Points(i64),
    /// The same, or as it is for every target.
    AutoPoints(i64),
    /// Thousandths of a grain or gram.
    Charge,
    /// Feet per second.
    Speed,
    Toggle,
    Text,
    Color,
    Choice(Choices),
    /// A choice, or as it is for every target.
    AutoChoice(Choices),
}

#[derive(Clone, Copy)]
struct Spec {
    id: &'static str,
    label: &'static str,
    kind: Kind,
    /// Rarely changed.
    more: bool,
}

const fn f(id: &'static str, label: &'static str, kind: Kind) -> Spec {
    Spec {
        id,
        label,
        kind,
        more: false,
    }
}
const fn m(id: &'static str, label: &'static str, kind: Kind) -> Spec {
    Spec {
        id,
        label,
        kind,
        more: true,
    }
}

/// What the frontend shows for one setting.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Field {
    pub id: String,
    pub label: String,
    /// `text`, `toggle`, `choice` or `color`.
    pub kind: &'static str,
    pub value: String,
    /// What an empty box stands for, if it may be empty.
    pub empty: &'static str,
    /// Whether arrow keys and the wheel change it.
    pub nudge: bool,
    pub options: &'static Labels,
    #[serde(skip)]
    pub more: bool,
    /// What it does, for the info icon.
    pub help: &'static str,
    /// Most numbers have a slider too.
    pub slide: Option<Slide>,
}

/// Units, by what they are called.
fn labelled<T: Copy>(all: &[T], label: fn(T) -> &'static str) -> Vec<(String, String)> {
    all.iter()
        .map(|&v| (label(v).to_lowercase(), label(v).into()))
        .collect()
}
fn lengths() -> &'static Labels {
    use LengthUnit::*;
    static ALL: LazyLock<Vec<(String, String)>> =
        LazyLock::new(|| labelled(&[In, Cm, Mm], LengthUnit::label));
    &ALL
}
fn distances() -> &'static Labels {
    use DistanceUnit::*;
    static ALL: LazyLock<Vec<(String, String)>> =
        LazyLock::new(|| labelled(&[Yd, M, Ft], DistanceUnit::label));
    &ALL
}
fn angles() -> &'static Labels {
    use AngleUnit::*;
    static ALL: LazyLock<Vec<(String, String)>> =
        LazyLock::new(|| labelled(&[Moa, Mil, Iphy], AngleUnit::label));
    &ALL
}

/// Every aim point, or the one all targets have.
fn own_shapes() -> &'static Labels {
    static ALL: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
        let auto = ("auto".to_string(), "Auto".to_string());
        let shapes = AimShape::options().iter().cloned();
        std::iter::once(auto).chain(shapes).collect()
    });
    &ALL
}

use Kind::*;

const UNITS: &[Spec] = &[
    f("/units/length", "Length", Choice(lengths)),
    f("/units/distance", "Distance", Choice(distances)),
    f("/units/angle", "Angle", Choice(angles)),
];

const GRID: &[Spec] = &[
    f("/grid/square", "Square", Measure),
    f("/grid/divisions", "Divisions", Count),
    f("/grid/extent", "Area", Choice(GridExtent::options)),
    f("/grid/edge", "Ends On", Choice(GridEdge::options)),
    f("/distance", "Distance", Distance),
    f("/grid/style", "Style", Choice(GridStyle::options)),
    f("/grid/major_every", "Major Every", Count),
    m("/grid/minor_weight", "Minor Line", Points(50)),
    m("/grid/square_weight", "Square Line", Points(50)),
    m("/grid/major_weight", "Major Line", Points(50)),
    m("/grid/border", "Border", Toggle),
    m("/grid/border_weight", "Border Line", Points(50)),
    m("/grid/minor_color", "Minor Color", Color),
    m("/grid/major_color", "Major Color", Color),
];

const PAPER: &[Spec] = &[
    f("/paper/size", "Paper", Choice(PaperSize::options)),
    f(
        "/paper/orientation",
        "Orientation",
        Choice(Orientation::options),
    ),
    f("/paper/margin", "Margins", Length),
    f("/paper/width", "Width", Length),
    f("/paper/height", "Height", Length),
];

/// Shared by every style.
const LAYOUT: &[Spec] = &[
    m("/layout/rows", "Rows", AutoCount),
    m("/layout/cols", "Columns", AutoCount),
    m("/layout/spacing_x", "Spacing Across", AutoMeasure),
    m("/layout/spacing_y", "Spacing Down", AutoMeasure),
    m("/layout/snap", "Snap to Grid", Toggle),
    m("/layout/auto_centre", "Auto Center", Toggle),
    m("/layout/offset_x", "Offset Across", Length),
    m("/layout/offset_y", "Offset Down", Length),
    m("/layout/line_weight", "Line Weight", Points(50)),
    m("/layout/text_size", "Text Size", Points(500)),
    m("/aim/weight", "Aim Line", Points(50)),
    m("/aim/filled", "Filled Aim", Toggle),
    m("/aim/dot", "Center Dot", Measure),
    m("/ink", "Ink", Color),
];

const CUSTOM: Spec = f("/layout/custom", "Custom Layout", Toggle);
/// The settings of one target placed by hand, by the end of their id.
const SPOT: &[Spec] = &[
    f("x", "Across", Length),
    f("y", "Down", Length),
    f("size", "Size", AutoMeasure),
    f("line", "Outline", AutoPoints(50)),
    f("shape", "Aim Point", AutoChoice(own_shapes)),
    f("dot", "Center Dot", AutoMeasure),
];

/// "/layout/spots/3/size" is target 3 and its size.
fn spot_part(id: &str) -> Option<(usize, &str)> {
    let (n, part) = id.strip_prefix("/layout/spots/")?.split_once('/')?;
    Some((n.parse().ok()?, part))
}

/// The same for the settings that one target can have of its own: those placed
/// by hand, and the aim point in the middle.
fn own_part(id: &str) -> Option<&str> {
    let spot = spot_part(id).map(|(_, part)| part);
    spot.or_else(|| id.strip_prefix("/aim/centre/"))
}

/// The setting that a target has unless it has its own.
fn shared(style: Style, part: &str) -> &'static str {
    match (part, style) {
        ("size", Style::DotDrill) => "/options/dots/largest",
        ("size", Style::LoadDev) => "/options/load/bull",
        ("size", Style::MultiBull) => "/options/bull/outer",
        ("size", _) => "/aim/size",
        ("line", Style::LoadDev | Style::MultiBull) => "/layout/line_weight",
        ("line", _) => "/aim/weight",
        ("shape", _) => "/aim/shape",
        _ => "/aim/dot",
    }
}

const AIM_SHAPE: Spec = f("/aim/shape", "Aim Point", Choice(AimShape::options));
const AIM_SIZE: Spec = f("/aim/size", "Aim Size", Measure);
/// What the aim point in the middle can have of its own.
const MIDDLE_SHAPE: Spec = f(
    "/aim/centre/shape",
    "Center Aim Point",
    AutoChoice(own_shapes),
);
const MIDDLE_SIZE: Spec = f("/aim/centre/size", "Center Aim Size", AutoMeasure);
const MIDDLE_LINE: Spec = f("/aim/centre/line", "Center Aim Line", AutoPoints(50));
const MIDDLE_DOT: Spec = f("/aim/centre/dot", "Center Aim Dot", AutoMeasure);
/// The amount and spacing of aim points.
const SPREAD: [&str; 4] = [
    "/layout/rows",
    "/layout/cols",
    "/layout/spacing_x",
    "/layout/spacing_y",
];
/// The same for one style, or sizes that go by it.
const ARRANGED: [&str; 8] = [
    "/options/sight/fill",
    "/options/dots/largest",
    "/options/dots/smallest",
    "/options/dots/step",
    "/options/dots/order",
    "/options/bull/count",
    "/options/bull/pattern",
    "/options/bull/spacing",
];
/// What the zeroing dot goes by, shown when it is on.
const ZEROING: [&str; 5] = [
    "/distance",
    "/options/sight/scope_height",
    "/options/sight/zero_distance",
    "/options/sight/speed",
    "/options/sight/zero_dot",
];
const NUMBERING: Spec = f("/layout/numbering", "Numbering", Toggle);

fn style_specs(style: Style) -> &'static [Spec] {
    match style {
        Style::SightIn => {
            const {
                &[
                    AIM_SHAPE,
                    AIM_SIZE,
                    f("/options/sight/fill", "Fill Sheet", Toggle),
                    f("/options/sight/cross", "Center Cross", Toggle),
                    f("/options/sight/cross_weight", "Cross Line", Points(50)),
                    f("/options/sight/zero", "Zeroing Dot", Toggle),
                    // The grid's own, repeated here because it moves the dot.
                    f("/distance", "Distance", Distance),
                    f("/options/sight/scope_height", "Scope Height", Length),
                    f("/options/sight/zero_distance", "Zero Distance", Distance),
                    f("/options/sight/speed", "Bullet Speed", Speed),
                    f("/options/sight/zero_dot", "Dot Size", Measure),
                    MIDDLE_SHAPE,
                    MIDDLE_SIZE,
                    MIDDLE_LINE,
                    MIDDLE_DOT,
                    NUMBERING,
                ]
            }
        }
        Style::DotDrill => {
            const {
                &[
                    AIM_SHAPE,
                    f("/options/dots/largest", "Largest Dot", Measure),
                    f("/options/dots/smallest", "Smallest Dot", Measure),
                    f("/options/dots/step", "Size Step", AutoMeasure),
                    f("/options/dots/order", "Order", Choice(DotOrder::options)),
                    f(
                        "/options/dots/number_side",
                        "Number Position",
                        Choice(LabelSide::options),
                    ),
                    NUMBERING,
                ]
            }
        }
        Style::LoadDev => {
            const {
                &[
                    f("/options/load/kind", "Ladder", Choice(LadderKind::options)),
                    f("/options/load/charge_start", "Start Charge", Charge),
                    f("/options/load/charge_step", "Charge Step", Charge),
                    f(
                        "/options/load/unit",
                        "Charge Unit",
                        Choice(ChargeUnit::options),
                    ),
                    f("/options/load/seat_start", "Start Depth", Length),
                    f("/options/load/seat_step", "Depth Step", Length),
                    f("/options/load/bull", "Bull Size", Measure),
                    f("/options/load/rings", "Rings", Count),
                    AIM_SHAPE,
                    AIM_SIZE,
                    f("/options/load/shots", "Shots", Count),
                    f("/options/load/round_robin", "Round Robin", Toggle),
                    f("/options/load/fields", "Fields per Load", Toggle),
                    f(
                        "/options/load/label_side",
                        "Label Position",
                        Choice(LabelSide::options),
                    ),
                    NUMBERING,
                ]
            }
        }
        Style::TallTarget => {
            const {
                &[
                    f("/options/tall/tick", "Tick Spacing", Measure),
                    f("/options/tall/range", "Range", AutoCount),
                    f("/options/tall/line_height", "Line Height", AutoMeasure),
                    f("/options/tall/label_every", "Label Every", Count),
                    f("/options/tall/tick_width", "Tick Width", Measure),
                    f("/options/tall/major_width", "Major Width", Measure),
                    f("/options/tall/line_weight", "Track Line", Points(50)),
                    AIM_SHAPE,
                    AIM_SIZE,
                ]
            }
        }
        Style::BoxTest => {
            const {
                &[
                    f("/options/box/size", "Box Size", Measure),
                    f(
                        "/options/box/start",
                        "Start Corner",
                        Choice(Corner::options),
                    ),
                    f("/options/box/turn", "Direction", Choice(Turn::options)),
                    f("/options/box/ring", "Corner Ring", Measure),
                    f("/options/box/zero_mark", "Return to Zero", Toggle),
                    f("/options/box/labels", "Labels", Toggle),
                    f("/options/box/clicks", "Show Clicks", Toggle),
                    f("/options/box/click", "Click Value", Measure),
                    f("/options/box/text_1", "Corner 1 Text", Text),
                    f("/options/box/text_2", "Corner 2 Text", Text),
                    f("/options/box/text_3", "Corner 3 Text", Text),
                    f("/options/box/text_4", "Corner 4 Text", Text),
                    AIM_SHAPE,
                    AIM_SIZE,
                ]
            }
        }
        Style::MultiBull => {
            const {
                &[
                    f("/options/bull/count", "Bulls", AutoCount),
                    f("/options/bull/pattern", "Layout", Choice(Pattern::options)),
                    f("/options/bull/spacing", "Spacing", AutoMeasure),
                    f("/options/bull/outer", "Outer Ring", Measure),
                    f("/options/bull/inner", "Inner Ring", Measure),
                    f("/options/bull/rings", "Rings", Count),
                    AIM_SHAPE,
                    AIM_SIZE,
                    NUMBERING,
                ]
            }
        }
        Style::AimGrid => {
            const {
                &[
                    AIM_SHAPE,
                    AIM_SIZE,
                    MIDDLE_SHAPE,
                    MIDDLE_SIZE,
                    MIDDLE_LINE,
                    MIDDLE_DOT,
                    NUMBERING,
                ]
            }
        }
        Style::Ladder => {
            const {
                &[
                    f("/options/ladder/tick", "Tick Spacing", Measure),
                    f("/options/ladder/range", "Range", AutoCount),
                    f("/options/ladder/label_every", "Label Every", Count),
                    f("/options/ladder/halves", "Half Ticks", Toggle),
                    f("/options/ladder/horizontal", "Horizontal", Toggle),
                    f("/options/ladder/vertical", "Vertical", Toggle),
                    f("/options/ladder/tick_width", "Tick Width", Measure),
                    AIM_SHAPE,
                    AIM_SIZE,
                ]
            }
        }
        Style::Steel => {
            const {
                &[
                    f("/options/steel/shape", "Shape", Choice(PlateShape::options)),
                    f("/options/steel/plate", "Real Size", Measure),
                    f("/options/steel/sim_start", "First Distance", Distance),
                    f("/options/steel/sim_step", "Distance Step", Distance),
                    f("/options/steel/sims", "Distances", Count),
                    f("/options/steel/per_row", "Per Row", AutoCount),
                    f("/options/steel/filled", "Filled", Toggle),
                    f("/options/steel/labels", "Labels", Toggle),
                    AIM_SHAPE,
                    AIM_SIZE,
                ]
            }
        }
        Style::PlateRack => {
            const {
                &[
                    f("/options/rack/shape", "Shape", Choice(PlateShape::options)),
                    f("/options/rack/plate", "Real Size", Measure),
                    f("/options/rack/sim_start", "First Distance", Distance),
                    f("/options/rack/sim_step", "Distance Step", Distance),
                    f("/options/rack/sims", "Distances", Count),
                    f("/options/rack/per_row", "Per Row", AutoCount),
                    f("/options/rack/beam", "Beam", Toggle),
                    f("/options/rack/filled", "Filled", Toggle),
                    f("/options/rack/labels", "Labels", Toggle),
                    AIM_SHAPE,
                    AIM_SIZE,
                ]
            }
        }
        Style::Blank => &[],
    }
}

const SHEET: &[Spec] = &[
    f("/sheet/show_title", "Show Title", Toggle),
    f("/sheet/show_distance", "Show Distance", Toggle),
    f("/sheet/title", "Title", Text),
    f("/sheet/scale_note", "Scale Note", Toggle),
    f("/sheet/small_note", "Small Square Size", Toggle),
    f("/sheet/scale_bars", "Scale Bars", Toggle),
    f("/sheet/footer_note", "Footer", Text),
    f("/sheet/rule_weight", "Header Line", Points(50)),
    f("/tile/on", "Tiled", Toggle),
    f("/tile/width", "Tiled Width", Length),
    f("/tile/height", "Tiled Height", Length),
    f("/tile/overlap", "Overlap", Length),
    f("/tile/marks", "Alignment Marks", Toggle),
];

const CARD: &[Spec] = &[
    f("/card/on", "Data Card", Toggle),
    f("/card/fill_date", "Fill Date", Toggle),
    f("/card/fill_distance", "Fill Distance", Toggle),
    f("/card/row_height", "Row Height", Length),
    f("/card/notes_height", "Notes Height", Length),
    f("/card/weight", "Card Line", Points(50)),
];

const EXPORT: &[Spec] = &[
    f("/export/format", "Format", Choice(Format::options)),
    f("/export/dpi", "DPI", Count),
    f("/export/copies", "Copies", Count),
    f("/export/name", "File Name", Text),
    f("/export/open_after", "Open After Saving", Toggle),
    f("/sheet/crop_marks", "Crop Marks", Toggle),
    f("/export/ladder_pages", "Ladder Sheets", Count),
];

const STYLE: Spec = f("/style", "Target", Choice(Style::options));

fn json_of(cfg: &Config) -> Value {
    serde_json::to_value(cfg).unwrap_or_default()
}

fn show(kind: Kind, v: &Value, cfg: &Config) -> String {
    let n = v.as_i64().unwrap_or(0);
    let size = |v: &Value| {
        Size::deserialize(v)
            .map(|s| s.format(cfg.units.length))
            .unwrap_or_default()
    };
    match kind {
        AutoMeasure | AutoPoints(_) if v.is_null() => "Auto".into(),
        AutoChoice(_) if v.is_null() => "auto".into(),
        AutoCount if n == 0 => "Auto".into(),
        Measure | AutoMeasure => size(v),
        Length => fmt_length(n, cfg.units.length),
        Distance => fmt_distance(n, cfg.units.distance),
        Count | AutoCount => n.to_string(),
        Points(_) | AutoPoints(_) => format!("{} pt", trim(n as f64 / 1000.0, 3)),
        Charge => format!(
            "{} {}",
            trim(n as f64 / 1000.0, 3),
            cfg.options.load.unit.label()
        ),
        Speed => format!("{n} fps"),
        Toggle => v.as_bool().unwrap_or(false).to_string(),
        Text | Color | Choice(_) | AutoChoice(_) => v.as_str().unwrap_or_default().into(),
    }
}

fn fields(cfg: &Config, all: &Value, specs: &[Spec]) -> Vec<Field> {
    let one = |s: &Spec| field(cfg, all, s, s.id.into());
    specs.iter().map(one).collect()
}

fn field(cfg: &Config, all: &Value, s: &Spec, id: String) -> Field {
    Field {
        label: s.label.into(),
        kind: match s.kind {
            Toggle => "toggle",
            Choice(_) | AutoChoice(_) => "choice",
            Color => "color",
            _ => "text",
        },
        value: show(s.kind, all.pointer(&id).unwrap_or(&Value::Null), cfg),
        empty: match s.kind {
            AutoMeasure | AutoCount | AutoPoints(_) => "Auto",
            Text if id == "/sheet/title" || id.starts_with("/options/box/") => "Auto",
            Text => "Blank",
            _ => "",
        },
        nudge: !matches!(s.kind, Text | Color | Toggle | Choice(_) | AutoChoice(_)),
        options: match s.kind {
            Choice(o) | AutoChoice(o) => o(),
            _ => &[],
        },
        more: s.more,
        help: help::field(&id),
        slide: None,
        id,
    }
}

/// The slider for a setting, and where it is now. `count` is what is on the
/// sheet.
fn slider(
    cfg: &Config,
    all: &Value,
    (id, kind): (&str, Kind),
    count: Option<&Count>,
) -> Option<(Slider, i64)> {
    let now = all.pointer(id)?;
    let own = own_part(id);
    let target = match spot_part(id) {
        Some((n, _)) => count?.targets.get(n),
        None => None,
    };
    // What is on the sheet while a setting is automatic.
    let from = own.map(|part| shared(cfg.style, part));
    let used = match (now.is_null(), from) {
        (true, Some(from)) => all.pointer(from)?,
        _ => now,
    };
    let n = used.as_i64();
    match kind {
        Length => {
            let s = match (target, own) {
                (Some(t), Some(part)) => slide::place(cfg, t, part == "x")?,
                _ => slide::length(cfg, id, n?)?,
            };
            Some((s, n?))
        }
        Distance => Some((slide::distance(cfg, id, n?)?, n?)),
        Charge => Some((slide::charge(cfg, id, n?)?, n?)),
        Speed => Some((slide::speed(n?)?, n?)),
        Count => Some((slide::count(cfg, id, n?)?, n?)),
        AutoCount => {
            let n = match n? {
                0 => count.map_or(0, |c| automatic(c, id)),
                n => n,
            };
            Some((slide::count(cfg, id, n)?, n))
        }
        Points(_) | AutoPoints(_) => Some((slide::points(id, n?)?, n?)),
        Measure | AutoMeasure => {
            let apart = |c: &Count| match id {
                "/layout/spacing_x" => c.apart.0,
                "/layout/spacing_y" => c.apart.1,
                _ => 0,
            };
            let size = Size::deserialize(used).ok();
            let size = size.unwrap_or(Size::nm(count.map_or(0, apart)));
            let most = match target {
                Some(t) => t.fits.then_some(t.most),
                None => count.and_then(|c| c.middle).map(|m| m.most),
            };
            let most = match most.filter(|_| own == Some("size")) {
                Some(most) => slide::Most::Exactly(most),
                None => slide::Most::Room(count.map_or((0, 0), |c| c.room)),
            };
            let start = slide::start(cfg, from.unwrap_or(id));
            Some((slide::size(cfg, id, size, start, most)?, size.raw()))
        }
        _ => None,
    }
}

/// Give every setting in `fields` that has a slider its own.
fn with_sliders(cfg: &Config, all: &Value, mut fields: Vec<Field>, count: &Count) -> Vec<Field> {
    for f in &mut fields {
        let Some(spec) = find(&f.id) else { continue };
        let s = slider(cfg, all, (&f.id, spec.kind), Some(count));
        f.slide = s.map(|(s, now)| s.show(now));
    }
    fields
}

/// Move a slider to step `to`.
pub fn slide(cfg: &mut Config, id: &str, to: i64) -> Result<(), String> {
    let spec = find(id).ok_or("Unknown setting")?;
    let all = json_of(cfg);
    // How far it goes can depend on what is on the sheet.
    let counted = own_part(id).is_some() || matches!(spec.kind, AutoCount | AutoMeasure | Measure);
    let count = counted.then(|| count(cfg, cfg.style));
    let known = slider(cfg, &all, (id, spec.kind), count.as_ref());
    let (s, _) = known.ok_or("That has no slider")?;
    let raw = s.value(to);
    let v = match spec.kind {
        Measure | AutoMeasure => {
            // A size keeps its kind of unit; a new one takes the shared one's.
            let own = all.pointer(id).filter(|v| !v.is_null());
            let from = own_part(id).and_then(|part| all.pointer(shared(cfg.style, part)));
            let size = own.or(from).and_then(|v| Size::deserialize(v).ok());
            json!(size.unwrap_or(Size::nm(0)).with_raw(raw))
        }
        _ => json!(raw),
    };
    put(cfg, id, v, all)
}

/// The switch for placing targets by hand.
pub fn custom(cfg: &Config) -> Field {
    let all = json!({ "layout": { "custom": cfg.layout.custom } });
    field(cfg, &all, &CUSTOM, CUSTOM.id.into())
}

/// The settings of target `n`, placed by hand.
pub fn spot(cfg: &Config, count: &Count, n: usize) -> Vec<Field> {
    let all = json_of(cfg);
    let Some(s) = cfg.layout.spots.get(n) else {
        return Vec::new();
    };
    let shape = s.shape.unwrap_or(cfg.aim.shape);
    let ringed = matches!(cfg.style, Style::LoadDev | Style::MultiBull);
    let shown = |part: &str| match part {
        "size" => ringed || shape != AimShape::None,
        "line" => ringed || !matches!(shape, AimShape::Dot | AimShape::None),
        _ => true,
    };
    let list = SPOT
        .iter()
        .filter(|s| shown(s.id))
        .map(|s| field(cfg, &all, s, format!("/layout/spots/{n}/{}", s.id)))
        .collect();
    with_sliders(cfg, &all, list, count)
}

/// Every panel's settings.
pub struct Panels {
    pub units: Vec<Field>,
    pub grid: Vec<Field>,
    pub paper: Vec<Field>,
    pub options: Vec<Field>,
    pub sheet: Vec<Field>,
    pub card: Vec<Field>,
    pub export: Vec<Field>,
}

/// All of them at once, reading the settings a single time. `count` is what is
/// on the sheet.
pub fn panels(cfg: &Config, count: &Count) -> Panels {
    let all = &json_of(cfg);
    let slid = |fields| with_sliders(cfg, all, fields, count);
    Panels {
        units: fields(cfg, all, UNITS),
        grid: slid(grid_from(cfg, all)),
        paper: slid(paper_from(cfg, all)),
        options: slid(options_from(cfg, all)),
        sheet: slid(sheet_from(cfg, all)),
        card: slid(fields(cfg, all, CARD)),
        export: slid(export_from(cfg, all)),
    }
}

pub fn units(cfg: &Config) -> Vec<Field> {
    fields(cfg, &json_of(cfg), UNITS)
}
pub fn grid(cfg: &Config) -> Vec<Field> {
    grid_from(cfg, &json_of(cfg))
}
fn grid_from(cfg: &Config, all: &Value) -> Vec<Field> {
    // A grid for each target already ends on whole squares.
    let edge = cfg.grid.extent == GridExtent::Sheet && cfg.grid.style != GridStyle::None;
    fields(cfg, all, GRID)
        .into_iter()
        .filter(|f| f.id != "/grid/edge" || edge)
        .collect()
}
pub fn sheet(cfg: &Config) -> Vec<Field> {
    sheet_from(cfg, &json_of(cfg))
}
fn sheet_from(cfg: &Config, all: &Value) -> Vec<Field> {
    let tiled = |id: &str| id.starts_with("/tile/") && id != "/tile/on";
    fields(cfg, all, SHEET)
        .into_iter()
        .filter(|f| cfg.tile.on || !tiled(&f.id))
        .filter(|f| f.id != "/sheet/small_note" || cfg.sheet.scale_note)
        .collect()
}
pub fn card(cfg: &Config) -> Vec<Field> {
    fields(cfg, &json_of(cfg), CARD)
}
pub fn export(cfg: &Config) -> Vec<Field> {
    export_from(cfg, &json_of(cfg))
}
fn export_from(cfg: &Config, all: &Value) -> Vec<Field> {
    fields(cfg, all, EXPORT)
        .into_iter()
        .filter(|f| f.id != "/export/ladder_pages" || cfg.style == Style::LoadDev)
        .filter(|f| f.id != "/export/dpi" || cfg.export.format == Format::Png)
        .filter(|f| f.id != "/export/copies" || cfg.export.format == Format::Pdf)
        .collect()
}
pub fn paper(cfg: &Config) -> Vec<Field> {
    paper_from(cfg, &json_of(cfg))
}
fn paper_from(cfg: &Config, all: &Value) -> Vec<Field> {
    let custom = cfg.paper.size == PaperSize::Custom;
    fields(cfg, all, if custom { PAPER } else { &PAPER[..3] })
}
/// The current style's own settings, then the ones every style shares.
pub fn options(cfg: &Config) -> Vec<Field> {
    options_from(cfg, &json_of(cfg))
}
fn options_from(cfg: &Config, all: &Value) -> Vec<Field> {
    let seating = cfg.options.load.kind == LadderKind::Seating;
    let mut out = fields(cfg, all, style_specs(cfg.style));
    out.retain(|f| {
        if f.id.starts_with("/options/load/seat_") {
            seating
        } else if f.id.starts_with("/options/load/charge_") || f.id == "/options/load/unit" {
            !seating
        } else if ZEROING.contains(&&*f.id) {
            cfg.options.sight.zero
        } else {
            true
        }
    });
    out.extend(fields(cfg, all, LAYOUT));
    // How many aim points and how far apart is most of what there is to choose
    // here, so it comes right after their size.
    if matches!(cfg.style, Style::SightIn | Style::AimGrid) {
        let (mut first, rest): (Vec<_>, Vec<_>) =
            out.into_iter().partition(|f| SPREAD.contains(&&*f.id));
        first.iter_mut().for_each(|f| f.more = false);
        out = rest;
        let after = out.iter().position(|f| f.id == AIM_SIZE.id);
        let at = after.map_or(0, |i| i + 1);
        out.splice(at..at, first);
    }
    out.retain(|f| has_effect(cfg, &f.id));
    out
}

/// Whether a shared setting changes anything on this sheet.
fn has_effect(cfg: &Config, id: &str) -> bool {
    use Style::*;
    let style = cfg.style;
    let shape = cfg.aim.shape;
    let line = |shape| !matches!(shape, AimShape::Dot | AimShape::None);
    let outlined = line(shape);
    let middle = cfg.aim.centre.shape.unwrap_or(shape);
    match id {
        // Placed by hand, it is a target like any other.
        _ if id.starts_with("/aim/centre/") && cfg.by_hand() => false,
        "/aim/centre/size" => middle != AimShape::None,
        "/aim/centre/line" => line(middle),
        "/layout/line_weight" => !matches!(style, SightIn | AimGrid | DotDrill | Blank),
        "/layout/text_size" | "/aim/dot" => style != Blank,
        "/aim/weight" => style != Blank && outlined,
        "/aim/filled" => style != Blank && outlined && shape != AimShape::Cross,
        "/layout/offset_x" | "/layout/offset_y" if cfg.layout.auto_centre => false,
        // Each target has its own place.
        _ if cfg.by_hand() && (SPREAD.contains(&id) || ARRANGED.contains(&id)) => false,
        // A blank grid has nothing to place unless it is drawn per target.
        _ if id.starts_with("/layout/") && style == Blank => cfg.grid.extent == GridExtent::Target,
        _ => true,
    }
}

fn find(id: &str) -> Option<Spec> {
    let mut all = [UNITS, GRID, PAPER, LAYOUT, SHEET, CARD, EXPORT]
        .into_iter()
        .chain(Style::ALL.iter().map(|s| style_specs(*s)))
        .flatten()
        .copied()
        .chain([STYLE, CUSTOM]);
    if let Some(s) = all.find(|s| s.id == id) {
        return Some(s);
    }
    if let Some((_, part)) = spot_part(id) {
        return SPOT.iter().find(|s| s.id == part).copied();
    }
    // One data card entry: /card/fields/<n>/on or /value.
    let (n, part) = id.strip_prefix("/card/fields/")?.split_once('/')?;
    n.parse::<usize>().ok()?;
    match part {
        "on" => Some(f("", "", Toggle)),
        "value" => Some(f("", "", Text)),
        _ => None,
    }
}

fn whole(input: &str) -> Result<i64, String> {
    match parse_quantity(input)? {
        (r, None) if r.num % r.den == 0 => r
            .times(1)
            .ok_or_else(|| "That number is too large".to_string()),
        _ => Err("Use a whole number".into()),
    }
}

fn parse(kind: Kind, input: &str, now: &Value, cfg: &Config) -> Result<Value, String> {
    let s = input.trim();
    let auto = s.is_empty() || s.eq_ignore_ascii_case("auto");
    let size = || {
        let now = Size::deserialize(now).unwrap_or(Size::nm(IN));
        parse_size(s, now, cfg.units.length).map(|v| json!(v))
    };
    Ok(match kind {
        AutoMeasure | AutoPoints(_) | AutoChoice(_) if auto => Value::Null,
        AutoCount if auto => json!(0),
        Measure | AutoMeasure => size()?,
        Length => json!(parse_length(s, cfg.units.length.nm())?),
        Distance => json!(parse_length(s, cfg.units.distance.nm())?),
        Count | AutoCount => json!(whole(s)?),
        Points(_) | AutoPoints(_) => match parse_quantity(s)? {
            (r, None | Some(UnitToken::Points)) => {
                json!(r.times(1000).unwrap_or(i64::MAX).clamp(0, 1_000_000))
            }
            _ => return Err("Use points, such as 0.5 pt".into()),
        },
        Charge => match parse_quantity(s)? {
            (r, None) => json!(r.times(1000).ok_or("That number is too large")?),
            // The other unit is weighed, not relabelled: 2.7 g is 41.667 gr.
            (r, Some(UnitToken::Weight(typed))) => {
                let own = i128::from(cfg.options.load.unit.weight());
                let same = r.num.checked_mul(i128::from(typed));
                let same = same.zip(r.den.checked_mul(own));
                let same = same.and_then(|(num, den)| Ratio { num, den }.times(1000));
                json!(same.ok_or("That number is too large")?)
            }
            _ => return Err("Use a weight, such as 41.5 gr".into()),
        },
        Speed => {
            let unit = match parse_quantity(s)? {
                (r, None) => r.times(FT),
                (r, Some(UnitToken::Speed(unit))) => r.times(unit),
                _ => return Err("Use a speed, such as 2700 fps".into()),
            };
            let nm = unit.ok_or("That number is too large")?;
            json!((nm as f64 / FT as f64).round() as i64)
        }
        Toggle => match s {
            "true" => json!(true),
            "false" => json!(false),
            _ => return Err("Choose on or off".into()),
        },
        Text => json!(input
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect::<String>()),
        Color => {
            let c = format!("#{}", s.trim_start_matches('#').to_lowercase());
            if !is_color(&c) {
                return Err("Use a color such as #000000".into());
            }
            json!(c)
        }
        Choice(o) | AutoChoice(o) => {
            if !o().iter().any(|(k, _)| k == s) {
                return Err(format!("Unknown choice: {s}"));
            }
            json!(s)
        }
    })
}

/// The shape that was just picked has to show. A centre dot that would cover
/// it goes back to the usual size, or smaller on a small shape.
fn uncover(cfg: &mut Config, id: &str) {
    let spot = match spot_part(id) {
        Some((n, "shape")) => cfg.layout.spots.get(n).cloned(),
        None if id == "/aim/centre/shape" => Some(cfg.aim.centre.clone()),
        None if id == "/aim/shape" => Some(Spot::default()),
        _ => None,
    };
    let Some(spot) = spot else { return };
    let look = cfg.look(&spot);
    let at = |s: Size| s.at(cfg.distance);
    let size = match cfg.style {
        Style::DotDrill if spot.size.is_some() => at(look.options.dots.largest),
        Style::DotDrill => at(look.options.dots.largest).min(at(look.options.dots.smallest)),
        _ => at(look.aim.size),
    };
    // The widest dot that stays inside.
    let inside = match look.aim.shape {
        AimShape::None => return,
        // Root two times narrower across its sides.
        AimShape::Diamond => scaled(size, 1_000_000, 1_414_214),
        _ => size,
    };
    if size == 0 || at(look.aim.dot) < inside {
        return;
    }
    let usual = at(Aim::default().dot);
    let dot = Size::nm(usual.min(scaled(size, usual, IN) / 2 * 2));
    match spot_part(id) {
        Some((n, _)) => cfg.layout.spots[n].dot = Some(dot),
        None if id == "/aim/shape" => cfg.aim.dot = dot,
        None => cfg.aim.centre.dot = Some(dot),
    }
}

/// `all` is `cfg` as JSON.
fn put(cfg: &mut Config, id: &str, v: Value, mut all: Value) -> Result<(), String> {
    match id {
        "/style" => {
            cfg.switch_style(serde_json::from_value(v).map_err(|e| e.to_string())?);
        }
        "/units/angle" => {
            cfg.set_angle_unit(serde_json::from_value(v).map_err(|e| e.to_string())?);
        }
        "/layout/custom" => hand::set_custom(cfg, v == json!(true))?,
        "/options/load/unit" => {
            cfg.set_charge_unit(serde_json::from_value(v).map_err(|e| e.to_string())?);
        }
        _ => {
            *all.pointer_mut(id).ok_or("Unknown setting")? = v;
            let next = Config::from_json(all).map_err(|e| e.to_string())?;
            let angle_was = std::mem::take(&mut cfg.angle_was);
            *cfg = Config { angle_was, ..next };
            uncover(cfg, id);
        }
    }
    cfg.clean();
    Ok(())
}

/// Change one setting to what was typed. On error nothing changes.
pub fn set(cfg: &mut Config, id: &str, input: &str) -> Result<(), String> {
    let spec = find(id).ok_or("Unknown setting")?;
    let all = json_of(cfg);
    let now = all.pointer(id).ok_or("Unknown setting")?;
    let v = parse(spec.kind, input, now, cfg)?;
    put(cfg, id, v, all)
}

/// Move `v` by `steps`, landing on a multiple of `step`.
fn stepped(v: i64, step: i64, steps: i64) -> i64 {
    let base = if v % step == 0 {
        v
    } else if steps > 0 {
        v.div_euclid(step) * step
    } else {
        (v.div_euclid(step) + 1) * step
    };
    base.saturating_add(step.saturating_mul(steps))
}

/// The number of targets an automatic setting comes to on the sheet.
fn automatic(count: &Count, id: &str) -> i64 {
    match id {
        "/layout/rows" => count.rows,
        "/layout/cols" | "/options/rack/per_row" => count.cols,
        "/options/bull/count" => count.drawn,
        _ => 0,
    }
}

/// Arrow keys and the wheel: `steps` is usually 1 or 10, either way.
pub fn nudge(cfg: &mut Config, id: &str, steps: i64) -> Result<(), String> {
    let spec = find(id).ok_or("Unknown setting")?;
    let steps = steps.clamp(-100, 100);
    let all = json_of(cfg);
    let mut now = all.pointer(id).ok_or("Unknown setting")?;
    // From what every target has, if this one has nothing of its own.
    if let (true, Some(part)) = (now.is_null(), own_part(id)) {
        now = all.pointer(shared(cfg.style, part)).unwrap_or(now);
    }
    let n = now.as_i64().unwrap_or(0);
    let v = match spec.kind {
        // From the spacing on the sheet.
        AutoMeasure if now.is_null() => {
            let (across, down) = count(cfg, cfg.style).apart;
            let shown = match id {
                "/layout/spacing_x" => across,
                "/layout/spacing_y" => down,
                _ => 0,
            };
            if shown == 0 {
                return Ok(());
            }
            let step = length_step(shown, cfg.units.length);
            json!(Size::nm(stepped(shown, step, steps).max(0)))
        }
        Measure | AutoMeasure => {
            let s = Size::deserialize(now).map_err(|e| e.to_string())?;
            let step = match s {
                Size::Length { nm } => length_step(nm, cfg.units.length),
                Size::Angle { micro, unit } => angle_step(micro, unit),
            };
            json!(s.with_raw(stepped(s.raw(), step, steps).max(0)))
        }
        Length if id == "/options/load/seat_step" => {
            json!(stepped(n, slide::seat_step(cfg), steps))
        }
        Length => json!(stepped(n, length_step(n, cfg.units.length), steps)),
        Distance => json!(stepped(n, 10 * cfg.units.distance.nm(), steps)),
        AutoCount => match automatic(&count(cfg, cfg.style), id) {
            0 => json!(n + steps),
            // From the number on the sheet, and never past 1 to automatic.
            shown => json!((if n > 0 { n } else { shown } + steps).max(1)),
        },
        Count => json!(n + steps),
        Points(step) | AutoPoints(step) => json!(stepped(n, step, steps).max(0)),
        Charge => json!(stepped(n, slide::charge_step(cfg), steps)),
        Speed => json!(stepped(n, 50, steps)),
        Toggle | Choice(_) | AutoChoice(_) | Text | Color => return Ok(()),
    };
    put(cfg, id, v, all)
}

/// Move a data card field to where another one is.
pub fn reorder(cfg: &mut Config, from: FieldId, to: FieldId) {
    let at = |c: &Config, id| c.card.fields.iter().position(|f| f.id == id);
    if let (Some(a), Some(b)) = (at(cfg, from), at(cfg, to)) {
        let f = cfg.card.fields.remove(a);
        cfg.card.fields.insert(b, f);
    }
}

/// What is on a sheet of `style` with its current settings.
pub fn count(cfg: &Config, style: Style) -> Count {
    let mut cfg = cfg.clone();
    cfg.switch_style(style);
    cfg.clean();
    page::count(&cfg)
}

/// Whether [`summary`] says how many targets a style has.
pub fn summary_counts(style: Style) -> bool {
    use Style::*;
    !matches!(style, TallTarget | BoxTest | Ladder | Blank)
}

/// One line about a style with its current settings: "9 dots, 1 to 0.5 in".
pub fn summary(cfg: &Config, style: Style, count: &Count) -> String {
    let start = StyleState::for_style(style);
    let (aim, layout) = match cfg.stash.get(&style) {
        _ if style == cfg.style => (&cfg.aim, &cfg.layout),
        Some(s) => (&s.aim, &s.layout),
        None => (&start.aim, &start.layout),
    };
    let n = count.drawn;
    let o = &cfg.options;
    let u = cfg.units.length;
    match style {
        Style::SightIn => some(n, "aim point"),
        // Every dot may have a size of its own.
        Style::DotDrill if layout.custom => some(n, "dot"),
        Style::DotDrill => {
            let (from, to) = (o.dots.largest, o.dots.smallest);
            // The unit once is enough if both have the same.
            let from = match from.unit_label(u) == to.unit_label(u) {
                true => from.step_label(1, u),
                false => from.format(u),
            };
            format!("{}, {from} to {}", some(n, "dot"), to.format(u))
        }
        Style::LoadDev => format!(
            "{}, {} ladder",
            some(n, "bull"),
            match o.load.kind {
                LadderKind::Charge => "charge",
                LadderKind::Seating => "depth",
            }
        ),
        Style::TallTarget => format!("Turret tracking, {}", o.tall.tick.format(u)),
        Style::BoxTest => format!("4 corners, {}", o.box_test.size.format(u)),
        Style::MultiBull => some(n, "bull"),
        Style::AimGrid => format!("{}, {}", some(n, "aim point"), aim.size.format(u)),
        Style::Ladder => format!("Angular rulers, {}", o.ladder.tick.format(u)),
        Style::Steel | Style::PlateRack => format!(
            "{}, {}",
            some(n, "plate"),
            some(count.distances, "distance")
        ),
        Style::Blank => "No aim points".into(),
    }
}

/// What one grid square equals: "1 in = 0.955 MOA", or the length of an
/// angular square: "1 MOA = 1.0472 in".
///
/// With marks only `every` so many squares, it is about the squares they make.
pub fn square_note(cfg: &Config, every: i64) -> (String, String) {
    let s = cfg.grid.square;
    let nm = s.at(cfg.distance) * every;
    let s = s.with_raw(s.raw() * every);
    let other = if s.is_angle() {
        fmt_length(nm, cfg.units.length)
    } else {
        fmt_measured(nm, cfg.distance, cfg.units.angle)
    };
    (s.format(cfg.units.length), other)
}

/// The same for the small squares inside, if there are any.
pub fn small_note(cfg: &Config) -> Option<(String, String)> {
    let n = grid::divisions(cfg);
    // Dots and crosses are only where whole squares meet.
    let lines = !matches!(
        cfg.grid.style,
        GridStyle::None | GridStyle::Dots | GridStyle::Crosses
    );
    if n == 1 || !lines {
        return None;
    }
    let s = cfg.grid.square;
    let small = s.with_raw(s.raw() / n);
    let nm = scaled(1, s.at(cfg.distance), n);
    let other = match s.is_angle() {
        true => fmt_length(nm, cfg.units.length),
        false => fmt_measured(nm, cfg.distance, cfg.units.angle),
    };
    Some((small.format(cfg.units.length), other))
}

/// What a setting is called: for things on the sheet that open it.
pub fn label(cfg: &Config, id: &str) -> String {
    if let Some((n, _)) = spot_part(id) {
        return format!("Target {}", n + 1);
    }
    if id.starts_with("/card/fields/") {
        let n = id.split('/').nth(3).and_then(|n| n.parse::<usize>().ok());
        let field = n.and_then(|n| cfg.card.fields.get(n));
        return field.map_or("", |f| f.id.label()).into();
    }
    match id {
        "/grid/square" => "Grid".into(),
        "/sheet/show_title" => "Title".into(),
        "/sheet/show_distance" => "Distance".into(),
        _ => find(id).map_or("", |s| s.label).into(),
    }
}

/// Make the squares go into the width of the grid `across` times, and end the
/// grid on a line at the top and bottom too.
pub fn fit_grid(cfg: &mut Config, across: i64) -> Result<(), String> {
    if !(2..=10_000).contains(&across) || across % 2 != 0 {
        return Err("Use an even number of squares".into());
    }
    let width = page::grid_width(cfg);
    cfg.grid.square = grid::size_across(cfg, width, across);
    cfg.grid.extent = GridExtent::Sheet;
    if cfg.grid.edge == GridEdge::Cut {
        cfg.grid.edge = GridEdge::Division;
    }
    cfg.clean();
    Ok(())
}

/// Square sizes near this one that fill the width exactly, and how many there
/// are across.
pub fn grid_fits(cfg: &Config) -> Vec<(i64, String)> {
    if cfg.grid.extent == GridExtent::Target || cfg.grid.style == GridStyle::None {
        return Vec::new();
    }
    grid::sizes_that_fit(cfg, page::grid_width(cfg))
        .into_iter()
        .map(|(n, s)| (n, s.format(cfg.units.length)))
        .collect()
}

/// Fill in a file name pattern, leaving out anything a file name can't hold.
pub fn file_name(pattern: &str, style: &str, distance: &str, date: &str) -> String {
    let tight = |s: &str| s.split_whitespace().collect::<Vec<_>>().join("-");
    let s = pattern
        .replace("{Style}", &tight(style))
        .replace("{Distance}", &tight(distance))
        .replace("{YYYY-MM-DD}", date);
    let s: String = s
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    // Windows allows 255 characters for the name, ending and page number.
    let s: String = s.trim().chars().take(150).collect();
    let s = s.trim_end_matches(['.', ' ']);
    // Windows keeps these names for devices, whatever follows the dot.
    let stem = s
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_uppercase();
    let device = matches!(&stem[..], "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|d| {
            let n = stem.strip_prefix(d);
            n.is_some_and(|n| n.len() == 1 && ("1"..="9").contains(&n))
        });
    match s {
        "" => "SPS_Target".into(),
        _ if device => format!("_{s}"),
        _ => s.into(),
    }
}
