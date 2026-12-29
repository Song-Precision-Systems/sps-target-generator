use crate::window::Frame;
use crate::{platform, store};
use core_engine::convert::{self, Conversion};
use core_engine::fields::{self, Field};
use core_engine::hand::{self, Hand};
use core_engine::help;
use core_engine::model::{Config, Export, FieldId, Style, Units, MOST_SPOTS};
use core_engine::page;
use core_engine::scene::Rect;
use core_engine::sheet::{self, Shown};
use core_engine::units::{fmt_distance, AngleUnit, Size, IN, YD};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::{Cell, LazyCell};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub auto_check: bool,
    pub channel: String,
    pub rulers: bool,
    pub swap_bars: bool,
    pub light_mode: bool,
    pub left_panel: Option<String>,
    pub right_panel: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_check: true,
            channel: "stable".into(),
            rulers: true,
            swap_bars: false,
            light_mode: false,
            left_panel: Some("target".into()),
            right_panel: None,
        }
    }
}

#[derive(Serialize)]
struct Saved<'a> {
    app: &'a AppSettings,
    window: Option<Frame>,
    target: &'a Config,
    presets: &'a [Preset],
}

const FILE: &str = "settings.json";
const OLD_FILES: [&str; 3] = [FILE, "presets.json", "window.json"];

fn read_old(dir: &Path) -> Result<Option<Value>, String> {
    let [settings, presets, window] = OLD_FILES.map(|name| store::read(&dir.join(name)));
    let (mut settings, presets, window) = (settings?, presets?, window?);
    if settings.is_none() && presets.is_none() && window.is_none() {
        return Ok(None);
    }
    let mut all = serde_json::Map::new();
    let mut add = |name: &str, part: Option<Value>| {
        part.and_then(|v| all.insert(name.into(), v));
    };
    let mut part = |name| settings.as_mut()?.get_mut(name).map(Value::take);
    add("app", part("app"));
    add("window", window);
    add("target", part("config"));
    add("presets", presets);
    Ok(Some(all.into()))
}

pub fn remove_old(dir: &Path) {
    for name in OLD_FILES {
        let _ = std::fs::remove_file(dir.join(name));
    }
    for dir in dir.ancestors().take(2) {
        let _ = std::fs::remove_dir(dir);
    }
}

struct Parts<'a, F> {
    saved: Option<Value>,
    damaged: bool,
    backup: &'a LazyCell<Option<Value>, F>,
    whole: &'a Cell<bool>,
}

impl<F: FnOnce() -> Option<Value>> Parts<'_, F> {
    fn take<T: DeserializeOwned>(&mut self, name: &str) -> Option<T> {
        if let Some(saved) = &mut self.saved {
            let part = saved.get_mut(name)?.take();
            if let Ok(part) = serde_json::from_value(part) {
                return Some(part);
            }
            self.whole.set(false);
        } else if !self.damaged {
            return None;
        }
        let part = self.backup.as_ref()?.get(name)?.clone();
        serde_json::from_value(part).ok()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub config: Config,
}

pub fn built_in() -> Vec<Preset> {
    let preset = |name: &str, style, change: fn(&mut Config)| {
        let mut config = Config::with_style(style);
        change(&mut config);
        config.clean();
        Preset {
            name: name.into(),
            config,
        }
    };
    vec![
        preset("Zero, 100 yd, 1 in Grid", Style::SightIn, |c| {
            c.distance = 100 * YD;
        }),
        preset("Load Dev, OCW, 9 Bull", Style::LoadDev, |c| {
            (c.layout.rows, c.layout.cols) = (3, 3);
        }),
        preset("Tracking, Tall Target, 30 MOA", Style::TallTarget, |c| {
            c.options.tall.range = 30;
            c.tile.on = true;
            c.tile.width = 15 * IN / 2;
            c.tile.height = 77 * IN / 2;
        }),
    ]
}

static BUILT_IN_NAMES: LazyLock<Vec<String>> =
    LazyLock::new(|| built_in().into_iter().map(|p| p.name).collect());

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Alone,
    Nudge(String),
    Typing(u32),
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    Edit,
    Duplicate,
    Center,
    Delete,
}

#[derive(Default)]
pub struct Session {
    pub config: Config,
    pub app: AppSettings,
    pub window: Option<Frame>,
    pub moved: bool,
    presets: Vec<Preset>,
    page: usize,
    one_sheet: bool,
    spot: usize,
    convert: Option<Size>,
    undo: Vec<Config>,
    redo: Vec<Config>,
    last: Option<(Step, Instant)>,
    changed: bool,
    turn: u64,
    file: Option<Arc<store::File>>,
    notice: Option<String>,
}

#[derive(Serialize)]
pub struct StyleRow {
    key: String,
    label: String,
    help: &'static str,
}

