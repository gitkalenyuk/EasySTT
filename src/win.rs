//! OS services used by the desktop shell. The tray uses a registered chord, never a keyboard hook.
// HWND is an opaque window ID that USER32 validates, not a dereferenceable memory address.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use crate::{
    Insertion,
    prefs::{Shortcut, atomic_write},
};
use serde::{Deserialize, Serialize};
use std::{
    mem::size_of,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::Cryptography::*,
    System::{DataExchange::*, Memory::*, Registry::*, SystemInformation::GetLocalTime},
    UI::{
        Controls::{EM_GETPASSWORDCHAR, EM_REPLACESEL},
        Input::KeyboardAndMouse::*,
        Shell::ShellExecuteW,
        WindowsAndMessaging::*,
    },
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub const HOTKEY: i32 = 1744;
pub const CANCEL: i32 = 1745;
pub fn foreground() -> HWND {
    unsafe { GetForegroundWindow() }
}
pub fn key_down(key: u32) -> bool {
    // SAFETY: query just the high bit for a known virtual key.
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}
pub fn modifiers() -> u32 {
    let mut m = 0;
    for (key, mask) in [
        (VK_CONTROL, 2),
        (VK_MENU, 1),
        (VK_SHIFT, 4),
        (VK_LWIN, 8),
        (VK_RWIN, 8),
    ] {
        if key_down(key as u32) {
            m |= mask;
        }
    }
    m
}
pub fn held(hotkey: Shortcut) -> bool {
    key_down(hotkey.key) && (modifiers() & hotkey.modifiers) == hotkey.modifiers
}
pub fn bind(hwnd: HWND, chord: Option<Shortcut>) -> bool {
    // SAFETY: only called on the thread that owns the window. MOD_NOREPEAT
    // prevents auto-repeat from toggling a recording on and off.
    unsafe {
        UnregisterHotKey(hwnd, HOTKEY);
        chord.is_none_or(|k| {
            k.valid() && RegisterHotKey(hwnd, HOTKEY, k.modifiers | MOD_NOREPEAT, k.key) != 0
        })
    }
}
pub fn cancel_binding(hwnd: HWND, enable: bool) {
    unsafe {
        if enable {
            RegisterHotKey(hwnd, CANCEL, MOD_NOREPEAT, VK_ESCAPE.into());
        } else {
            UnregisterHotKey(hwnd, CANCEL);
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Destination {
    pub window: HWND,
    focus: HWND,
    thread: u32,
    edit: bool,
}
impl Destination {
    pub fn now() -> Option<Self> {
        // SAFETY: Windows fills the local, size-tagged structure; no application memory is read.
        unsafe {
            let window = GetForegroundWindow();
            if window.is_null() {
                return None;
            }
            let thread = GetWindowThreadProcessId(window, null_mut());
            if thread == 0 {
                return None;
            }
            let mut details = GUITHREADINFO {
                cbSize: size_of::<GUITHREADINFO>() as u32,
                ..Default::default()
            };
            if GetGUIThreadInfo(thread, &mut details) == 0 || details.hwndFocus.is_null() {
                return None;
            }
            let focus = details.hwndFocus;
            let mut buf = [0u16; 96];
            let n = GetClassNameW(focus, buf.as_mut_ptr(), buf.len() as i32);
            let name = String::from_utf16_lossy(&buf[..n.max(0) as usize]).to_ascii_lowercase();
            let edit = name == "edit" || name.starts_with("richedit");
            if edit && GetWindowLongW(focus, GWL_STYLE) & (ES_PASSWORD | ES_READONLY) != 0 {
                return None;
            }
            Some(Self {
                window,
                focus,
                thread,
                edit,
            })
        }
    }
    pub fn type_text(self, text: &str) -> bool {
        encode_batches(text, |events| {
            if Self::now() != Some(self) || modifiers() != 0 {
                return false;
            }
            // SAFETY: contiguous INPUTs, no shortcut or Enter key is synthesized.
            unsafe {
                SendInput(
                    events.len() as u32,
                    events.as_ptr(),
                    size_of::<INPUT>() as i32,
                ) == events.len() as u32
            }
        })
    }
    // Send only printable text to the original focus. Never release the
    // user's shortcut, synthesize Backspace, activate a window or paste.
    pub fn type_live(self, text: &str, allowed: u32) -> Insertion {
        if Self::now() != Some(self) || text.is_empty() || text.chars().any(char::is_control) {
            return Insertion::Failed;
        }
        let mods = modifiers();
        if mods & !allowed != 0 {
            return Insertion::Deferred;
        }
        if mods == 0 && !self.edit {
            return if self.type_text(text) {
                Insertion::Sent
            } else {
                Insertion::Failed
            };
        }
        if unsafe { IsWindowUnicode(self.focus) } == 0 {
            return if mods != 0 {
                Insertion::Deferred
            } else if self.type_text(text) {
                Insertion::Sent
            } else {
                Insertion::Failed
            };
        }
        if self.edit {
            // EM_REPLACESEL is synchronous, undoable and independent of Ctrl
            // and Shift. Never read or replace the surrounding field value.
            if self.message(EM_GETPASSWORDCHAR, 0, 0) != Some(0)
                || Self::now() != Some(self)
                || modifiers() & !allowed != 0
            {
                return Insertion::Failed;
            }
            let utf16 = wide(text);
            return if self
                .message(EM_REPLACESEL, 1, utf16.as_ptr() as LPARAM)
                .is_some()
            {
                Insertion::Sent
            } else {
                Insertion::Failed
            };
        }
        // Blink discards ASCII (including spaces) with Ctrl alone. Deliver
        // Unicode as AltGr text, keeping the real shortcut down throughout.
        if mods & 2 != 0 && mods & 1 == 0 && self.chromium() {
            let sent = encode_batches(text, |keys| {
                if Self::now() != Some(self) || modifiers() != mods {
                    return false;
                }
                send_altgr(keys)
            });
            return if sent {
                Insertion::Sent
            } else {
                Insertion::Failed
            };
        }
        // Custom Unicode controls receive already translated characters.
        // Avoid key events that might be interpreted as application commands.
        for ch in text.chars() {
            if Self::now() != Some(self) || modifiers() & !allowed != 0 {
                return Insertion::Failed;
            }
            for &unit in ch.encode_utf16(&mut [0; 2]).iter() {
                if self.message(WM_CHAR, unit as WPARAM, 1).is_none() {
                    return Insertion::Failed;
                }
            }
        }
        Insertion::Sent
    }

    fn chromium(self) -> bool {
        let mut class = [0; 96];
        let n = unsafe { GetClassNameW(self.window, class.as_mut_ptr(), class.len() as i32) };
        String::from_utf16_lossy(&class[..n.max(0) as usize]).starts_with("Chrome_WidgetWin_")
    }

    fn message(self, id: u32, w: WPARAM, l: LPARAM) -> Option<usize> {
        let mut result = 0;
        let sent = unsafe {
            SendMessageTimeoutW(
                self.focus,
                id,
                w,
                l,
                SMTO_BLOCK | SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
                150,
                &mut result,
            )
        };
        (sent != 0).then_some(result)
    }
}
fn send_altgr(keys: &[INPUT]) -> bool {
    let right_alt = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_RMENU,
                dwFlags: KEYEVENTF_EXTENDEDKEY | flags,
                ..Default::default()
            },
        },
    };
    let mut batch = Vec::with_capacity(keys.len() + 2);
    batch.push(right_alt(0));
    batch.extend_from_slice(keys);
    batch.push(right_alt(KEYEVENTF_KEYUP));
    // SendInput serializes the whole array without interleaving user input.
    // On a partial write, balance only our injected Alt key and stop.
    unsafe {
        let n = SendInput(
            batch.len() as u32,
            batch.as_ptr(),
            size_of::<INPUT>() as i32,
        );
        if n == batch.len() as u32 {
            return true;
        }
        if n != 0 {
            SendInput(1, &right_alt(KEYEVENTF_KEYUP), size_of::<INPUT>() as i32);
        }
    }
    false
}
fn encode_batches(text: &str, mut send: impl FnMut(&[INPUT]) -> bool) -> bool {
    let units: Vec<_> = text
        .chars()
        .filter(|&ch| !ch.is_control() || ch == '\n')
        .collect::<String>()
        .encode_utf16()
        .collect();
    if units.is_empty() {
        return false;
    }
    let mut i = 0;
    while i < units.len() {
        let mut end = (i + 128).min(units.len());
        if end < units.len() && (0xd800..=0xdbff).contains(&units[end - 1]) {
            end -= 1
        }
        let mut events = Vec::with_capacity((end - i) * 2);
        for &unit in &units[i..end] {
            for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
                events.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: 0,
                            wScan: unit,
                            dwFlags: flags,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                })
            }
        }
        if !send(&events) {
            return false;
        }
        i = end;
    }
    true
}
pub fn copy(hwnd: HWND, text: &str) -> bool {
    let data = wide(text);
    let bytes = data.len() * 2;
    // SAFETY: use a movable HGLOBAL, unlock before transfer, and free it only if
    // the clipboard has not taken ownership.
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if mem.is_null() {
            return false;
        }
        let dst = GlobalLock(mem);
        if dst.is_null() {
            GlobalFree(mem);
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), dst.cast(), data.len());
        GlobalUnlock(mem);
        let mut ok = false;
        for _ in 0..4 {
            if OpenClipboard(hwnd) != 0 {
                ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null(); // CF_UNICODETEXT
                CloseClipboard();
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        if !ok {
            GlobalFree(mem);
        }
        ok
    }
}
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn starts_with_windows() -> bool {
    let mut len = 0u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide("EasySTT").as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut len,
        ) == 0
    }
}
pub fn autostart(enabled: bool) -> bool {
    let k = wide(RUN);
    let name = wide("EasySTT");
    // Only the explicit setting changes the single per-user Run value.
    unsafe {
        if enabled {
            let Ok(path) = std::env::current_exe() else {
                return false;
            };
            let cmd = wide(&format!("\"{}\"", path.display()));
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                k.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            ) == 0
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), name.as_ptr()) == 0
        }
    }
}
pub fn dark_mode() -> bool {
    let mut d = 1u32;
    let mut len = 4u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut d).cast(),
            &mut len,
        );
    }
    d == 0
}
pub fn url(target: &'static str) {
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(target).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}
pub fn now() -> String {
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    format!(
        "{:02}.{:02}.{}   {:02}:{:02}",
        t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute
    )
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub at: String,
    pub code: String,
    pub text: String,
}
fn dpapi(mut data: Vec<u8>, encode: bool) -> std::io::Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data
            .len()
            .try_into()
            .map_err(|_| std::io::ErrorKind::InvalidData)?,
        pbData: data.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI allocates the result with LocalAlloc, copied before LocalFree.
    unsafe {
        let ok = if encode {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 || out.pbData.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(bytes)
    }
}
pub fn save_history(dir: &Path, entries: &[Entry]) -> std::io::Result<()> {
    let file = dir.join("history.dat");
    if entries.is_empty() {
        match std::fs::remove_file(file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    } else {
        let encrypted = dpapi(serde_json::to_vec(entries)?, true)?;
        atomic_write(&file, &encrypted)
    }
}
pub fn load_history(dir: &Path) -> std::io::Result<Vec<Entry>> {
    let path = dir.join("history.dat");
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    if path.metadata()?.len() > 16 * 1024 * 1024 {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let decrypted = dpapi(std::fs::read(path)?, false)?;
    Ok(serde_json::from_slice(&decrypted)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_input_is_text_only_and_keeps_pairs_across_chunks() {
        let phrase = format!("{}💬 Привіт, світе!\nЇї, Ёж, 世界", "W".repeat(127));
        let mut captured = String::new();
        assert!(encode_batches(&phrase, |batch| {
            let mut units = Vec::new();
            for pair in batch.as_chunks::<2>().0 {
                assert!(pair.iter().all(|i| i.r#type == INPUT_KEYBOARD));
                // The code above initializes the union as KEYBDINPUT.
                let [down, up] = pair.map(|i| unsafe { i.Anonymous.ki });
                assert_eq!((down.wVk, up.wVk), (0, 0));
                assert_eq!(down.dwFlags, KEYEVENTF_UNICODE);
                assert_eq!(up.dwFlags, KEYEVENTF_KEYUP | KEYEVENTF_UNICODE);
                assert_eq!(down.wScan, up.wScan);
                units.push(down.wScan);
            }
            captured.push_str(&String::from_utf16(&units).unwrap());
            true
        }));
        assert_eq!(captured, phrase);
    }
    #[test]
    fn interrupted_destination_stops_following_batches() {
        let mut calls = 0;
        assert!(!encode_batches(&"x".repeat(600), |_| {
            calls += 1;
            calls < 2
        }));
        assert_eq!(calls, 2);
        assert!(!encode_batches("\0\t\r", |_| panic!("control character")));
    }
    #[test]
    fn local_history_round_trip_and_clear() {
        let dir = std::env::temp_dir().join(format!("EasySTT-history-{}", std::process::id()));
        let data = vec![Entry {
            at: now(),
            code: "uk".into(),
            text: "Історія диктування".into(),
        }];
        save_history(&dir, &data).unwrap();
        let blob = std::fs::read(dir.join("history.dat")).unwrap();
        assert!(!String::from_utf8_lossy(&blob).contains("Історія"));
        assert_eq!(load_history(&dir).unwrap(), data);
        save_history(&dir, &[]).unwrap();
        assert!(!dir.join("history.dat").exists());
        let _ = std::fs::remove_dir(dir);
    }
}
