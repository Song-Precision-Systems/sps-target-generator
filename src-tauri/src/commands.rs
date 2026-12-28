//! What the window can ask for. Each command is a thin call into the core.

use crate::platform::{Host, Platform, Printed};
use crate::session::{field_id, today, Act, Session, Step, View};
use crate::store;
use serde::Serialize;
use sps_core::fields;
use sps_core::model::{Config, Format};
use sps_core::scene::Scene;
use sps_core::sheet::{self, Shown};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

type Shared<'a> = State<'a, Mutex<Session>>;
type Reply<T> = Result<T, String>;

fn open<'a>(s: &'a Shared) -> MutexGuard<'a, Session> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

fn then(s: &Shared, f: impl FnOnce(&mut Session) -> Reply<()>) -> Reply<View> {
    let mut s = open(s);
    f(&mut s)?;
    Ok(s.view())
}

#[tauri::command]
pub fn view(s: Shared) -> View {
    open(&s).view()
}

pub fn reveal(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if !w.is_visible().unwrap_or(true) {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
}

#[tauri::command]
pub fn ready(app: AppHandle) {
    reveal(&app);
}

/// `visit` marks one stay in a text box, which undoes as one step.
#[tauri::command]
pub fn edit(s: Shared, id: String, value: String, visit: Option<u32>) -> Reply<View> {
    let step = visit.map_or(Step::Alone, Step::Typing);
    then(&s, |s| s.change(step, |c| fields::set(c, &id, &value)))
}

#[tauri::command]
pub fn cancel_typing(s: Shared, visit: u32) -> Reply<View> {
    then(&s, |s| {
        s.cancel_typing(visit);
        Ok(())
    })
}

#[tauri::command]
pub fn nudge(s: Shared, id: String, steps: i64) -> Reply<View> {
    let step = Step::Nudge(id.clone());
    then(&s, |s| s.change(step, |c| fields::nudge(c, &id, steps)))
}

/// Move a slider to step `to`. `visit` is one drag, which undoes as one step.
#[tauri::command]
pub fn slide(s: Shared, id: String, to: i64, visit: u32) -> Reply<View> {
    then(&s, |s| {
        s.change(Step::Typing(visit), |c| fields::slide(c, &id, to))
    })
}

#[tauri::command]
pub fn pick_target(s: Shared, target: usize) -> Reply<View> {
    then(&s, |s| {
        s.pick_target(target);
        Ok(())
    })
}

#[tauri::command]
pub fn convert(s: Shared, text: String) -> Reply<View> {
    then(&s, |s| s.convert(&text))
}

/// Squares that fill the width of the grid `across` times.
#[tauri::command]
pub fn fit_grid(s: Shared, across: i64) -> Reply<View> {
    then(&s, |s| {
        s.change(Step::Alone, |c| fields::fit_grid(c, across))
    })
}

#[tauri::command]
pub fn add_target(s: Shared) -> Reply<View> {
    then(&s, |s| s.add_target())
}

#[tauri::command]
pub fn remove_target(s: Shared) -> Reply<View> {
    then(&s, |s| s.remove_target())
}

#[tauri::command]
pub fn change_target(s: Shared, target: usize, act: Act) -> Reply<View> {
    then(&s, |s| s.change_target(target, act))
}

#[tauri::command]
pub fn reorder(s: Shared, from: String, to: String) -> Reply<View> {
    let (from, to) = (field_id(&from)?, field_id(&to)?);
    then(&s, |s| {
        s.change(Step::Alone, |c| {
            fields::reorder(c, from, to);
            Ok(())
        })
    })
}

#[tauri::command]
pub fn history(s: Shared, back: bool) -> Reply<View> {
    then(&s, |s| {
        s.history(back);
        Ok(())
    })
}

#[tauri::command]
pub fn show_page(s: Shared, page: usize) -> Reply<View> {
    then(&s, |s| {
        s.show_page(page);
        Ok(())
    })
}

#[tauri::command]
pub fn new_target(s: Shared) -> Reply<View> {
    then(&s, |s| s.new_target())
}

#[tauri::command]
pub fn reset(s: Shared) -> Reply<View> {
    then(&s, |s| s.reset())
}

#[tauri::command]
pub fn load_preset(s: Shared, name: String) -> Reply<View> {
    then(&s, |s| s.load_preset(&name))
}

#[tauri::command]
pub fn save_preset(s: Shared, name: String) -> Reply<View> {
    then(&s, |s| s.save_preset(&name))
}

#[tauri::command]
pub fn copy_preset(s: Shared, name: String) -> Reply<View> {
    then(&s, |s| s.copy_preset(&name))
}

#[tauri::command]
pub fn rename_preset(s: Shared, from: String, to: String) -> Reply<View> {
    then(&s, |s| s.rename_preset(&from, &to))
}

#[tauri::command]
pub fn delete_preset(s: Shared, name: String) -> Reply<View> {
    then(&s, |s| s.delete_preset(&name))
}

#[tauri::command]
pub fn app_setting(s: Shared, key: String, value: String) -> Reply<View> {
    then(&s, |s| s.set_app(&key, &value))
}

/// The files an export makes: one, or one per page for PNG and SVG.
fn render(cfg: &Config, pages: &[Scene]) -> Reply<Vec<Vec<u8>>> {
    match cfg.export.format {
        Format::Pdf => Ok(vec![sps_export::pdf(pages, cfg.export.copies as usize)?]),
        Format::Png => sps_export::pngs(pages, cfg.export.dpi as u32),
        Format::Svg => Ok(pages
            .iter()
            .map(|p| sps_export::svg(p).into_bytes())
            .collect()),
    }
}

/// Where each file goes: the picked name with the format's ending, then
/// `name_2`, `name_3` and so on.
fn file_paths(picked: &Path, ext: &str, count: usize) -> Vec<PathBuf> {
    let right = picked
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext));
    // "v1.2" has no ending of ours, so the whole name is kept.
    let base = match right {
        true => picked.with_extension(""),
        false => picked.to_path_buf(),
    };
    let first = match right {
        true => picked.to_path_buf(),
        false => numbered(&base, "", ext),
    };
    std::iter::once(first)
        .chain((2..=count).map(|n| numbered(&base, &format!("_{n}"), ext)))
        .collect()
}