#[derive(Serialize)]
pub struct CardRow {
    index: usize,
    key: String,
    label: String,
    on: bool,
    value: String,
    reloading: bool,
    help: &'static str,
}

#[derive(Serialize)]
pub struct Part {
    id: String,
    label: String,
    boxes: Vec<[f64; 4]>,
}

#[derive(Serialize)]
pub struct Tiles {
    across: i64,
    down: i64,
    sheets: Vec<[f64; 4]>,
}

#[derive(Serialize)]
pub struct View {
    version: &'static str,
    style: String,
    title: String,
    styles: Vec<StyleRow>,
    units: Vec<Field>,
    grid: Vec<Field>,
    paper: Vec<Field>,
    options: Vec<Field>,
    sheet: Vec<Field>,
    card: Vec<Field>,
    export: Vec<Field>,
    card_fields: Vec<CardRow>,
    svg: String,
    page: usize,
    pages: usize,
    tiles: Option<Tiles>,
    paper_size: [f64; 2],
    grid_box: [f64; 4],
    length_unit: String,
    square: (String, String),
    small_square: Option<(String, String)>,
    squares: [f64; 2],
    fits: Vec<(i64, String)>,
    parts: Vec<Part>,
    distance: String,
    short: Option<String>,
    hand: Option<Hand>,
    covers: Vec<Option<[f64; 4]>>,
    converter: (String, Vec<Conversion>),
    angle_squares: Vec<&'static str>,
    can_undo: bool,
    can_redo: bool,
    presets: Vec<String>,
    built_in: Vec<String>,
    app: AppSettings,
    notice: Option<String>,
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

const NAME_LENGTH: usize = 80;

impl Session {
    pub fn load() -> Self {
        Self::load_from(platform::data_dir(), platform::old_dir().as_deref())
    }

    fn load_from(dir: &Path, old: Option<&Path>) -> Self {
        let mut s = Self::default();
        if let Err(e) = s.open(dir.join(FILE), old) {
            s.notice = Some(e);
        }
        s.config.clean();
        s.presets.iter_mut().for_each(|p| p.config.clean());
        s
    }

    fn open(&mut self, path: PathBuf, old: Option<&Path>) -> Result<(), String> {
        let mut saved = store::read(&path)?;
        let found = saved.is_some() || path.exists();
        self.moved = saved.is_some();
        if let Some(all) = old.filter(|_| !found).map(read_old).transpose()?.flatten() {
            store::File::new(path.clone(), false).save(1, &store::text(&all)?)?;
            saved = Some(all);
            self.changed = true;
        }
        let damaged = found && saved.is_none();
        let on_disk = saved.is_some();
        let backup = LazyCell::new(|| store::read_backup(&path));
        let whole = Cell::new(true);
        let mut parts = Parts {
            saved,
            damaged,
            backup: &backup,
            whole: &whole,
        };
        self.app = parts.take("app").unwrap_or_default();
        self.window = parts.take("window").flatten();
        self.config = parts.take("target").unwrap_or_default();
        let list: Vec<Value> = parts.take("presets").unwrap_or_default();
        for p in list {
            match serde_json::from_value(p) {
                Ok(p) => self.presets.push(p),
                Err(_) => whole.set(false),
            }
        }
        for i in 0..self.presets.len() {
            let name = self.presets[i].name.replace(" // ", ", ");
            if !self.presets.iter().any(|p| same(&p.name, &name)) {
                self.presets[i].name = name;
            }
        }
        if !whole.get() {
            store::set_aside(&path)?;
        }
        let good = whole.get() && !damaged;
        self.changed |= !good;
        self.file = Some(Arc::new(store::File::new(path, good && on_disk)));
        Ok(())
    }

    fn text(&mut self, presets: &[Preset]) -> Result<(u64, Vec<u8>), String> {
        self.turn += 1;
        let saved = Saved {
            app: &self.app,
            window: self.window,
            target: &self.config,
            presets,
        };
        Ok((self.turn, store::text(&saved)?))
    }

    pub fn take_unsaved(&mut self) -> Option<(Arc<store::File>, u64, Vec<u8>)> {
        let file = self.file.clone().filter(|_| self.changed)?;
        let presets = std::mem::take(&mut self.presets);
        let text = self.text(&presets);
        self.presets = presets;
        match text {
            Ok((turn, text)) => {
                self.changed = false;
                Some((file, turn, text))
            }
            Err(e) => {
                self.notice = Some(e);
                None
            }
        }
    }

    pub fn save_failed(&mut self, e: String) {
        self.changed = true;
        self.notice = Some(e);
    }

