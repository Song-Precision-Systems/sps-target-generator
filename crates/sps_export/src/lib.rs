//! PDF, PNG and SVG output. Every format comes from the same scene.

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref};
use resvg::{tiny_skia, usvg};
use sps_core::scene::Scene;
use sps_core::units::{nm_to_pt, IN};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

pub type Result<T> = std::result::Result<T, String>;

fn tree(scene: &Scene) -> Result<usvg::Tree> {
    usvg::Tree::from_str(&scene.to_svg(), &usvg::Options::default())
        .map_err(|e| format!("Could not read the drawing: {e}"))
}

pub fn svg(scene: &Scene) -> String {
    scene.to_svg()
}

/// Half the processor, so the rest of the computer stays quick.
fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 8))
}

/// Do `work` for each of `all` on up to `threads` threads. The answers, and any
/// error, come in order, as if they were done one by one.
fn each<S: Sync, T: Send>(
    all: &[S],
    threads: usize,
    work: impl Fn(&S) -> Result<T> + Sync,
) -> Result<Vec<T>> {
    let threads = threads.min(all.len());
    if threads < 2 {
        return all.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let some = || {
        let mut done = Vec::new();
        while let Some((n, s)) = {
            let n = next.fetch_add(1, Ordering::Relaxed);
            all.get(n).map(|s| (n, s))
        } {
            done.push((n, work(s)));
        }
        done
    };
    let mut done: Vec<_> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..threads).map(|_| scope.spawn(some)).collect();
        let joined = running.into_iter().map(|t| t.join());
        joined
            .flat_map(|t| t.unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// Whether part of the page is cut to a window, which takes far more memory to
/// draw as dots.
fn clipped(scene: &Scene) -> bool {
    scene.groups.iter().any(|g| g.clip.is_some())
}

/// One PDF page per scene, each exactly the size of its paper.
///
/// The file also asks viewers not to scale it when printing.
pub fn pdf(scenes: &[Scene], copies: usize) -> Result<Vec<u8>> {
    if scenes.is_empty() {
        return Err("There are no pages to export".into());
    }
    let mut next = Ref::new(1);
    let (catalog, pages) = (next.bump(), next.bump());
    let mut out = Pdf::new();
    let mut kids = Vec::new();
    let mut drawings = Vec::new();
    let chunks = each(scenes, threads(), |scene| {
        svg2pdf::to_chunk(&tree(scene)?, svg2pdf::ConversionOptions::default())
            .map_err(|e| format!("Could not make the PDF: {e}"))
    })?;
    for (scene, (chunk, root)) in scenes.iter().zip(chunks) {
        let mut map = HashMap::new();
        let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(|| next.bump()));
        out.extend(&chunk);
        drawings.push((scene, map[&root]));
    }
    for _ in 0..copies.max(1) {
        for (scene, drawing) in &drawings {
            let (page_id, content_id) = (next.bump(), next.bump());
            let (w, h) = (nm_to_pt(scene.w) as f32, nm_to_pt(scene.h) as f32);
            let mut page = out.page(page_id);
            page.media_box(Rect::new(0.0, 0.0, w, h));
            page.parent(pages);
            page.contents(content_id);
            page.resources().x_objects().pair(Name(b"D"), *drawing);
            page.finish();
            // The drawing is one unit square; this restores its real size.
            let mut content = Content::new();
            content.transform([w, 0.0, 0.0, h, 0.0, 0.0]);
            content.x_object(Name(b"D"));
            out.stream(content_id, &content.finish());
            kids.push(page_id);
        }
    }
    let count = kids.len() as i32;
    out.pages(pages).kids(kids).count(count);
    let mut cat = out.catalog(catalog);
    cat.pages(pages);
    cat.insert(Name(b"ViewerPreferences"))
        .dict()
        .pair(Name(b"PrintScaling"), Name(b"None"));
    cat.finish();
    Ok(out.finish())
}

/// 2 GB in memory. A3 at 1200 DPI is about half of that.
const MOST_PIXELS: u64 = 500_000_000;

/// Every page as a PNG, in order.
pub fn pngs(scenes: &[Scene], dpi: u32) -> Result<Vec<Vec<u8>>> {
    let size = |s: &Scene| (s.w as f64 * s.h as f64 * (dpi as f64 / IN as f64).powi(2)) as u64;
    let largest = scenes.iter().map(size).max().unwrap_or(0).max(1);
    // No more memory at once than one page is allowed.
    let most = match scenes.iter().any(clipped) {
        true => 1,
        false => threads().min((MOST_PIXELS / largest).max(1) as usize),
    };
    each(scenes, most, |s| png(s, dpi))
}

/// A PNG at `dpi`, tagged with its resolution so it also prints at true size.
pub fn png(scene: &Scene, dpi: u32) -> Result<Vec<u8>> {
    let tree = tree(scene)?;
    let px = |nm: i64| (nm as f64 * dpi as f64 / IN as f64).round() as u32;
    let (w, h) = (px(scene.w), px(scene.h));
    if w as u64 * h as u64 > MOST_PIXELS {
        return Err(format!(
            "This sheet at {dpi} DPI is too large for a PNG. Choose a lower DPI."
        ));
    }
    let mut map = tiny_skia::Pixmap::new(w, h).ok_or("This sheet is too large for a PNG")?;
    map.fill(tiny_skia::Color::WHITE);
    let k = dpi as f32 / 96.0;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(k, k),
        &mut map.as_mut(),
    );
    if map.pixels().iter().any(|p| !p.is_opaque()) {
        // PNG keeps colors apart from how solid they are.
        for p in map.data_mut().as_chunks_mut::<4>().0 {
            let [r, g, b, a] = *p;
            if let Some(c) = tiny_skia::PremultipliedColorU8::from_rgba(r, g, b, a) {
                let c = c.demultiply();
                *p = [c.red(), c.green(), c.blue(), c.alpha()];
            }
        }
    }
    encode(&map, dpi).map_err(|e| format!("Could not make the PNG: {e}"))
}

