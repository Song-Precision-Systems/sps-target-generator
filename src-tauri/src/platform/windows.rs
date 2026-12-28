use super::{data_dir, Platform, Printed};
use core_engine::model::{Config, PaperSize};
use core_engine::scene::Scene;
use core_engine::units::{trim, IN, MM};
use export_engine::Raster;
use std::ffi::c_void;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{AbortDoc, EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_RAW_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Windows;

fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".check-{}", std::process::id()));
    std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(&probe, []))
        .and_then(|_| std::fs::remove_file(&probe))
        .is_ok()
}

fn local() -> PathBuf {
    directories::BaseDirs::new()
        .map(|d| d.data_local_dir().to_path_buf())
        .unwrap_or_default()
}

impl Platform for Windows {
    fn home() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.join("data")))
            .filter(|dir| writable(dir))
            .unwrap_or_else(|| local().join("SPS Target Generator").join("data"))
    }

    fn cache_dir() -> Option<PathBuf> {
        Some(data_dir().join("cache"))
    }

    fn remove_old_cache(identifier: &str) {
        let old = local().join(identifier);
        let _ = std::fs::remove_dir_all(old.join("EBWebView"));
        let _ = std::fs::remove_dir(old);
    }

    fn print(
        window: &WebviewWindow,
        name: &str,
        cfg: &Config,
        pages: &[Scene],
    ) -> Result<Printed, String> {
        let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
        std::thread::scope(|s| {
            s.spawn(|| unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let done = print_dialog(HWND(owner as *mut c_void), name, cfg, pages);
                CoUninitialize();
                done
            })
            .join()
            .unwrap_or_else(|_| Err("Printing stopped unexpectedly".into()))
        })
    }

    fn screen_ppi(window: &WebviewWindow) -> Option<f64> {
        let hwnd = window.hwnd().ok()?;
        let (mut x, mut y) = (0, 0);
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            GetDpiForMonitor(monitor, MDT_RAW_DPI, &mut x, &mut y).ok()?;
        }
        let ppi = x as f64 / window.scale_factor().ok()?;
        (40.0..=400.0).contains(&ppi).then_some(ppi)
    }

    fn place_maximize(window: &WebviewWindow, rect: [i32; 4]) {
        let app = window.app_handle().clone();
        let Ok(hwnd) = window.hwnd() else { return };
        let parent = hwnd.0 as isize;
        let _ = window.run_on_main_thread(move || unsafe {
            snap_button(app, HWND(parent as *mut c_void), rect);
        });
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn prepare(dm: &mut DEVMODEW, cfg: &Config, sheet: &Scene) {
    let paper = match cfg.paper.size {
        PaperSize::Letter => Some(DMPAPER_LETTER),
        PaperSize::Legal => Some(DMPAPER_LEGAL),
        PaperSize::Tabloid => Some(DMPAPER_TABLOID),
        PaperSize::A4 => Some(DMPAPER_A4),
        PaperSize::A3 => Some(DMPAPER_A3),
        PaperSize::Custom => None,
    };
    let page = unsafe { &mut dm.Anonymous1.Anonymous1 };
    dm.dmFields &= !(DM_PAPERSIZE | DM_PAPERLENGTH | DM_PAPERWIDTH | DM_FORMNAME);
    if let Some(p) = paper {
        page.dmPaperSize = p as i16;
        dm.dmFields |= DM_PAPERSIZE;
    } else {
        let tenths = |nm: i64| ((nm * 10 + MM / 2) / MM).min(i16::MAX as i64) as i16;
        page.dmPaperWidth = tenths(sheet.w.min(sheet.h));
        page.dmPaperLength = tenths(sheet.w.max(sheet.h));
        dm.dmFields |= DM_PAPERWIDTH | DM_PAPERLENGTH;
    }
    page.dmOrientation = match sheet.w > sheet.h {
        true => DMORIENT_LANDSCAPE,
        false => DMORIENT_PORTRAIT,
    } as i16;
    page.dmScale = 100;
    page.dmCopies = cfg.export.copies as i16;
    dm.dmFields |= DM_ORIENTATION | DM_SCALE | DM_COPIES;
}

struct Global(HGLOBAL);

impl Global {
    unsafe fn lock<T>(&self) -> Option<Locked<'_, T>> {
        if self.0.is_invalid() {
            return None;
        }
        let at = NonNull::new(GlobalLock(self.0) as *mut T)?;
        Some(Locked { at, from: self })
    }
}

impl Drop for Global {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = GlobalFree(Some(self.0));
            }
        }
    }
}