    pub fn change(
        &mut self,
        step: Step,
        f: impl FnOnce(&mut Config) -> Result<(), String>,
    ) -> Result<(), String> {
        let more = match (&step, &self.last) {
            (Step::Alone, _) | (_, None) => false,
            (Step::Nudge(_), Some((last, at))) => {
                step == *last && at.elapsed() < Duration::from_millis(600)
            }
            (Step::Typing(_), Some((last, _))) => step == *last,
        };
        let start = match self.undo.last().filter(|_| more) {
            Some(first) if matches!(step, Step::Typing(_)) => first,
            _ => &self.config,
        };
        let mut next = start.clone();
        f(&mut next)?;
        if next == self.config {
            return Ok(());
        }
        let before = std::mem::replace(&mut self.config, next);
        let (old, new) = (&before.layout.spots, &self.config.layout.spots);
        if let Some(s) = old.get(self.spot).filter(|_| old.len() != new.len()) {
            let same = new.iter().position(|n| (n.x, n.y) == (s.x, s.y));
            self.spot = same.unwrap_or(self.spot);
        }
        if !more {
            self.undo.push(before);
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
        self.last = Some((step, Instant::now()));
        if self.undo.last() == Some(&self.config) {
            self.undo.pop();
            self.last = None;
        }
        self.redo.clear();
        self.changed = true;
        Ok(())
    }

    pub fn cancel_typing(&mut self, visit: u32) {
        let typed = matches!(&self.last, Some((Step::Typing(v), _)) if *v == visit);
        if let Some(before) = self.undo.pop_if(|_| typed) {
            self.config = before;
            self.last = None;
            self.changed = true;
        }
    }

    pub fn new_target(&mut self) -> Result<(), String> {
        self.change(Step::Alone, |c| {
            let mut fresh = Config {
                units: Units {
                    angle: Units::default().angle,
                    ..c.units.clone()
                },
                paper: c.paper.clone(),
                ..Config::default()
            };
            fresh.set_angle_unit(c.units.angle);
            keep_export(c, &mut fresh);
            fresh.clean();
            *c = fresh;
            Ok(())
        })
    }

    pub fn reset(&mut self) -> Result<(), String> {
        self.change(Step::Alone, |c| {
            *c = Config::default();
            c.clean();
            Ok(())
        })?;
        self.app = AppSettings {
            left_panel: self.app.left_panel.take(),
            right_panel: self.app.right_panel.take(),
            ..AppSettings::default()
        };
        self.page = 0;
        self.changed = true;
        Ok(())
    }

    pub fn show_page(&mut self, page: Option<usize>) {
        self.one_sheet = page.is_some();
        self.page = page.unwrap_or(self.page);
    }

    pub fn pick_target(&mut self, n: usize) {
        self.spot = n;
    }

    fn converting(&self) -> Size {
        self.convert.unwrap_or(Size::angle(1000, AngleUnit::Moa))
    }

    pub fn convert(&mut self, text: &str) -> Result<(), String> {
        self.convert = Some(convert::read(text, self.converting(), &self.config)?);
        Ok(())
    }

    pub fn add_target(&mut self) -> Result<(), String> {
        let like = self.spot;
        let mut added = like;
        self.change(Step::Alone, |c| {
            added = hand::add(c, like)?;
            Ok(())
        })?;
        self.spot = added;
        Ok(())
    }

    pub fn remove_target(&mut self) -> Result<(), String> {
        let n = self.spot;
        self.change(Step::Alone, |c| hand::remove(c, n))
    }

    pub fn change_target(&mut self, n: usize, act: Act) -> Result<(), String> {
        let mut pick = n;
        self.change(Step::Alone, |c| {
            hand::set_custom(c, true)?;
            match act {
                Act::Edit => {}
                Act::Duplicate => pick = hand::add(c, n)?,
                Act::Center => hand::to_middle(c, n)?,
                Act::Delete => hand::remove(c, n)?,
            }
            Ok(())
        })?;
        self.spot = pick;
        Ok(())
    }

    pub fn history(&mut self, back: bool) {
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(c) = from.pop() {
            to.push(std::mem::replace(&mut self.config, c));
            self.last = None;
            self.changed = true;
        }
    }

    pub fn set_app(&mut self, key: &str, value: &str) -> Result<(), String> {
        match (key, value) {
            ("auto_check", "true" | "false") => self.app.auto_check = value == "true",
            ("rulers", "true" | "false") => self.app.rulers = value == "true",
            ("swap_bars", "true" | "false") => self.app.swap_bars = value == "true",
            ("light_mode", "true" | "false") => self.app.light_mode = value == "true",
            ("channel", "stable" | "beta") => self.app.channel = value.into(),
            _ => return Err("Unknown setting".into()),
        }
        self.changed = true;
        Ok(())
    }

    pub fn keep_panels(&mut self, left: Option<String>, right: Option<String>) {
        if (&self.app.left_panel, &self.app.right_panel) != (&left, &right) {
            (self.app.left_panel, self.app.right_panel) = (left, right);
            self.changed = true;
        }
    }

    pub fn set_window(&mut self, window: Option<Frame>) {
        self.window = window;
        self.changed = true;
    }

    fn edit_presets(
        &mut self,
        f: impl FnOnce(&mut Vec<Preset>) -> Result<(), String>,
    ) -> Result<(), String> {
        let file = self.file.clone();
        let file = file.ok_or("Your presets could not be read, so they can't be changed. Restart the app to try again.")?;
        let mut next = self.presets.clone();
        f(&mut next)?;
        let (turn, text) = self.text(&next)?;
        file.save(turn, &text)?;
        self.presets = next;
        self.changed = false;
        Ok(())
    }

    fn check_name(name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Give the preset a name".into());
        }
        if name.chars().count() > NAME_LENGTH {
            return Err("That name is too long".into());
        }
        if built_in().iter().any(|p| same(&p.name, name)) {
            return Err("A built-in preset has that name".into());
        }
        Ok(name.into())
    }

