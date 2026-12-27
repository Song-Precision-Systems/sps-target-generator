//! Where the window was, how large, and whether it was maximized: kept in
//! window.json, so the app opens the way it was closed.

use crate::store;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

const FILE: &str = "window.json";
/// As in tauri.conf.json.
const LEAST: (f64, f64) = (760.0, 560.0);
const TITLE_BAR: f64 = 48.0;

/// The size is before the screen's scaling, so it looks the same on any screen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Saved {
    x: i32,
    y: i32,
    width: f64,
    height: f64,
    /// The rest is then what it goes back to.
    maximized: bool,
}

/// The part of a screen windows may use, in its own pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Screen {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    scale: f64,
}

#[derive(Default)]
pub struct Place {
    now: Mutex<Option<Saved>>,
    /// Moved or resized since it was last looked at.
    changed: AtomicBool,
    /// Not on disk yet.
    unsaved: AtomicBool,
}

/// Position and size to open with. None = there is no screen.
fn fit(s: &Saved, screens: &[Screen], main: usize) -> Option<([i32; 2], [i32; 2])> {
    let size = |on: &Screen| {
        let px = |v: f64, least: f64| (v.max(least) * on.scale).round() as i32;
        [px(s.width, LEAST.0), px(s.height, LEAST.1)]
    };
    let shared = |a: i32, a_len: i32, b: i32, b_len: i32| {
        let end = (i64::from(a) + i64::from(a_len)).min(i64::from(b) + i64::from(b_len));
        end - i64::from(a.max(b))
    };
    // How much of the title bar a screen shows. Enough of it has to be there
    // to drag the window by.
    let seen = |on: &Screen| {
        let [width, _] = size(on);
        let bar = (TITLE_BAR * on.scale) as i32;
        let across = shared(s.x, width, on.x, on.width);
        let down = shared(s.y, bar, on.y, on.height);
        (down * 2 >= i64::from(bar) && across * 2 >= i64::from(width)).then_some(across)
    };
    let best = screens
        .iter()
        .filter_map(|on| Some((seen(on)?, on)))
        .max_by_key(|(across, _)| *across);
    if let Some((_, on)) = best {
        return Some(([s.x, s.y], size(on)));
    }
    // That screen is gone, or smaller now.
    let on = screens.get(main).or(screens.first())?;
    let [width, height] = size(on);
    let (width, height) = (width.min(on.width), height.min(on.height));
    let at = [
        on.x + (on.width - width) / 2,
        on.y + (on.height - height) / 2,
    ];
    Some((at, [width, height]))
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

/// Put the window back, before it is shown.
pub fn restore(app: &AppHandle) {
    let Some(w) = window(app) else { return };
    let read = store::read(&store::path(FILE)).ok().flatten();
    let Some(saved) = read.and_then(|v| serde_json::from_value::<Saved>(v).ok()) else {
        // So that a window maximized right away has a size to go back to.
        if let Ok(mut now) = app.state::<Place>().now.lock() {
            *now = measure(&w, false);
        }
        return;
    };
    let monitors = w.available_monitors().unwrap_or_default();
    let main = w.primary_monitor().ok().flatten();
    let main = main.and_then(|m| monitors.iter().position(|o| o.position() == m.position()));
    let screens: Vec<Screen> = monitors
        .iter()
        .map(|m| {
            let area = m.work_area();
            Screen {
                x: area.position.x,
                y: area.position.y,
                width: area.size.width as i32,
                height: area.size.height as i32,
                scale: m.scale_factor(),
            }
        })
        .collect();
    if let Some(([x, y], [width, height])) = fit(&saved, &screens, main.unwrap_or(0)) {
        // The position first: the screen it lands on sets the scaling.
        let _ = w.set_position(PhysicalPosition::new(x, y));
        let _ = w.set_size(PhysicalSize::new(width as u32, height as u32));
    }
    if saved.maximized {
        let _ = w.maximize();
    }
    if let Ok(mut now) = app.state::<Place>().now.lock() {
        *now = Some(saved);
    }
}

pub fn changed(app: &AppHandle) {
    app.state::<Place>().changed.store(true, Ordering::Relaxed);
}

/// Look at the window if it changed. Not while it is changing: a window being
/// maximized has moved before it says that it is maximized.
pub fn look_later(app: &AppHandle) {
    if app.state::<Place>().changed.load(Ordering::Relaxed) {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || look(&handle));
    }
}

