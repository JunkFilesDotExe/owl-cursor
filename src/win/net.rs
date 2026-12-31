//! The only part of the program that uses the network: fetch one file over https, through Windows' own web client.
use super::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut core::ffi::c_void);
impl Drop for Handle { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
impl Handle { fn new(h: *mut core::ffi::c_void) -> Option<Handle> { (!h.is_null()).then_some(Handle(h)) } }

/// The whole file, or nothing. It says no more about itself than its name.
pub fn get(url: &str, most: usize) -> Option<Vec<u8>> {
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") { (true, r) } else if cfg!(feature = "test-updates") { (false, url.strip_prefix("http://")?) } else { return None };
    let (host, path) = rest.split_once('/')?; let (host, port) = host.split_once(':').map_or((host, if secure { 443 } else { 80 }), |(h, p)| (h, p.parse().unwrap_or(0)));
    unsafe {
        let s = Handle::new(WinHttpOpen(wide("OwlCursor").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(s.0, 15000, 15000, 15000, 30000);
        let c = Handle::new(WinHttpConnect(s.0, wide(host).as_ptr(), port, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, wide("GET").as_ptr(), wide(&format!("/{path}")).as_ptr(), null(), null(), null(), if secure { WINHTTP_FLAG_SECURE } else { 0 }))?;
        // No cookies and no signing in, whatever the other side asks for. GitHub passes a download on to another address
        // of its own; from https that may only lead to https, which is what Windows does by itself.
        let off = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION; WinHttpSetOption(r.0, WINHTTP_OPTION_DISABLE_FEATURE, (&raw const off).cast(), 4);
        if WinHttpSendRequest(r.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(r.0, null_mut()) == 0 { return None; }
        let ask = |what: u32| { let (mut v, mut n) = (0u32, 4u32); (WinHttpQueryHeaders(r.0, what | WINHTTP_QUERY_FLAG_NUMBER, null(), (&raw mut v).cast(), &mut n, null_mut()) != 0).then_some(v) };
        if ask(WINHTTP_QUERY_STATUS_CODE) != Some(200) { return None; }
        let long = ask(WINHTTP_QUERY_CONTENT_LENGTH); let mut out = vec![]; let mut part = [0u8; 16384];
        loop {
            let mut n = 0; if WinHttpReadData(r.0, part.as_mut_ptr().cast(), part.len() as u32, &mut n) == 0 { return None; }
            if n == 0 { break; } out.extend_from_slice(&part[..n as usize]); if out.len() > most { return None; }
        }
        // A connection that broke off early can look like the end of the file.
        long.is_none_or(|l| l as usize == out.len()).then_some(out)
    }
}
