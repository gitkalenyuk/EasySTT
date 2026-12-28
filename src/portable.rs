//! OS services for the macOS and Linux hosts. Text delivery and model downloads
//! have separate paths. The clipboard is touched only by an explicit copy action.
use crate::prefs::{Shortcut, atomic_write};
use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, OsRng, rand_core::RngCore},
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::{CString, c_char, c_int, c_void},
    fs, io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};
unsafe extern "C" {
    fn et_foreground() -> usize;
    fn et_destination() -> u64;
    fn et_type(destination: u64, text: *const c_char, allowed: c_int) -> c_int;
    fn et_copy(text: *const c_char) -> c_int;
    fn et_key(key: c_int) -> c_int;
    fn et_mods() -> c_int;
    fn et_held(mods: c_int, key: c_int) -> c_int;
    fn et_bind(mods: c_int, key: c_int) -> c_int;
    fn et_bind_escape(enable: c_int);
    fn et_startup(change: c_int) -> c_int;
    fn et_dark() -> c_int;
    fn et_open(target: *const c_char);
    fn et_history_key(key: *mut u8, create: c_int) -> c_int;
    fn et_mic_permission() -> c_int;
    fn et_access();
}
pub const HOTKEY: i32 = 1;
pub const CANCEL: i32 = 2;
pub fn data_dir() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("HOME")?;
    #[cfg(target_os = "macos")]
    let path = home.join("Library/Application Support/EasySTT");
    #[cfg(target_os = "linux")]
    let path = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"))
        .join("easystt");
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&path)
        .map_err(|e| e.to_string())?;
    Ok(path)
}
pub fn cstr(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}
pub fn foreground() -> *mut c_void {
    unsafe { et_foreground() as *mut c_void }
}
pub fn key_down(key: u32) -> bool {
    unsafe { et_key(key as i32) != 0 }
}
pub fn modifiers() -> u32 {
    unsafe { et_mods() as u32 }
}
pub fn held(key: Shortcut) -> bool {
    unsafe { et_held(key.modifiers as i32, key.key as i32) != 0 }
}
pub fn bind(_: *mut c_void, chord: Option<Shortcut>) -> bool {
    if chord.is_some_and(|k| !k.valid()) {
        return false;
    }
    let (m, k) = chord.map_or((0, 0), |k| (k.modifiers, k.key));
    unsafe { et_bind(m as i32, k as i32) != 0 }
}
pub fn cancel_binding(_: *mut c_void, on: bool) {
    unsafe { et_bind_escape(on.into()) }
}
pub fn microphone_access() -> bool {
    unsafe { et_mic_permission() != 0 }
}
pub fn input_access() {
    unsafe { et_access() }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Destination(u64);
impl Destination {
    pub fn now() -> Option<Self> {
        let id = unsafe { et_destination() };
        (id != 0).then_some(Self(id))
    }
    pub fn type_text(self, text: &str) -> bool {
        if modifiers() != 0 || Some(self) != Self::now() {
            return false;
        }
        let clean: String = text
            .chars()
            .filter(|&ch| !ch.is_control() || ch == '\n')
            .collect();
        !clean.is_empty() && unsafe { et_type(self.0, cstr(&clean).as_ptr(), 0) == 1 }
    }
    pub fn type_live(self, text: &str, allowed: u32) -> crate::Insertion {
        use crate::Insertion;
        if text.is_empty() || text.chars().any(char::is_control) || Some(self) != Self::now() {
            return Insertion::Failed;
        }
        match unsafe { et_type(self.0, cstr(text).as_ptr(), allowed as c_int) } {
            1 => Insertion::Sent,
            -1 => Insertion::Deferred,
            _ => Insertion::Failed,
        }
    }
}
pub fn copy(_: *mut c_void, text: &str) -> bool {
    unsafe { et_copy(cstr(text).as_ptr()) != 0 }
}
pub fn dark_mode() -> bool {
    unsafe { et_dark() != 0 }
}
pub fn starts_with_windows() -> bool {
    unsafe { et_startup(-1) > 0 }
}
pub fn autostart(enabled: bool) -> bool {
    unsafe { et_startup(enabled.into()) > 0 }
}
pub fn url(target: &'static str) {
    unsafe { et_open(cstr(target).as_ptr()) }
}
pub fn now() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed::<libc::tm>();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return String::new();
        }
        format!(
            "{:02}.{:02}.{}   {:02}:{:02}",
            tm.tm_mday,
            tm.tm_mon + 1,
            tm.tm_year + 1900,
            tm.tm_hour,
            tm.tm_min
        )
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub at: String,
    pub code: String,
    pub text: String,
}
const MAGIC: &[u8; 4] = b"EST1";
fn history_cipher(create: bool) -> io::Result<Aes256Gcm> {
    let mut key = [0u8; 32];
    if unsafe { et_history_key(key.as_mut_ptr(), create.into()) } != 1 {
        return Err(io::Error::other("System keyring unavailable"));
    }
    let cipher = Aes256Gcm::new((&key).into());
    key.fill(0);
    Ok(cipher)
}
pub fn check_keyring(dir: &Path) -> bool {
    // Never replace a missing key while a previous encrypted history exists.
    match dir.join("history.dat").try_exists() {
        Ok(existing) => history_cipher(!existing).is_ok(),
        Err(_) => false,
    }
}
fn seal(cipher: &Aes256Gcm, entries: &[Entry]) -> io::Result<Vec<u8>> {
    let mut nonce = [0u8; 12];
    OsRng
        .try_fill_bytes(&mut nonce)
        .map_err(|_| io::Error::other("Random source unavailable"))?;
    let body = serde_json::to_vec(entries)?;
    let sealed = cipher
        .encrypt(Nonce::from_slice(&nonce), body.as_ref())
        .map_err(|_| io::Error::other("History encryption failed"))?;
    Ok([MAGIC.as_slice(), &nonce, &sealed].concat())
}
fn unseal(cipher: &Aes256Gcm, bytes: &[u8]) -> io::Result<Vec<Entry>> {
    if !bytes.starts_with(MAGIC) || bytes.len() < 32 {
        return Err(io::Error::other("Invalid history file"));
    }
    let plain = cipher
        .decrypt(Nonce::from_slice(&bytes[4..16]), &bytes[16..])
        .map_err(|_| io::Error::other("Cannot open local history"))?;
    Ok(serde_json::from_slice(&plain)?)
}
pub fn save_history(dir: &Path, entries: &[Entry]) -> io::Result<()> {
    let path = dir.join("history.dat");
    if entries.is_empty() {
        return match fs::remove_file(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r,
        };
    }
    atomic_write(
        &path,
        &seal(&history_cipher(!path.try_exists()?)?, entries)?,
    )
}
pub fn load_history(dir: &Path) -> io::Result<Vec<Entry>> {
    let path = dir.join("history.dat");
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    unseal(&history_cipher(false)?, &fs::read(path)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_history_round_trips_without_system_keyring() {
        let c = Aes256Gcm::new(&[21u8; 32].into());
        let rows = vec![Entry {
            at: "11:07".into(),
            code: "uk".into(),
            text: "Історія тесту".into(),
        }];
        let bytes = seal(&c, &rows).unwrap();
        assert_ne!(bytes, seal(&c, &rows).unwrap());
        assert_eq!(unseal(&c, &bytes).unwrap(), rows);
        assert!(unseal(&c, &bytes[..8]).is_err());
    }
}
