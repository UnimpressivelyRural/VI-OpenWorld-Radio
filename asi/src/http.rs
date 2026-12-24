// New in VI OpenWorld Radio, written by an AI (Claude).
// Adapted from c4k3ss's update.rs. MIT, https://github.com/c4k3ss/GTA-VI-Spotify-Radio

//! HTTPS over WinHTTP, shared by the plugin and the setup app (gui/).

/// One WinHTTP session, so connections are kept alive between requests (no new TLS handshake at a station change).
pub struct Http { session: *mut core::ffi::c_void }
struct Handle(*mut core::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = windows::Win32::Networking::WinHttp::WinHttpCloseHandle(self.0); } } }
}
impl Drop for Http { fn drop(&mut self) { drop(Handle(self.session)); } }

impl Http {
    pub fn new() -> Result<Http, String> {
        use windows::core::{w, PCWSTR};
        use windows::Win32::Networking::WinHttp::*;
        let session = unsafe { WinHttpOpen(w!("ow_radio"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0) };
        if session.is_null() { return Err("WinHttpOpen failed".into()); }
        unsafe { let _ = WinHttpSetTimeouts(session, 5_000, 5_000, 5_000, 8_000); }
        Ok(Http { session })
    }

    pub fn send(&self, host: &str, method: &str, path: &str, headers: &str, body: &[u8]) -> Result<(u32, Vec<u8>), String> {
        use windows::core::{HSTRING, PCWSTR};
        use windows::Win32::Networking::WinHttp::*;
        unsafe {
            let c = Handle(WinHttpConnect(self.session, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0));
            if c.0.is_null() { return Err(format!("cannot connect to {host}")); }
            let r = Handle(WinHttpOpenRequest(c.0, &HSTRING::from(method), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(),
                                              std::ptr::null(), WINHTTP_FLAG_SECURE));
            if r.0.is_null() { return Err(format!("cannot open a request to {host}")); }
            let headers: Vec<u16> = headers.encode_utf16().collect();
            let len = body.len() as u32;
            WinHttpSendRequest(r.0, Some(&headers), Some(body.as_ptr() as *const _), len, len, 0).map_err(|e| format!("{host}: {e}"))?;
            WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|e| format!("{host}: {e}"))?;
            let (mut status, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(),
                                Some(&mut status as *mut u32 as *mut _), &mut n, std::ptr::null_mut()).map_err(|e| format!("{host}: {e}"))?;
            let (mut out, mut buf) = (Vec::new(), [0u8; 8192]);
            loop {
                let mut got = 0u32;
                WinHttpReadData(r.0, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut got).map_err(|e| format!("{host}: {e}"))?;
                if got == 0 || out.len() > 1 << 20 { break; }
                out.extend_from_slice(&buf[..got as usize]);
            }
            Ok((status, out))
        }
    }
}