fn encode(map: &tiny_skia::Pixmap, dpi: u32) -> std::result::Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut file = png::Encoder::new(&mut out, map.width(), map.height());
    file.set_color(png::ColorType::Rgba);
    file.set_depth(png::BitDepth::Eight);
    let per_metre = (dpi as f64 / 0.0254).round() as u32;
    file.set_pixel_dims(Some(png::PixelDimensions {
        xppu: per_metre,
        yppu: per_metre,
        unit: png::Unit::Meter,
    }));
    let mut file = file.write_header()?;
    file.write_image_data(map.data())?;
    file.finish()?;
    Ok(out)
}

/// A page drawn a few rows at a time, for printers: a whole sheet at 600 dpi
/// would need well over 100 MB at once.
pub struct Raster {
    tree: usvg::Tree,
    /// How many bands to draw at once.
    threads: usize,
    kx: f32,
    ky: f32,
    pub width: u32,
    pub height: u32,
}

impl Raster {
    pub fn new(scene: &Scene, dpi_x: f64, dpi_y: f64) -> Result<Self> {
        let px = |nm: i64, dpi: f64| (nm as f64 * dpi / IN as f64).round() as u32;
        Ok(Self {
            tree: tree(scene)?,
            threads: if clipped(scene) { 1 } else { threads().min(4) },
            kx: (dpi_x / 96.0) as f32,
            ky: (dpi_y / 96.0) as f32,
            width: px(scene.w, dpi_x),
            height: px(scene.h, dpi_y),
        })
    }

    /// The whole page from the top, 512 rows at a time: where the band starts,
    /// how many rows it has, and its dots as [`Self::bgr`] makes them.
    pub fn bands(&self, mut send: impl FnMut(u32, u32, &[u8]) -> Result<()>) -> Result<()> {
        let starts: Vec<u32> = (0..self.height).step_by(512).collect();
        let rows = |y: u32| 512.min(self.height - y);
        for some in starts.chunks(self.threads) {
            let drawn = each(some, self.threads, |&y| self.bgr(y, rows(y)))?;
            for (&y, bits) in some.iter().zip(&drawn) {
                send(y, rows(y), bits)?;
            }
        }
        Ok(())
    }

