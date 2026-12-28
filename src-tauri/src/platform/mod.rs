use core_engine::model::Config;
use core_engine::scene::Scene;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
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

static CHOSEN: LazyLock<Option<PathBuf>> =
    LazyLock::new(|| std::env::var_os("SPS_CONFIG_DIR").map(PathBuf::from));
static DATA: LazyLock<PathBuf> = LazyLock::new(|| CHOSEN.clone().unwrap_or_else(Host::home));

pub fn data_dir() -> &'static Path {
    &DATA
}

pub fn old_dir() -> Option<PathBuf> {
    (CHOSEN.is_none() && !cfg!(debug_assertions)).then(Host::old_dir)
}

pub trait Platform {
    fn old_dir() -> PathBuf {
        directories::BaseDirs::new()
            .map(|d| d.config_dir().to_path_buf())
            .unwrap_or_default()
            .join("SongPrecisionSystems")
            .join("TargetGenerator")
    }

    fn home() -> PathBuf {
        Self::old_dir().join("data")
    }

    fn cache_dir() -> Option<PathBuf> {
        None
    }

    fn remove_old_cache(_identifier: &str) {}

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