fn numbered(base: &Path, n: &str, ext: &str) -> PathBuf {
    let mut name = base.as_os_str().to_owned();
    name.push(format!("{n}.{ext}"));
    name.into()
}

/// Exports and prints under way. The window waits for them before it closes.
#[derive(Default)]
pub struct Jobs {
    running: AtomicUsize,
}

impl Jobs {
    pub fn busy(&self) -> bool {
        self.running.load(Ordering::SeqCst) > 0
    }
}

/// Run a job away from the window's thread, so nothing freezes.
async fn job<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce() -> Reply<T> + Send + 'static,
) -> Reply<T> {
    let jobs = app.state::<Jobs>();
    jobs.running.fetch_add(1, Ordering::SeqCst);
    let done = tauri::async_runtime::spawn_blocking(work).await;
    jobs.running.fetch_sub(1, Ordering::SeqCst);
    done.unwrap_or_else(|_| Err("That stopped unexpectedly".into()))
}

/// The open target, or the calibration sheet from the Help menu.
fn sheets(app: &AppHandle, calibration: bool) -> (Config, Vec<Scene>, String) {
    let s = app.state::<Mutex<Session>>();
    // The window can go on changing things while the pages are made.
    let (cfg, name) = {
        let s = open(&s);
        let shown = match calibration {
            true => Shown::Calibration,
            false => Shown::Target,
        };
        (s.config.clone(), s.file_name(shown))
    };
    let sheets = if calibration {
        sheet::calibration(&cfg)
    } else {
        sheet::build(&cfg, &today())
    };
    (cfg, sheets.pages, name)
}

#[derive(Serialize)]
pub struct Saved {
    path: String,
    files: usize,
}

/// Ask where to save, then write the sheet. None = the user cancelled.
#[tauri::command]
pub async fn export(
    app: AppHandle,
    window: WebviewWindow,
    calibration: bool,
) -> Reply<Option<Saved>> {
    let handle = app.clone();
    job(&app, move || save_sheets(&handle, &window, calibration)).await
}