    /// Rows `y..y + rows` as blue, green, red bytes, each row padded to 4 bytes.
    pub fn bgr(&self, y: u32, rows: u32) -> Result<Vec<u8>> {
        let mut map = tiny_skia::Pixmap::new(self.width, rows).ok_or("That page is too large")?;
        map.fill(tiny_skia::Color::WHITE);
        resvg::render(
            &self.tree,
            tiny_skia::Transform::from_row(self.kx, 0.0, 0.0, self.ky, 0.0, -(y as f32)),
            &mut map.as_mut(),
        );
        let stride = (self.width as usize * 3).div_ceil(4) * 4;
        let mut out = vec![0u8; stride * rows as usize];
        for (from, to) in map
            .data()
            .chunks_exact(self.width as usize * 4)
            .zip(out.chunks_exact_mut(stride))
        {
            for (a, b) in from
                .as_chunks::<4>()
                .0
                .iter()
                .zip(to.as_chunks_mut::<3>().0)
            {
                *b = [a[2], a[1], a[0]];
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_huge_png_is_refused() {
        use sps_core::{scene::Scene, units::IN};
        let page = Scene::single(60 * IN, 60 * IN, Vec::new());
        assert!(super::png(&page, 1200).unwrap_err().contains("lower DPI"));
    }

    /// What a printer gets: the sheet's exact size in dots, the 1 in square
    /// exactly one inch of dots, and no seam between bands.
    #[test]
    fn printer_bands_measure_true() {
        use sps_core::{calibration, model::Paper};
        let scene = calibration::sheet(&Paper::default());
        for (dx, dy) in [(300u32, 300u32), (600, 600), (600, 300)] {
            let r = super::Raster::new(&scene, dx as f64, dy as f64).unwrap();
            assert_eq!((r.width, r.height), (dx * 17 / 2, dy * 11));
            let stride = (r.width as usize * 3).div_ceil(4) * 4;
            let mut page: Vec<u8> = Vec::new();
            r.bands(|y, rows, bits| {
                assert_eq!(
                    (page.len(), bits.len()),
                    (y as usize * stride, rows as usize * stride)
                );
                page.extend(bits);
                Ok(())
            })
            .unwrap();
            let dark = |x: usize, y: usize| page[y * stride + x * 3] < 200;
            // Across and down through the square, clear of its label.
            let (cx, cy) = (r.width as usize / 2, r.height as usize / 2);
            let row = cy + dy as usize / 4 + dy as usize / 20;
            let col = cx + dx as usize / 4 + dx as usize / 20;
            // The centre of the first dark run outwards from the middle.
            let run = |at: &dyn Fn(i64) -> bool, way: i64| {
                let a = (1..).find(|i| at(i * way)).unwrap();
                let b = (a..).find(|i| !at(i * way)).unwrap();
                way as f64 * (a + b - 1) as f64 / 2.0
            };
            let across = |i: i64| dark((cx as i64 + i) as usize, row);
            let width = run(&across, 1) - run(&across, -1);
            assert!((width - dx as f64).abs() <= 1.0, "{width} dots at {dx} dpi");
            let cy = calibration_centre(&scene, dy);
            let down = |i: i64| dark(col, (cy + i) as usize);
            let height = run(&down, 1) - run(&down, -1);
            assert!(
                (height - dy as f64).abs() <= 1.0,
                "{height} dots at {dy} dpi"
            );
        }
    }

    fn calibration_centre(scene: &sps_core::scene::Scene, dpi: u32) -> i64 {
        use sps_core::scene::{Role, Shape};
        let square = scene
            .role(Role::ScaleIn)
            .into_iter()
            .find(|i| matches!(i.shape, Shape::Rect(_)))
            .unwrap();
        square.bounds().centre().y * dpi as i64 / sps_core::units::IN
    }
}