    fn find(&self, name: &str) -> Result<Preset, String> {
        self.presets
            .iter()
            .cloned()
            .chain(built_in())
            .find(|p| p.name == name)
            .ok_or_else(|| "That preset is gone".into())
    }

    pub fn load_preset(&mut self, name: &str) -> Result<(), String> {
        let mut config = self.find(name)?.config;
        self.change(Step::Alone, |c| {
            keep_export(c, &mut config);
            *c = config;
            Ok(())
        })
    }

    pub fn save_preset(&mut self, name: &str) -> Result<(), String> {
        let name = Self::check_name(name)?;
        let config = self.config.clone();
        self.edit_presets(|all| {
            let saved = Preset { name, config };
            match all.iter_mut().find(|p| same(&p.name, &saved.name)) {
                Some(p) => *p = saved,
                None => all.push(saved),
            }
            Ok(())
        })
    }

    pub fn copy_preset(&mut self, name: &str) -> Result<(), String> {
        let config = self.find(name)?.config;
        let base = match name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")) {
            Some((base, n)) if n.parse::<u32>().is_ok() => base,
            _ => name,
        };
        let name = (2..)
            .map(|n| {
                let end = format!(" ({n})");
                let room = NAME_LENGTH - end.len();
                let start: String = base.chars().take(room).collect();
                format!("{}{end}", start.trim_end())
            })
            .find(|n| !self.presets.iter().any(|p| same(&p.name, n)))
            .unwrap_or_default();
        self.edit_presets(|all| {
            all.push(Preset { name, config });
            Ok(())
        })
    }

    pub fn rename_preset(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = Self::check_name(to)?;
        self.edit_presets(|all| {
            if all.iter().any(|p| p.name != from && same(&p.name, &to)) {
                return Err("Another preset has that name".into());
            }
            let p = all.iter_mut().find(|p| p.name == from);
            p.ok_or("That preset is gone")?.name = to;
            Ok(())
        })
    }

    pub fn delete_preset(&mut self, name: &str) -> Result<(), String> {
        self.edit_presets(|all| {
            let at = all.iter().position(|p| p.name == name);
            all.remove(at.ok_or("That preset is gone")?);
            Ok(())
        })
    }

    pub fn file_name(&self, shown: Shown) -> String {
        let c = &self.config;
        let shown = match shown {
            Shown::Calibration => "Calibration",
            Shown::Target => c.style.label(),
        };
        fields::file_name(
            &c.export.name,
            shown,
            &fmt_distance(c.distance, c.units.distance),
            &today(),
        )
    }