struct Locked<'a, T> {
    at: NonNull<T>,
    from: &'a Global,
}

impl<T> Deref for Locked<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { self.at.as_ref() }
    }
}

impl<T> DerefMut for Locked<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { self.at.as_mut() }
    }
}

impl<T> Drop for Locked<'_, T> {
    fn drop(&mut self) {
        unsafe {
            let _ = GlobalUnlock(self.from.0);
        }
    }
}

unsafe fn print_dialog(
    owner: HWND,
    name: &str,
    cfg: &Config,
    pages: &[Scene],
) -> Result<Printed, String> {
    let sheet = pages.first().ok_or("There are no pages to print")?;
    let mut start = PRINTDLGW {
        lStructSize: size_of::<PRINTDLGW>() as u32,
        Flags: PD_RETURNDEFAULT,
        ..Default::default()
    };
    let _ = PrintDlgW(&mut start);
    let mut d = PRINTDLGEXW {
        lStructSize: size_of::<PRINTDLGEXW>() as u32,
        hwndOwner: owner,
        hDevMode: start.hDevMode,
        hDevNames: start.hDevNames,
        Flags: PD_NOPAGENUMS | PD_NOSELECTION | PD_NOCURRENTPAGE | PD_COLLATE,
        nCopies: cfg.export.copies as u32,
        nStartPage: START_PAGE_GENERAL,
        ..Default::default()
    };
    {
        let settings = std::mem::ManuallyDrop::new(Global(d.hDevMode));
        let locked = settings.lock::<DEVMODEW>();
        if let Some(mut dm) = locked {
            prepare(&mut dm, cfg, sheet);
        }
    }
    let opened = PrintDlgExW(&mut d);
    let (settings, names) = (Global(d.hDevMode), Global(d.hDevNames));
    opened.map_err(|e| format!("Could not open the print dialog: {e}"))?;
    if d.dwResultAction != PD_RESULT_PRINT {
        return Ok(Printed::Cancelled);
    }
    let device = device_name(&names).ok_or("No printer was chosen")?;
    let mut dm = settings.lock::<DEVMODEW>();
    if let Some(dm) = &mut dm {
        dm.Anonymous1.Anonymous1.dmScale = 100;
    }
    let copies = d.nCopies.max(1) as usize;
    let order: Vec<&Scene> = match d.Flags.contains(PD_COLLATE) {
        true => (0..copies).flat_map(|_| pages).collect(),
        false => pages
            .iter()
            .flat_map(|p| std::iter::repeat_n(p, copies))
            .collect(),
    };
    let dm = dm.as_deref().map(|dm| dm as *const DEVMODEW);
    print_pages(&device, dm, None, name, &order)
}

unsafe fn device_name(names: &Global) -> Option<Vec<u16>> {
    let names = names.lock::<DEVNAMES>()?;
    let start = names.at.as_ptr() as *const u16;
    let text = PCWSTR(start.add(names.wDeviceOffset as usize));
    Some(text.as_wide().iter().copied().chain([0]).collect())
}

struct Dc(HDC);
impl Drop for Dc {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.0);
        }
    }
}

unsafe fn print_pages(
    device: &[u16],
    devmode: Option<*const DEVMODEW>,
    output: Option<&str>,
    name: &str,
    pages: &[&Scene],
) -> Result<Printed, String> {
    let dc = Dc(CreateDCW(
        PCWSTR::null(),
        PCWSTR(device.as_ptr()),
        PCWSTR::null(),
        devmode,
    ));
    if dc.0.is_invalid() {
        return Err("Could not reach the printer".into());
    }
    let cap = |i| GetDeviceCaps(Some(dc.0), i);
    let dpi = [cap(LOGPIXELSX), cap(LOGPIXELSY)];
    let paper = [cap(PHYSICALWIDTH), cap(PHYSICALHEIGHT)];
    if dpi.iter().chain(&paper).any(|v| *v <= 0) {
        return Err("The printer did not report its paper size".into());
    }
    // Refuse to print on paper that would cut the sheet, rather than shrink it.
    for p in pages {
        let have = [0, 1].map(|i| paper[i] as f64 / dpi[i] as f64);
        let want = [p.w, p.h].map(|v| v as f64 / IN as f64);
        if (0..2).any(|i| have[i] < want[i] - 0.06) {
            return Err(format!(
                "The printer is set to {} \u{d7} {} in paper, but this sheet is {} \u{d7} {} in. Nothing was printed.",
                trim(have[0], 2),
                trim(have[1], 2),
                trim(want[0], 2),
                trim(want[1], 2)
            ));
        }
    }
    let title = wide(name);
    let output = output.map(wide);
    let info = DOCINFOW {
        cbSize: size_of::<DOCINFOW>() as i32,
        lpszDocName: PCWSTR(title.as_ptr()),
        lpszOutput: output
            .as_ref()
            .map_or(PCWSTR::null(), |o| PCWSTR(o.as_ptr())),
        ..Default::default()
    };
    if StartDocW(dc.0, &info) <= 0 {
        return if GetLastError() == ERROR_CANCELLED {
            Ok(Printed::Cancelled)
        } else {
            Err("The printer did not accept the job".into())
        };
    }
    for page in pages {
        if let Err(e) = print_page(dc.0, page, dpi, paper) {
            AbortDoc(dc.0);
            return Err(e);
        }
    }
    if EndDoc(dc.0) <= 0 {
        return Err("The printer stopped before the job finished".into());
    }
    Ok(Printed::Sent)
}