/// Note where the window is. Only on the main thread.
pub fn look(app: &AppHandle) {
    let place = app.state::<Place>();
    let Some(w) = window(app) else { return };
    if !w.is_visible().unwrap_or(false) {
        return;
    }
    place.changed.store(false, Ordering::Relaxed);
    // Minimized, it stays what it was before.
    if w.is_minimized().unwrap_or(true) {
        return;
    }
    let Ok(mut now) = place.now.lock() else {
        return;
    };
    let next = match (w.is_maximized().unwrap_or(false), *now) {
        (true, Some(old)) => Some(Saved {
            maximized: true,
            ..old
        }),
        (maximized, _) => measure(&w, maximized),
    };
    if next.is_some() && next != *now {
        *now = next;
        place.unsaved.store(true, Ordering::Relaxed);
    }
}

fn measure(w: &WebviewWindow, maximized: bool) -> Option<Saved> {
    let scale = w.scale_factor().ok()?;
    let (at, size) = (w.outer_position().ok()?, w.inner_size().ok()?);
    Some(Saved {
        x: at.x,
        y: at.y,
        width: f64::from(size.width) / scale,
        height: f64::from(size.height) / scale,
        maximized,
    })
}

/// Write it down if it changed. Losing it is not worth a message.
pub fn save(app: &AppHandle) {
    let place = app.state::<Place>();
    if place.unsaved.swap(false, Ordering::Relaxed) {
        let now = place.now.lock().ok().and_then(|n| *n);
        if let Some(now) = now {
            let _ = store::write(&store::path(FILE), &now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: Screen = Screen {
        x: 0,
        y: 0,
        width: 2560,
        height: 1392,
        scale: 1.0,
    };
    /// To the left of it, at 150%.
    const LEFT: Screen = Screen {
        x: -1920,
        y: 0,
        width: 1920,
        height: 1032,
        scale: 1.5,
    };

    fn saved(x: i32, y: i32, width: f64, height: f64) -> Saved {
        Saved {
            x,
            y,
            width,
            height,
            maximized: false,
        }
    }

    #[test]
    fn a_window_opens_where_it_was() {
        let both = [WIDE, LEFT];
        let s = saved(300, 200, 1101.0, 703.0);
        assert_eq!(fit(&s, &both, 0), Some(([300, 200], [1101, 703])));
        // The other screen has its own scaling.
        let s = saved(-1500, 100, 800.0, 600.0);
        assert_eq!(fit(&s, &both, 0), Some(([-1500, 100], [1200, 900])));
        // Partly past an edge is where it was left.
        let s = saved(-200, 900, 1000.0, 700.0);
        assert_eq!(fit(&s, &[WIDE], 0), Some(([-200, 900], [1000, 700])));
    }

    #[test]
    fn a_window_never_opens_out_of_reach() {
        for (x, y) in [
            (-1500, 100),
            (2500, 0),
            (0, 1380),
            (0, -400),
            (i32::MAX, i32::MIN),
        ] {
            let s = saved(x, y, 1000.0, 700.0);
            assert_eq!(fit(&s, &[WIDE], 0), Some(([780, 346], [1000, 700])));
        }
        // From a larger screen that is gone.
        let s = saved(3000, 0, 3000.0, 2000.0);
        assert_eq!(fit(&s, &[WIDE], 0), Some(([0, 0], [2560, 1392])));
        // Numbers no window has.
        let s = saved(100, 100, -5.0, 0.0);
        assert_eq!(fit(&s, &[WIDE], 0), Some(([100, 100], [760, 560])));
        assert_eq!(fit(&s, &[], 0), None);
    }

    #[test]
    fn the_least_size_is_the_windows_own() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let w = &conf["app"]["windows"][0];
        assert_eq!(
            (w["minWidth"].as_f64(), w["minHeight"].as_f64()),
            (Some(LEAST.0), Some(LEAST.1))
        );
    }
}
