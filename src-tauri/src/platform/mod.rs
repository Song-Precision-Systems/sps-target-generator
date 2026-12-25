//! Everything that differs between operating systems. To port the app, add an
//! implementation of [`Platform`] and pick it below.

use sps_core::model::Config;
use sps_core::scene::Scene;
use std::path::PathBuf;
use tauri::WebviewWindow;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::Windows as Host;

#[cfg(not(windows))]
mod generic;
#[cfg(not(windows))]
pub use generic::Generic as Host;

/// How a print ended.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Printed {
    #[cfg_attr(not(windows), allow(dead_code))]
    Sent,
    /// Opened in a viewer to print from there.
    #[cfg_attr(windows, allow(dead_code))]
    Opened,
    #[cfg_attr(not(windows), allow(dead_code))]
    Cancelled,
}

pub trait Platform {
    /// Where settings live. `SPS_CONFIG_DIR` overrides it, for tests.
    fn config_dir() -> PathBuf {
        if let Some(dir) = std::env::var_os("SPS_CONFIG_DIR") {
            return dir.into();
        }
        directories::BaseDirs::new()
            .map(|d| d.config_dir().to_path_buf())
            .unwrap_or_default()
            .join("SongPrecisionSystems")
            .join("TargetGenerator")
    }

    /// Print at exactly 100%, asking for the printer first.
    fn print(
        window: &WebviewWindow,
        name: &str,
        cfg: &Config,
        pages: &[Scene],
    ) -> Result<Printed, String>;

    /// The screen's true CSS pixels per inch, if the system knows it.
    fn screen_ppi(_window: &WebviewWindow) -> Option<f64> {
        None
    }

    /// Hook up native behaviour for the custom maximize button.
    fn place_maximize(_window: &WebviewWindow, _rect: [i32; 4]) {}
}