unsafe fn print_page(dc: HDC, page: &Scene, dpi: [i32; 2], paper: [i32; 2]) -> Result<(), String> {
    let block = dpi.map(|d| (d + 599) / 600);
    let raster = Raster::new(
        page,
        dpi[0] as f64 / block[0] as f64,
        dpi[1] as f64 / block[1] as f64,
    )?;
    if StartPage(dc) <= 0 {
        return Err("The printer could not start a page".into());
    }
    let left =
        (paper[0] - raster.width as i32 * block[0]) / 2 - GetDeviceCaps(Some(dc), PHYSICALOFFSETX);
    let top =
        (paper[1] - raster.height as i32 * block[1]) / 2 - GetDeviceCaps(Some(dc), PHYSICALOFFSETY);
    raster.bands(|y, rows, bits| {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: raster.width as i32,
                biHeight: -(rows as i32),
                biPlanes: 1,
                biBitCount: 24,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let sent = StretchDIBits(
            dc,
            left,
            top + y as i32 * block[1],
            raster.width as i32 * block[0],
            rows as i32 * block[1],
            0,
            0,
            raster.width as i32,
            rows as i32,
            Some(bits.as_ptr() as *const c_void),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        if sent == 0 || sent == GDI_ERROR {
            return Err("The printer could not draw the sheet".into());
        }
        Ok(())
    })?;
    if EndPage(dc) <= 0 {
        return Err("The printer could not finish a page".into());
    }
    Ok(())
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static BUTTON: OnceLock<isize> = OnceLock::new();

unsafe fn snap_button(app: AppHandle, parent: HWND, [x, y, w, h]: [i32; 4]) {
    let _ = APP.set(app);
    let button = *BUTTON.get_or_init(|| {
        let module: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(snap_proc),
            hInstance: module,
            lpszClassName: w!("SpsSnapButton"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let made = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP,
            w!("SpsSnapButton"),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            Some(module),
            None,
        )
        .unwrap_or_default();
        let _ = SetLayeredWindowAttributes(made, COLORREF(0), 255, LWA_ALPHA);
        made.0 as isize
    });
    let button = HWND(button as *mut c_void);
    if !button.is_invalid() {
        let _ = SetWindowPos(button, Some(HWND_TOP), x, y, w, h, SWP_NOACTIVATE);
    }
}

fn hover(on: bool) {
    static NOW: AtomicBool = AtomicBool::new(false);
    if NOW.swap(on, Ordering::Relaxed) == on {
        return;
    }
    if let Some(app) = APP.get() {
        let _ = app.emit("maximize-hover", on);
    }
}

unsafe extern "system" fn snap_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => return LRESULT(HTMAXBUTTON as isize),
        WM_NCMOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut t);
            hover(true);
        }
        WM_NCMOUSELEAVE | WM_MOUSELEAVE => hover(false),
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => return LRESULT(0),
        WM_NCLBUTTONUP => {
            if let Ok(parent) = GetParent(h) {
                let show = if IsZoomed(parent).as_bool() {
                    SW_RESTORE
                } else {
                    SW_MAXIMIZE
                };
                let _ = ShowWindow(parent, show);
            }
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn print_to_file() {
        let out = std::env::var("SPS_PRINT_TO").expect("set SPS_PRINT_TO");
        let cfg = Config::default();
        let pages = core_engine::sheet::build(&cfg, "").pages;
        let device = wide("Microsoft Print to PDF");
        let pages: Vec<&Scene> = pages.iter().collect();
        let done = unsafe { print_pages(&device, None, Some(&out), "SPS print test", &pages) };
        assert_eq!(done, Ok(Printed::Sent));
    }
}
