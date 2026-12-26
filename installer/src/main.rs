//! The window: one dialog while it downloads, and one if something is wrong.
#![windows_subsystem = "windows"]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    window::main();
}

#[cfg(windows)]
mod window {
    use sps_installer::{download, run, Problem, Source, Step, RELEASES};
    use std::sync::{Arc, Mutex, MutexGuard};
    use windows::core::{w, HRESULT, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, S_OK, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Controls::*;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SendMessageW, IDCANCEL, SM_CXICON, SW_SHOWNORMAL,
    };

    const TITLE: PCWSTR = w!("SPS Target Generator Setup");
    const AGAIN: i32 = 100;
    const PAGE: i32 = 101;

    #[derive(Default)]
    struct Now {
        version: String,
        got: u64,
        all: Option<u64>,
        /// The bar has a length to fill.
        filling: bool,
        cancelled: bool,
        done: Option<Result<Vec<u8>, Problem>>,
    }

    type Shared = Mutex<Now>;

    fn lock(now: &Shared) -> MutexGuard<'_, Now> {
        now.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn main() {
        loop {
            let problem = match fetch().and_then(|setup| run(&setup, &[])) {
                Ok(_) | Err(Problem::Cancelled) => return,
                Err(p) => p,
            };
            match explain(&problem) {
                AGAIN => {}
                PAGE => return open_page(),
                _ => return,
            }
        }
    }

    fn open_page() {
        let page = HSTRING::from(RELEASES);
        // SAFETY: plain strings that live through the call.
        unsafe { ShellExecuteW(None, w!("open"), &page, None, None, SW_SHOWNORMAL) };
    }

    /// Downloads while the dialog shows how far it is.
    fn fetch() -> Result<Vec<u8>, Problem> {
        let now = Arc::new(Shared::default());
        let theirs = Arc::clone(&now);
        std::thread::spawn(move || {
            let done = download(&Source::GITHUB, &mut |step| {
                let mut now = lock(&theirs);
                match step {
                    Step::Found(v) => now.version = v.into(),
                    Step::Got(got, all) => (now.got, now.all) = (got, all),
                }
                !now.cancelled
            });
            lock(&theirs).done = Some(done);
        });
        dialog(
            w!("Downloading SPS Target Generator"),
            w!("Finding the newest version."),
            &[],
            TDCBF_CANCEL_BUTTON,
            Some(&now),
        );
        let mut now = lock(&now);
        now.cancelled = true;
        now.done.take().unwrap_or(Err(Problem::Cancelled))
    }

    /// Says what is wrong. Gives back the button.
    fn explain(problem: &Problem) -> i32 {
        let (head, text) = match problem {
            Problem::Offline => (
                "Can't Reach GitHub",
                "Check your internet connection, then try again.".into(),
            ),
            Problem::Refused(n) => (
                "GitHub Isn't Available",
                format!("Try again in a few minutes. GitHub answered with error {n}."),
            ),
            Problem::Unsafe => (
                "Download Failed Its Safety Check",
                "The file isn't the one Song Precision Systems signed. Nothing was installed."
                    .into(),
            ),
            Problem::Blocked(why) => ("Setup Couldn't Start", why.clone()),
            Problem::Cancelled => return 0,
        };
        let (head, text) = (HSTRING::from(head), HSTRING::from(text));
        let button = |id, text| TASKDIALOG_BUTTON {
            nButtonID: id,
            pszButtonText: text,
        };
        dialog(
            PCWSTR(head.as_ptr()),
            PCWSTR(text.as_ptr()),
            &[
                button(AGAIN, w!("Try Again")),
                button(PAGE, w!("Open Releases Page")),
            ],
            TDCBF_CLOSE_BUTTON,
            None,
        )
    }

    fn dialog(
        head: PCWSTR,
        text: PCWSTR,
        buttons: &[TASKDIALOG_BUTTON],
        common: TASKDIALOG_COMMON_BUTTON_FLAGS,
        now: Option<&Arc<Shared>>,
    ) -> i32 {
        // SAFETY: everything pointed to outlives the call, which returns only
        // once the dialog is closed.
        unsafe {
            let mut flags = TDF_CAN_BE_MINIMIZED | TDF_ALLOW_DIALOG_CANCELLATION;
            let own = GetModuleHandleW(None).unwrap_or_default().into();
            let mut c = TASKDIALOGCONFIG {
                cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
                hInstance: own,
                dwCommonButtons: common,
                pszWindowTitle: TITLE,
                pszMainInstruction: head,
                pszContent: text,
                cButtons: buttons.len() as u32,
                pButtons: buttons.as_ptr(),
                ..Default::default()
            };
            // The app's own icon, sharp at any scale.
            let side = GetSystemMetrics(SM_CXICON);
            if let Ok(icon) = LoadIconWithScaleDown(Some(own), PCWSTR(1 as _), side, side) {
                flags |= TDF_USE_HICON_MAIN;
                c.Anonymous1.hMainIcon = icon;
            }
            if let Some(now) = now {
                flags |= TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER;
                c.pfCallback = Some(tick);
                c.lpCallbackData = Arc::as_ptr(now) as isize;
            }
            c.dwFlags = flags;
            let mut picked = 0;
            let _ = TaskDialogIndirect(&c, Some(&mut picked), None, None);
            picked
        }
    }

    /// Called about five times a second while downloading.
    unsafe extern "system" fn tick(
        window: HWND,
        what: TASKDIALOG_NOTIFICATIONS,
        _: WPARAM,
        _: LPARAM,
        data: isize,
    ) -> HRESULT {
        // SAFETY: `fetch` keeps this alive until the dialog has closed.
        let now = unsafe { &*(data as *const Shared) };
        let send = |m: TASKDIALOG_MESSAGES, a: usize, b: isize| {
            // SAFETY: the window is open while it calls this.
            unsafe { SendMessageW(window, m.0 as u32, Some(WPARAM(a)), Some(LPARAM(b))) };
        };
        if what == TDN_CREATED {
            send(TDM_SET_PROGRESS_BAR_MARQUEE, 1, 0);
        }
        if what != TDN_TIMER {
            return S_OK;
        }
        let mut now = lock(now);
        if now.done.is_some() {
            drop(now);
            send(TDM_CLICK_BUTTON, IDCANCEL.0 as usize, 0);
            return S_OK;
        }
        let Some(all) = now.all.filter(|a| *a > 0 && !now.version.is_empty()) else {
            return S_OK;
        };
        if !now.filling {
            now.filling = true;
            send(TDM_SET_MARQUEE_PROGRESS_BAR, 0, 0);
        }
        let done = (now.got * 100 / all) as usize;
        let mb = |n: u64| n as f64 / 1e6;
        let (got, version) = (mb(now.got), &now.version);
        let text = HSTRING::from(format!("Version {version}, {got:.1} of {:.1} MB", mb(all)));
        drop(now);
        send(TDM_SET_PROGRESS_BAR_POS, done, 0);
        let content = TDE_CONTENT.0 as usize;
        send(TDM_UPDATE_ELEMENT_TEXT, content, text.as_ptr() as isize);
        S_OK
    }
}
