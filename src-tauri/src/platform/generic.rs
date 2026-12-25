//! macOS and Linux, until each has its own implementation: printing opens the
//! PDF, which asks its viewer not to scale it.

use super::{Platform, Printed};
use sps_core::model::Config;
use sps_core::scene::Scene;
use tauri::{Manager, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

pub struct Generic;

impl Platform for Generic {
    fn print(
        window: &WebviewWindow,
        name: &str,
        cfg: &Config,
        pages: &[Scene],
    ) -> Result<Printed, String> {
        let path = std::env::temp_dir().join(format!("{name}.pdf"));
        let pdf = sps_export::pdf(pages, cfg.export.copies as usize)?;
        std::fs::write(&path, pdf).map_err(|e| e.to_string())?;
        window
            .app_handle()
            .opener()
            .open_path(path.to_string_lossy(), None::<&str>)
            .map_err(|e| e.to_string())?;
        Ok(Printed::Opened)
    }
}