fn save_sheets(app: &AppHandle, window: &WebviewWindow, calibration: bool) -> Reply<Option<Saved>> {
    let (cfg, pages, name) = sheets(app, calibration);
    let ext = cfg.export.format.key();
    let picked = app
        .dialog()
        .file()
        .set_parent(window)
        .add_filter(cfg.export.format.label(), &[&ext])
        .set_file_name(format!("{name}.{ext}"))
        .blocking_save_file();
    let Some(picked) = picked else {
        return Ok(None);
    };
    let picked = picked.into_path().map_err(|e| e.to_string())?;
    let files = render(&cfg, &pages)?;
    let paths = file_paths(&picked, &ext, files.len());
    // The save box only asks about the exact name it was given.
    let there: Vec<String> = paths
        .iter()
        .filter(|p| **p != picked && p.exists())
        .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
        .collect();
    if let Some(first) = there.first() {
        let text = match there.len() {
            1 => format!("{first} already exists. Replace it?"),
            n => format!("{first} and {} more already exist. Replace them?", n - 1),
        };
        let replace = app
            .dialog()
            .message(text)
            .title("Export")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "Replace".into(),
                "Cancel".into(),
            ))
            .parent(window)
            .blocking_show();
        if !replace {
            return Ok(None);
        }
    }
    for (path, bytes) in paths.iter().zip(&files) {
        store::replace(path, bytes)
            .map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    }
    let path = paths[0].display().to_string();
    if cfg.export.open_after {
        // The file is saved either way, so a missing viewer is not an error.
        let _ = app.opener().open_path(&path, None::<&str>);
    }
    Ok(Some(Saved {
        path,
        files: files.len(),
    }))
}

/// The only address the window can open.
const WEBSITE: &str = "https://songprecisionsystems.com";

/// The company site, in the default browser.
#[tauri::command]
pub fn open_website(app: AppHandle) -> Reply<()> {
    app.opener()
        .open_url(WEBSITE, None::<&str>)
        .map_err(|_| "The website could not be opened".into())
}

/// The system print dialog, always at 100%.
#[tauri::command]
pub async fn print(app: AppHandle, window: WebviewWindow, calibration: bool) -> Reply<Printed> {
    let handle = app.clone();
    job(&app, move || {
        let (cfg, pages, name) = sheets(&handle, calibration);
        Host::print(&window, &name, &cfg, &pages)
    })
    .await
}

/// Real pixels per inch of the screen in CSS pixels, for "Actual size".
#[tauri::command]
pub fn screen_ppi(window: WebviewWindow) -> f64 {
    Host::screen_ppi(&window).unwrap_or(96.0)
}

/// Tell the platform where the maximize button is, in CSS pixels.
#[tauri::command]
pub fn place_maximize(window: WebviewWindow, x: f64, y: f64, w: f64, h: f64) {
    let k = window.scale_factor().unwrap_or(1.0);
    let px = |v: f64| (v * k).round() as i32;
    Host::place_maximize(&window, [px(x), px(y), px(w), px(h)]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_names_keep_what_was_typed() {
        let names = |picked: &str, ext, count| -> Vec<String> {
            let paths = file_paths(Path::new(picked), ext, count);
            paths.iter().map(|p| p.display().to_string()).collect()
        };
        assert_eq!(names("a", "pdf", 1), ["a.pdf"]);
        assert_eq!(names("a.PDF", "pdf", 1), ["a.PDF"]);
        assert_eq!(
            names("v1.2", "png", 3),
            ["v1.2.png", "v1.2_2.png", "v1.2_3.png"]
        );
        assert_eq!(names("v1.2.png", "png", 2), ["v1.2.png", "v1.2_2.png"]);
        assert_eq!(names("a.png", "pdf", 1), ["a.png.pdf"]);
    }

    #[test]
    fn every_format_renders() {
        for &format in Format::ALL {
            let mut cfg = Config::default();
            cfg.export.format = format;
            cfg.export.dpi = 72;
            let files = render(&cfg, &sheet::build(&cfg, "").pages).unwrap();
            let magic: &[u8] = match format {
                Format::Pdf => b"%PDF",
                Format::Png => b"\x89PNG",
                Format::Svg => b"<svg",
            };
            assert!(files[0].starts_with(magic));
        }
    }
}
