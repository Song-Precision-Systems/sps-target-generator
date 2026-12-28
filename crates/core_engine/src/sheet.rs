use crate::calibration;
use crate::ink;
use crate::model::{Config, Style};
use crate::page;
use crate::scene::Scene;
use crate::targets::Count;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Calibration,
    Target,
}

pub struct Sheets {
    pub shown: Shown,
    pub pages: Vec<Scene>,
    pub count: Count,
}

pub fn calibration(cfg: &Config) -> Sheets {
    Sheets {
        shown: Shown::Calibration,
        pages: vec![calibration::sheet(&cfg.paper)],
        count: Count::default(),
    }
}

pub fn build(cfg: &Config, today: &str) -> Sheets {
    let mut cfg = cfg.clone();
    cfg.clean();
    let (mut pages, count) = page::pages(&cfg, today, 0, None);
    pages.extend((1..ladder_sheets(&cfg)).flat_map(|n| page::pages(&cfg, today, n, None).0));
    if cfg.export.save_ink {
        pages.iter_mut().for_each(ink::save);
    }
    Sheets {
        shown: Shown::Target,
        pages,
        count,
    }
}

fn ladder_sheets(cfg: &Config) -> i64 {
    match cfg.style {
        Style::LoadDev => cfg.export.ladder_pages,
        _ => 1,
    }
}

pub struct Page {
    pub scene: Scene,
    pub index: usize,
    pub total: usize,
    pub count: Count,
}

pub fn build_page(cfg: &Config, today: &str, page: usize) -> Page {
    let mut cfg = cfg.clone();
    cfg.clean();
    let each = page::per_sheet(&cfg);
    let total = ladder_sheets(&cfg) * each;
    let index = i64::try_from(page).unwrap_or(i64::MAX).min(total - 1);
    let ladder = index / each;
    let (mut scenes, mut count) = page::pages(&cfg, today, ladder, Some(index % each));
    if ladder > 0 {
        count = page::count(&cfg);
    }
    let mut scene = scenes.remove(0);
    if cfg.export.save_ink {
        ink::save(&mut scene);
    }
    Page {
        scene,
        index: index as usize,
        total: total as usize,
        count,
    }
}
