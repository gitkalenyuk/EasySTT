use super::*;
use std::ffi::{CString, c_char, c_int, c_void};

unsafe extern "C" {
    fn et_fetch(
        url: *const c_char,
        agent: *const c_char,
        receive: unsafe extern "C" fn(*mut c_void, *const u8, usize) -> c_int,
        state: *mut c_void,
    ) -> c_int;
}

struct Receiver<'a> {
    stop: &'a AtomicBool,
    read: &'a mut dyn FnMut(u64),
    bytes: Vec<u8>,
    max: usize,
}
unsafe extern "C" fn receive(ctx: *mut c_void, raw: *const u8, n: usize) -> c_int {
    // This callback runs synchronously on the download thread, never after et_fetch.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let r = unsafe { &mut *ctx.cast::<Receiver<'_>>() };
        if r.stop.load(Ordering::Relaxed) || n > r.max - r.bytes.len() {
            return 0;
        }
        if n > 0 {
            if raw.is_null() {
                return 0;
            }
            r.bytes
                .extend_from_slice(unsafe { std::slice::from_raw_parts(raw, n) });
            (r.read)(r.bytes.len() as u64);
        }
        1
    }))
    .unwrap_or(0)
}
pub(super) fn fetch(
    asset: &Asset,
    stop: &AtomicBool,
    mut read: impl FnMut(u64),
) -> Result<Vec<u8>, String> {
    let url = CString::new(asset.url()).map_err(|e| e.to_string())?;
    let agent = CString::new(concat!("EasySTT/", env!("CARGO_PKG_VERSION"))).unwrap();
    let mut r = Receiver {
        stop,
        read: &mut read,
        bytes: Vec::with_capacity(asset.bytes as usize),
        max: asset.bytes as usize,
    };
    let status = unsafe { et_fetch(url.as_ptr(), agent.as_ptr(), receive, (&raw mut r).cast()) };
    match status {
        200 => Ok(r.bytes),
        n if n < 0 => Err(format!("HTTPS · {}", -n)),
        n => Err(format!("HTTP {n}")),
    }
}
