//! Windows' TLS and proxy stack with the system certificate store. The host, revision,
//! names, sizes and digests are part of the executable. No user data is sent.
use crate::{
    catalog::{self, Asset},
    prefs::atomic_write,
};
use std::{
    ffi::c_void,
    path::Path,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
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
fn fetch(asset: &Asset, stop: &AtomicBool, mut read: impl FnMut(u64)) -> Result<Vec<u8>, String> {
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
/// Returns false when canceled. Existing good files survive errors or cancellation.
pub fn install(
    dir: &Path,
    files: Vec<&'static Asset>,
    stop: &AtomicBool,
    mut progress: impl FnMut(u64, u64, &str),
) -> Result<bool, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let total = catalog::total(&files);
    let mut done = 0;
    for asset in files {
        if stop.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let target = dir.join(&asset.name);
        progress(done, total, &asset.name);
        let valid =
            asset.present(dir) && std::fs::read(&target).is_ok_and(|bytes| asset.validate(&bytes));
        if !valid {
            let result = fetch(asset, stop, |n| progress(done + n, total, &asset.name));
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let data = result.map_err(|e| format!("{} · {e}", asset.name))?;
            if !asset.validate(&data) {
                return Err(format!("SHA-256 · {}", asset.name));
            }
            atomic_write(&target, &data).map_err(|e| e.to_string())?;
        }
        done += asset.bytes;
        progress(done, total, &asset.name);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn scratch(name: &str) -> std::path::PathBuf {
        let path =
            Path::new("target/checks/downloads").join(format!("{name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }
    #[test]
    fn cancellation_keeps_existing_files_and_never_opens_a_connection() {
        let dir = scratch("cancel");
        let before = b"partial, preserve until a checked replacement exists";
        let file = catalog::find(catalog::VAD).unwrap();
        fs::write(dir.join(&file.name), before).unwrap();
        let stop = AtomicBool::new(true);
        assert!(
            !install(&dir, vec![file], &stop, |_, _, _| panic!(
                "canceled before progress"
            ))
            .unwrap()
        );
        assert_eq!(fs::read(dir.join(&file.name)).unwrap(), before);
    }
    #[test]
    fn same_length_invalid_file_is_rejected_before_decompression() {
        let dir = scratch("corrupt");
        let file = catalog::find(catalog::PARA).unwrap();
        fs::write(dir.join(&file.name), vec![0x11; file.bytes as usize]).unwrap();
        assert!(file.present(&dir));
        assert!(file.read(&dir).unwrap_err().contains("SHA-256"));
    }
    #[test]
    #[ignore = "Run tools/test-models.ps1 first"]
    fn up_to_date_models_are_verified_offline_without_writes() {
        let files = catalog::required(&[catalog::TRIO.to_string()], true, true);
        let dir = Path::new("target/checks/models");
        let stamps = || {
            files
                .iter()
                .map(|f| {
                    let path = dir.join(&f.name);
                    assert!(f.validate(&fs::read(&path).unwrap()));
                    fs::metadata(path).unwrap().modified().unwrap()
                })
                .collect::<Vec<_>>()
        };
        let before = stamps();
        let total = catalog::total(&files);
        let mut last = 0;
        assert!(
            install(
                dir,
                files.clone(),
                &AtomicBool::new(false),
                |now, size, name| {
                    assert_eq!(size, total);
                    assert!(now >= last && now <= total && catalog::find(name).is_some());
                    last = now;
                }
            )
            .unwrap()
        );
        assert_eq!(last, total);
        assert_eq!(before, stamps());
    }
}