    pub fn view(&mut self) -> View {
        let notice = self.notice.take();
        let c = &self.config;
        let (across, down) = page::tiled(c);
        self.one_sheet &= across * down > 1;
        let build = match self.one_sheet {
            true => sheet::build_page,
            false => sheet::build_joined,
        };
        let shown = build(c, &today(), self.page);
        self.page = shown.index;
        let svg = shown.scene.to_svg();
        let (w, h) = (shown.scene.w, shown.scene.h);
        let m = c.paper.margin;
        let grid = shown.scene.grid_box().unwrap_or(Rect {
            x0: m,
            y0: m,
            x1: w - m,
            y1: h - m,
        });
        let inch = |nm: i64| nm as f64 / IN as f64;
        self.spot = self.spot.min(c.layout.spots.len().saturating_sub(1));
        let moved = shown.scene.groups.first().map_or((0, 0), |g| (g.dx, g.dy));
        let single = c.style.has_spots() && shown.count.targets.len() <= MOST_SPOTS;
        let covers = match single {
            true => shown.count.targets.iter(),
            false => [].iter(),
        }
        .map(|t| {
            let (r, (dx, dy)) = (t.covers, moved);
            let sides = [r.x0 + dx, r.y0 + dy, r.x1 + dx, r.y1 + dy];
            t.fits.then(|| sides.map(inch))
        })
        .collect();
        let mut parts: Vec<Part> = Vec::new();
        for q in &shown.scene.parts {
            let at = [q.at.x0, q.at.y0, q.at.x1, q.at.y1].map(inch);
            match parts.iter_mut().find(|p| p.id == q.id) {
                Some(p) => p.boxes.push(at),
                None => parts.push(Part {
                    label: fields::label(c, &q.id),
                    id: q.id.clone(),
                    boxes: vec![at],
                }),
            }
        }
        let square = c.grid.square.at(c.distance).max(1) as f64;
        let panels = fields::panels(c, &shown.count);
        let hand = hand::panel(c, &shown.count, self.spot);
        let size = self.converting();
        View {
            version: env!("CARGO_PKG_VERSION"),
            style: c.style.key(),
            title: c.style.label().into(),
            styles: Style::ALL
                .iter()
                .map(|&s| StyleRow {
                    key: s.key(),
                    label: s.label().into(),
                    help: help::style(s),
                })
                .collect(),
            units: panels.units,
            grid: panels.grid,
            paper: panels.paper,
            options: panels.options,
            sheet: panels.sheet,
            card: panels.card,
            export: panels.export,
            card_fields: c
                .card
                .fields
                .iter()
                .enumerate()
                .map(|(index, f)| CardRow {
                    index,
                    key: f.id.key(),
                    label: f.id.label().into(),
                    on: f.on,
                    value: f.value.clone(),
                    reloading: f.id.is_reloading(),
                    help: help::card(f.id),
                })
                .collect(),
            svg,
            page: self.page,
            pages: shown.total,
            tiles: (across * down > 1).then(|| Tiles {
                across,
                down,
                sheets: shown
                    .joined
                    .iter()
                    .map(|r| [r.x0, r.y0, r.x1, r.y1].map(inch))
                    .collect(),
            }),
            paper_size: [inch(w), inch(h)],
            grid_box: [grid.x0, grid.y0, grid.x1, grid.y1].map(inch),
            length_unit: c.units.length.label().into(),
            square: fields::square_note(c, 1),
            small_square: fields::small_note(c),
            squares: [grid.w(), grid.h()].map(|v| v as f64 / square),
            fits: fields::grid_fits(c),
            parts,
            distance: fmt_distance(c.distance, c.units.distance),
            short: shown.count.short.clone(),
            hand,
            covers,
            converter: (size.format(c.units.length), convert::rows(size, c)),
            angle_squares: match c.units.angle {
                AngleUnit::Moa => vec!["0.5 MOA", "1 MOA"],
                AngleUnit::Mil => vec!["0.1 MIL", "0.2 MIL"],
                AngleUnit::Iphy => vec!["0.5 IPHY", "1 IPHY"],
            },
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            presets: self.presets.iter().map(|p| p.name.clone()).collect(),
            built_in: BUILT_IN_NAMES.clone(),
            app: self.app.clone(),
            notice,
        }
    }
}

fn keep_export(from: &Config, to: &mut Config) {
    let ladder_pages = to.export.ladder_pages;
    to.export = Export {
        ladder_pages,
        ..from.export.clone()
    };
}

