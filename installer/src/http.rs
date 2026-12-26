//! Downloads through Windows itself, so proxies and certificates work as they
//! do in the rest of Windows.

use crate::Problem;
use std::ffi::c_void;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> Result<Self, Problem> {
        match h.is_null() {
            true => Err(Problem::Offline),
            false => Ok(Self(h)),
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by WinHTTP and closed only here.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn number(request: &Handle, what: u32) -> Option<u32> {
    let (mut n, mut size) = (0u32, 4u32);
    // SAFETY: a number is written into four bytes, as the size says.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            what | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut n).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .ok()
    .map(|()| n)
}

/// The file at `url`, of at most `most` bytes. `step` is told how much there is
/// so far and in all, and gives back false to stop.
pub fn get(
    url: &str,
    most: u64,
    step: &mut dyn FnMut(u64, Option<u64>) -> bool,
) -> Result<Vec<u8>, Problem> {
    let (scheme, rest) = url.split_once("://").ok_or(Problem::Unsafe)?;
    let secure = scheme == "https";
    let (host, path) = rest.split_once('/').ok_or(Problem::Unsafe)?;
    let (host, port) = match host.split_once(':') {
        Some((host, port)) => (host, port.parse().map_err(|_| Problem::Unsafe)?),
        None => (host, if secure { 443 } else { 80 }),
    };
    let offline = |_| Problem::Offline;
    // SAFETY: every handle is checked and outlives its use, and every buffer is
    // as long as WinHTTP is told.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("SPS-Target-Generator-Setup"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        let _ = WinHttpSetTimeouts(session.0, 15_000, 15_000, 30_000, 30_000);
        let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            &HSTRING::from(format!("/{path}")),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            match secure {
                true => WINHTTP_FLAG_SECURE,
                false => WINHTTP_OPEN_REQUEST_FLAGS(0),
            },
        ))?;
        // Always GitHub's own answer, never one kept from before.
        let fresh: Vec<u16> = "Cache-Control: no-cache\r\n".encode_utf16().collect();
        WinHttpSendRequest(request.0, Some(&fresh), None, 0, 0, 0).map_err(offline)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(offline)?;
        match number(&request, WINHTTP_QUERY_STATUS_CODE) {
            Some(200) => {}
            status => return Err(Problem::Refused(status.unwrap_or(0))),
        }
        let all = number(&request, WINHTTP_QUERY_CONTENT_LENGTH).map(u64::from);
        let (mut out, mut part) = (Vec::new(), vec![0u8; 64 << 10]);
        loop {
            if !step(out.len() as u64, all) {
                return Err(Problem::Cancelled);
            }
            let mut n = 0;
            WinHttpReadData(
                request.0,
                part.as_mut_ptr().cast(),
                part.len() as u32,
                &mut n,
            )
            .map_err(offline)?;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&part[..n as usize]);
            if out.len() as u64 > most {
                return Err(Problem::Unsafe);
            }
        }
        // Cut off partway is a connection problem, not a forged file.
        match all {
            Some(all) if out.len() as u64 != all => Err(Problem::Offline),
            _ => Ok(out),
        }
    }
}
