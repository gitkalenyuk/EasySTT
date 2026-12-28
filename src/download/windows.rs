use super::*;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Networking::WinHttp::*;

struct Internet(*mut c_void);
impl Internet {
    fn new(raw: *mut c_void) -> Result<Self, String> {
        if raw.is_null() {
            Err(last())
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        // SAFETY: this wrapper owns one handle acquired from WinHTTP.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn last() -> String {
    std::io::Error::last_os_error().to_string()
}
fn check(ok: i32) -> Result<(), String> {
    if ok == 0 { Err(last()) } else { Ok(()) }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub(super) fn fetch(
    asset: &Asset,
    stop: &AtomicBool,
    mut read: impl FnMut(u64),
) -> Result<Vec<u8>, String> {
    let host = wide("huggingface.co");
    let url = asset.url();
    let path = wide(url.strip_prefix("https://huggingface.co").ok_or("HTTPS")?);
    let agent = wide(concat!("EasySTT/", env!("CARGO_PKG_VERSION")));
    let get = wide("GET");
    // SAFETY: all request handles are synchronous and RAII-owned. The buffers pointed
    // to by the API stay live for the duration of their respective calls.
    unsafe {
        let session = Internet::new(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        check(WinHttpSetTimeouts(
            session.0, 12_000, 12_000, 25_000, 35_000,
        ))?;
        let conn = Internet::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
        let req = Internet::new(WinHttpOpenRequest(
            conn.0,
            get.as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        check(WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            4,
        ))?;
        check(WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0))?;
        check(WinHttpReceiveResponse(req.0, null_mut()))?;
        let mut status = 0u32;
        let mut len = 4u32;
        check(WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut len,
            null_mut(),
        ))?;
        if status != 200 {
            return Err(format!("HTTP {status}"));
        }
        let mut bytes = Vec::with_capacity(asset.bytes as usize);
        let mut block = vec![0u8; 128 * 1024];
        while !stop.load(Ordering::Relaxed) {
            let mut n = 0u32;
            check(WinHttpReadData(
                req.0,
                block.as_mut_ptr().cast(),
                block.len() as u32,
                &mut n,
            ))?;
            if n == 0 {
                break;
            }
            if bytes.len() + n as usize > asset.bytes as usize {
                return Err("Content-Length".into());
            }
            bytes.extend_from_slice(&block[..n as usize]);
            read(bytes.len() as u64);
        }
        Ok(bytes)
    }
}