pub fn field_id(key: &str) -> Result<FieldId, String> {
    let mut all = FieldId::ALL.iter().copied();
    all.find(|f| f.key() == key)
        .ok_or_else(|| "Unknown field".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Folder;

    fn open(dir: &Folder) -> Session {
        Session::load_from(&dir.0, None)
    }

    fn save(s: &mut Session) {
        let (file, turn, text) = s.take_unsaved().unwrap();
        file.save(turn, &text).unwrap();
    }

    fn set(s: &mut Session, step: Step, id: &str, value: &str) -> Result<(), String> {
        s.change(step, |c| fields::set(c, id, value))
    }

    #[test]
    fn undo_and_redo_restore_the_target() {
        let mut s = Session::default();
        let start = s.config.clone();
        set(&mut s, Step::Alone, "/grid/square", "2 in").unwrap();
        set(&mut s, Step::Alone, "/distance", "200").unwrap();
        let end = s.config.clone();
        s.history(true);
        s.history(true);
        s.history(true);
        assert_eq!(s.config, start);
        s.history(false);
        s.history(false);
        assert_eq!(s.config, end);
    }

    #[test]
    fn held_keys_undo_as_one_step() {
        let mut s = Session::default();
        let start = s.config.clone();
        let mut nudge = |n| {
            let step = Step::Nudge("/grid/square".into());
            s.change(step, |c| fields::nudge(c, "/grid/square", n))
                .unwrap();
        };
        (0..5).for_each(|_| nudge(1));
        s.history(true);
        assert_eq!(s.config, start);
        assert!(!s.view().can_undo);
    }

    #[test]
    fn nudging_there_and_back_leaves_nothing_to_undo() {
        let mut s = Session::default();
        for n in [1, -1] {
            let step = Step::Nudge("/grid/square".into());
            s.change(step, |c| fields::nudge(c, "/grid/square", n))
                .unwrap();
        }
        assert!(!s.view().can_undo);
    }

    #[test]
    fn typing_only_counts_what_was_typed_last() {
        let mut s = Session::default();
        set(&mut s, Step::Alone, "/paper/size", "custom").unwrap();
        let start = s.config.clone();
        for text in ["1", "11"] {
            set(&mut s, Step::Typing(1), "/paper/width", text).unwrap();
        }
        assert_eq!(s.config.paper.width, 11 * IN);
        assert_eq!(s.config.paper.margin, start.paper.margin);
        s.history(true);
        assert_eq!(s.config, start);

        set(&mut s, Step::Typing(2), "/paper/width", "9").unwrap();
        s.cancel_typing(3);
        assert_eq!(s.config.paper.width, 9 * IN);
        s.cancel_typing(2);
        assert_eq!(s.config, start);
    }

    #[test]
    fn a_slide_undoes_as_one_step() {
        let mut s = Session::default();
        set(&mut s, Step::Alone, "/layout/custom", "true").unwrap();
        let start = s.config.clone();
        for to in [1, 5, 9, -3] {
            s.change(Step::Typing(7), |c| {
                fields::slide(c, "/layout/spots/0/x", to)
            })
            .unwrap();
        }
        assert_ne!(s.config, start);
        s.history(true);
        assert_eq!(s.config, start);
    }

    #[test]
    fn a_drag_out_and_back_changes_nothing() {
        for (id, typed) in [
            ("/distance", "2000 yd"),
            ("/paper/width", "30 in"),
            ("/grid/divisions", "18"),
            ("/layout/rows", "40"),
            ("/card/notes_height", "5 in"),
        ] {
            let mut s = Session::default();
            set(&mut s, Step::Alone, "/paper/size", "custom").unwrap();
            set(&mut s, Step::Alone, "/paper/height", "11 in").unwrap();
            set(&mut s, Step::Alone, "/paper/margin", "1 in").unwrap();
            set(&mut s, Step::Alone, id, typed).unwrap();
            let start = s.config.clone();
            let v = s.view();
            let mut all = v.options.iter().chain(&v.grid).chain(&v.paper);
            let known = all.find(|f| f.id == id);
            let f = known.or_else(|| v.card.iter().find(|f| f.id == id));
            let at = f.unwrap().slide.unwrap();
            for to in [at.max - 1, at.min, at.max, at.at.round() as i64] {
                s.change(Step::Typing(7), |c| fields::slide(c, id, to))
                    .unwrap();
            }
            assert_eq!(s.config, start, "{id}");
        }
    }

    #[test]
    fn the_converter_follows_the_distance_and_is_no_change() {
        let mut s = Session::default();
        assert_eq!(s.view().converter.0, "1 MOA");
        s.convert("2 in").unwrap();
        assert!(s.convert("2 yikes").is_err());
        let v = s.view();
        assert_eq!(
            (&*v.converter.0, &*v.converter.1[2].value),
            ("2 in", "1.91")
        );
        assert!(!v.can_undo && !s.changed);
        set(&mut s, Step::Alone, "/distance", "200 yd").unwrap();
        assert_eq!(s.view().converter.1[2].value, "0.955");
    }

    #[test]
    fn picked_targets_can_be_added_and_removed() {
        let mut s = Session::default();
        assert_eq!(s.view().hand.unwrap().total, 0);
        assert!(s.add_target().is_err());
        set(&mut s, Step::Alone, "/style", "aim_grid").unwrap();
        set(&mut s, Step::Alone, "/layout/custom", "true").unwrap();
        let n = s.view().hand.unwrap().total;
        assert_eq!(s.view().covers.len(), n);
        s.pick_target(n - 1);
        s.remove_target().unwrap();
        let hand = s.view().hand.unwrap();
        assert_eq!((hand.picked, hand.total), (n - 2, n - 1));
        s.add_target().unwrap();
        let hand = s.view().hand.unwrap();
        assert_eq!((hand.picked, hand.total), (n - 1, n));
        set(&mut s, Step::Alone, "/style", "steel").unwrap();
        assert!(s.view().hand.is_none() && s.view().covers.is_empty());
        set(&mut s, Step::Alone, "/style", "aim_grid").unwrap();
        assert_eq!(s.view().hand.unwrap().total, n);
    }

    #[test]
    fn one_target_changes_on_its_own() {
        let mut s = Session::default();
        set(&mut s, Step::Alone, "/style", "aim_grid").unwrap();
        for (id, value) in [("/layout/rows", "3"), ("/layout/cols", "3")] {
            set(&mut s, Step::Alone, id, value).unwrap();
        }
        let start = s.config.clone();
        let before = s.view().covers;
        assert_eq!(before.len(), 9);

        s.change_target(3, Act::Delete).unwrap();
        let mut left = before.clone();
        left.remove(3);
        assert_eq!(s.view().covers, left);
        s.history(true);
        assert_eq!(s.config, start);

        s.change_target(0, Act::Center).unwrap();
        let mut traded = before.clone();
        traded.swap(0, 4);
        assert_eq!(s.view().covers, traded);
        assert_eq!(s.view().hand.unwrap().picked, 0);
        s.history(true);

        s.change_target(8, Act::Edit).unwrap();
        assert_eq!(s.view().covers, before);
        assert_eq!(s.view().hand.unwrap().picked, 8);
        s.history(true);

        let small = |s: &mut Session| set(s, Step::Alone, "/aim/size", "0.2 in");
        small(&mut s).unwrap();
        s.change_target(2, Act::Duplicate).unwrap();
        assert_eq!(s.view().hand.unwrap().total, 10);
        assert!(s.change_target(99, Act::Delete).is_err());
        set(&mut s, Step::Alone, "/style", "steel").unwrap();
        assert!(s.change_target(0, Act::Delete).is_err());
    }

    #[test]
    fn a_failed_change_leaves_no_trace() {
        let mut s = Session::default();
        assert!(set(&mut s, Step::Alone, "/grid/square", "x").is_err());
        assert!(!s.view().can_undo && !s.changed);
    }

    #[test]
    fn a_new_target_keeps_units_paper_and_export() {
        let mut s = Session::default();
        for (id, value) in [
            ("/units/angle", "mil"),
            ("/paper/size", "a4"),
            ("/export/format", "png"),
            ("/grid/square", "3 in"),
        ] {
            set(&mut s, Step::Alone, id, value).unwrap();
        }
        s.new_target().unwrap();
        let mut want = Config::default();
        want.set_angle_unit(s.config.units.angle);
        assert_eq!(s.config.options, want.options);
        assert_eq!(s.config.grid, want.grid);
        let view = s.view();
        let format = view.export.iter().find(|f| f.id == "/export/format");
        assert_eq!(format.unwrap().value, "png");
        let paper = view.paper.iter().find(|f| f.id == "/paper/size");
        assert_eq!(paper.unwrap().value, "a4");
    }

    #[test]
    fn a_reset_puts_back_everything_but_presets() {
        let dir = Folder::new("reset");
        let mut s = open(&dir);
        let fresh = s.config.clone();
        s.save_preset("Mine").unwrap();
        for (id, value) in [
            ("/style", "steel"),
            ("/units/angle", "mil"),
            ("/paper/size", "a4"),
            ("/export/format", "png"),
            ("/grid/square", "3 in"),
        ] {
            set(&mut s, Step::Alone, id, value).unwrap();
        }
        s.set_app("channel", "beta").unwrap();
        s.set_app("auto_check", "false").unwrap();
        s.set_app("rulers", "false").unwrap();
        assert!(!s.view().app.rulers);
        s.set_app("swap_bars", "true").unwrap();
        assert!(s.view().app.swap_bars);
        s.set_app("light_mode", "true").unwrap();
        assert!(s.view().app.light_mode);
        let before = s.config.clone();
        s.reset().unwrap();
        assert_eq!(s.config, fresh);
        assert_eq!(s.app, AppSettings::default());
        assert_eq!(s.view().presets, ["Mine"]);
        save(&mut s);
        assert_eq!(open(&dir).config, fresh);
        assert_eq!(open(&dir).view().presets, ["Mine"]);
        s.history(true);
        assert_eq!(s.config, before);
    }

    #[test]
    fn built_ins_survive_saving() {
        for p in built_in() {
            let text = serde_json::to_string(&p.config).unwrap();
            let back: Config = serde_json::from_str(&text).unwrap();
            assert_eq!(back, p.config, "{}", p.name);
        }
    }

    #[test]
    fn old_settings_and_presets_open() {
        let dir = Folder::new("old");
        let old = include_str!("../../crates/core_engine/tests/saved/before-automatic-counts.json");
        let settings = format!(r#"{{"config":{old},"app":{{}}}}"#);
        let presets =
            format!(r#"[{{"name":"Mine","config":{old}}},{{"name":"Mine // 2","config":{old}}}]"#);
        let window = r#"{"x":5,"y":6,"width":900.0,"height":700.0,"maximized":true}"#;
        let old = dir.0.join("Song").join("Old");
        std::fs::create_dir_all(&old).unwrap();
        for (name, text) in OLD_FILES.iter().zip([&*settings, &*presets, window]) {
            std::fs::write(old.join(name), text).unwrap();
        }
        let new = dir.0.join("new");
        let first = Session::load_from(&new, Some(&old));
        assert!(!first.moved && first.changed && old.join(FILE).exists());
        let mut s = Session::load_from(&new, Some(&old));
        assert!(s.moved && !new.join("settings.json.bad").exists());
        let window: Frame = serde_json::from_str(window).unwrap();
        assert_eq!((first.window, s.window), (Some(window), Some(window)));
        assert_eq!((&first.config, &first.app), (&s.config, &s.app));
        remove_old(&old);
        assert!(!dir.0.join("Song").exists() && new.join(FILE).exists());
        assert_eq!(s.config.distance, 200 * YD);
        assert_eq!(s.view().presets, ["Mine", "Mine, 2"]);
        assert_eq!(s.config.sheet.footer_note, "Print at 100%, actual size");
        assert_eq!((s.config.layout.rows, s.config.layout.cols), (0, 0));
        s.new_target().unwrap();
        s.load_preset("Mine").unwrap();
        assert_eq!(s.config.options.rack.per_row, 7);
        assert_eq!(s.config.options.dots.largest.at(s.config.distance), IN);
    }

    #[test]
    fn the_view_says_when_a_typed_count_does_not_fit() {
        let mut s = Session::default();
        set(&mut s, Step::Alone, "/style", "multi_bull").unwrap();
        assert_eq!(s.view().short, None);
        set(&mut s, Step::Alone, "/options/bull/count", "40").unwrap();
        let v = s.view();
        let n = fields::count(&s.config, Style::MultiBull).drawn;
        assert_eq!(v.short, Some(format!("{n} of 40 bulls fit")));
    }

    #[test]
    fn preset_names_stay_apart() {
        let dir = Folder::new("names");
        let mut s = open(&dir);
        s.save_preset("Zero").unwrap();
        s.save_preset("ZERO").unwrap();
        s.copy_preset("ZERO").unwrap();
        s.copy_preset("ZERO (2)").unwrap();
        assert_eq!(s.view().presets, ["ZERO", "ZERO (2)", "ZERO (3)"]);
        assert!(s.rename_preset("ZERO (2)", "zero").is_err());
        s.rename_preset("ZERO", "Zero").unwrap();
        assert!(s.delete_preset("ZERO").is_err());
        let long = "x".repeat(NAME_LENGTH);
        s.save_preset(&long).unwrap();
        s.copy_preset(&long).unwrap();
        let copy = s.presets.last().unwrap().name.clone();
        s.save_preset(&copy).unwrap();
        assert_eq!(open(&dir).view().presets, s.view().presets);
    }

    #[test]
    fn one_bad_preset_does_not_lose_the_rest() {
        let dir = Folder::new("one-bad");
        let mut s = open(&dir);
        s.save_preset("A").unwrap();
        s.save_preset("B").unwrap();
        let file = dir.0.join(FILE);
        let mut all: Value = store::read(&file).unwrap().unwrap();
        all["presets"][0]["config"]["style"] = "from_the_future".into();
        std::fs::write(&file, all.to_string()).unwrap();
        assert_eq!(open(&dir).view().presets, ["B"]);
        assert!(dir.0.join("settings.json.bad").exists());
    }

    #[test]
    fn a_damaged_file_or_part_comes_back_from_the_backup() {
        let dir = Folder::new("backup");
        let mut s = open(&dir);
        s.save_preset("Mine").unwrap();
        set(&mut s, Step::Alone, "/distance", "300").unwrap();
        save(&mut s);
        s.set_app("rulers", "false").unwrap();
        save(&mut s);
        let file = dir.0.join(FILE);
        let good = std::fs::read_to_string(&file).unwrap();
        let mut part: Value = serde_json::from_str(&good).unwrap();
        part["target"]["style"] = "typo".into();
        for (bad, rulers) in [(&good[..good.len() / 2], true), (&part.to_string(), false)] {
            std::fs::write(&file, bad).unwrap();
            let mut s = open(&dir);
            assert_eq!(s.config.distance, 300 * YD);
            assert_eq!(s.app.rulers, rulers);
            assert_eq!(s.view().presets, ["Mine"]);
            save(&mut s);
            let again = open(&dir);
            assert!(!again.changed && again.config == s.config);
        }
    }

    #[test]
    fn deleting_the_file_starts_fresh() {
        let dir = Folder::new("fresh");
        let mut s = open(&dir);
        s.save_preset("A").unwrap();
        s.save_preset("B").unwrap();
        std::fs::remove_file(dir.0.join(FILE)).unwrap();
        assert!(open(&dir).view().presets.is_empty());
    }

    #[test]
    fn an_unreadable_file_is_never_written_over() {
        let dir = Folder::new("locked");
        std::fs::create_dir(dir.0.join(FILE)).unwrap();
        let mut s = open(&dir);
        assert!(s.view().notice.is_some());
        assert!(s.save_preset("A").is_err());
        assert!(s.view().presets.is_empty());
    }
}
