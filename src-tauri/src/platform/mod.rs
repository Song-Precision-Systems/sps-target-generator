use core_engine::model::Config;
use core_engine::scene::Scene;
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

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Printed {
    #[cfg_attr(not(windows), allow(dead_code))]
    Sent,
    #[cfg_attr(windows, allow(dead_code))]
    Opened,
    #[cfg_attr(not(windows), allow(dead_code))]
    Cancelled,
}

pub trait Platform {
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

    fn print(
        window: &WebviewWindow,
        name: &str,
        cfg: &Config,
        pages: &[Scene],
    ) -> Result<Printed, String>;

    fn screen_ppi(_window: &WebviewWindow) -> Option<f64> {
        None
    }

    fn place_maximize(_window: &WebviewWindow, _rect: [i32; 4]) {}
}
