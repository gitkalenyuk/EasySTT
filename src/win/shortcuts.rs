//! Independent keyboard and optional mouse/keyboard bindings for Windows.
//! Ordinary shortcuts use RegisterHotKey. There is no keyboard hook.
use super::*;
use std::{
    cell::{Cell, RefCell},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows_sys::Win32::System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId};

#[derive(Clone, Copy)]
struct Watch {
    key: Shortcut,
    since: Option<Instant>,
    fired: bool,
}
thread_local! {
    static PRIMARY_WATCH: Cell<Option<Watch>> = const { Cell::new(None) };
    static SECONDARY_WATCH: Cell<Option<Watch>> = const { Cell::new(None) };
    static POINTER: RefCell<Option<MouseListener>> = const { RefCell::new(None) };
    // Only the dedicated mouse thread reads this slot.
    static SELECTED: Cell<Option<(HWND, Shortcut)>> = const { Cell::new(None) };
}
static POINTER_DOWN: AtomicBool = AtomicBool::new(false);

fn primary_button(key: Shortcut) -> bool {
    matches!(key.key, 1 | 2) && key.modifiers == 0
}
pub fn held(key: Shortcut) -> bool {
    let down = if key.mouse() && !primary_button(key) {
        POINTER_DOWN.load(Ordering::Acquire)
    } else {
        key_down(key.key)
    };
    down && (modifiers() & key.modifiers) == key.modifiers
}
pub fn bind(hwnd: HWND, chord: Option<Shortcut>) -> bool {
    register(hwnd, HOTKEY, chord)
}
pub fn bind_secondary(hwnd: HWND, chord: Option<Shortcut>) -> bool {
    POINTER.with_borrow_mut(|current| {
        current.take();
    });
    register(hwnd, SECONDARY, chord)
}
fn watch(id: i32) -> &'static std::thread::LocalKey<Cell<Option<Watch>>> {
    if id == HOTKEY {
        &PRIMARY_WATCH
    } else {
        &SECONDARY_WATCH
    }
}
fn register(hwnd: HWND, id: i32, chord: Option<Shortcut>) -> bool {
    unsafe {
        UnregisterHotKey(hwnd, id);
        if watch(id).take().is_some() {
            KillTimer(hwnd, id as usize);
        }
    }
    let Some(key) = chord else { return true };
    if !key.valid() || (key.mouse() && id != SECONDARY) {
        return false;
    }
    // Modifier keys and F12 cannot reliably be registered. Monitor only the
    // explicitly assigned key and retain normal clicks for bare left/right.
    if primary_button(key) || key.modifier_bit() != 0 || key.key == 123 {
        if hwnd.is_null() || unsafe { SetTimer(hwnd, id as usize, 20, None) } == 0 {
            return false;
        }
        watch(id).set(Some(Watch {
            key,
            since: None,
            fired: key_down(key.key),
        }));
        return true;
    }
    if key.mouse() {
        let Some(listener) = MouseListener::start(hwnd, key) else {
            return false;
        };
        POINTER.with_borrow_mut(|current| *current = Some(listener));
        return true;
    }
    unsafe { RegisterHotKey(hwnd, id, key.modifiers | MOD_NOREPEAT, key.key) != 0 }
}

pub fn poll_shortcut(hwnd: HWND, id: i32) -> bool {
    let slot = watch(id);
    let Some(mut item) = slot.get() else {
        return false;
    };
    let key = item.key;
    let down = key_down(key.key);
    let matches = down && modifiers() == (key.modifiers | key.modifier_bit());
    let mut activate = false;
    if !down {
        item.since = None;
        item.fired = false;
    } else if !matches || (primary_button(key) && foreground() == hwnd) {
        item.fired = true;
    } else if !item.fired {
        let wait_ms = if primary_button(key) {
            450
        } else if key.modifier_bit() != 0 {
            300
        } else {
            0
        };
        let since = item.since.get_or_insert_with(Instant::now);
        if since.elapsed() >= Duration::from_millis(wait_ms) {
            item.fired = true;
            activate = true;
        }
    }
    slot.set(Some(item));
    activate
}

struct MouseListener {
    id: u32,
    worker: Option<JoinHandle<()>>,
}
impl MouseListener {
    fn start(hwnd: HWND, key: Shortcut) -> Option<Self> {
        if hwnd.is_null() {
            return None;
        }
        let window = hwnd as usize;
        let (ready, rx) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("EasySTT mouse button".into())
            .spawn(move || {
                // Keep the callback separate from painting, menus and inference.
                // No cursor coordinates or input history are collected.
                SELECTED.set(Some((window as HWND, key)));
                unsafe {
                    let mut msg = MSG::default();
                    PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
                    let handle = SetWindowsHookExW(
                        WH_MOUSE_LL,
                        Some(pointer_event),
                        GetModuleHandleW(null()),
                        0,
                    );
                    if handle.is_null() {
                        return;
                    }
                    if ready.send(GetCurrentThreadId()).is_ok() {
                        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                            DispatchMessageW(&msg);
                        }
                    }
                    UnhookWindowsHookEx(handle);
                    POINTER_DOWN.store(false, Ordering::Release);
                }
            })
            .ok()?;
        let id = rx.recv().ok()?;
        Some(Self {
            id,
            worker: Some(worker),
        })
    }
}
impl Drop for MouseListener {
    fn drop(&mut self) {
        if unsafe { PostThreadMessageW(self.id, WM_QUIT, 0, 0) } != 0
            && let Some(worker) = self.worker.take()
        {
            let _ = worker.join();
        }
    }
}

fn button(message: u32, extra: u16) -> Option<(u32, bool)> {
    match message {
        WM_LBUTTONDOWN | WM_LBUTTONUP => Some((1, message == WM_LBUTTONDOWN)),
        WM_RBUTTONDOWN | WM_RBUTTONUP => Some((2, message == WM_RBUTTONDOWN)),
        WM_MBUTTONDOWN | WM_MBUTTONUP => Some((4, message == WM_MBUTTONDOWN)),
        WM_XBUTTONDOWN | WM_XBUTTONUP if matches!(extra, 1 | 2) => {
            Some((4 + u32::from(extra), message == WM_XBUTTONDOWN))
        }
        _ => None,
    }
}
unsafe extern "system" fn pointer_event(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // The listener exists only while a consuming mouse shortcut is enabled.
    // Forward movement, wheel, other buttons and all nonmatching modifiers.
    unsafe {
        if code == HC_ACTION as i32 && lp != 0 {
            let msg = wp as u32;
            let extra = if matches!(msg, WM_XBUTTONDOWN | WM_XBUTTONUP) {
                ((*(lp as *const MSLLHOOKSTRUCT)).mouseData >> 16) as u16
            } else {
                0
            };
            if let Some((vk, down)) = button(msg, extra)
                && let Some((hwnd, selected)) = SELECTED.get()
                && selected.key == vk
            {
                if !down {
                    if POINTER_DOWN.swap(false, Ordering::AcqRel) {
                        return 1;
                    }
                } else if modifiers() == selected.modifiers {
                    if POINTER_DOWN.swap(true, Ordering::AcqRel) {
                        return 1;
                    }
                    if PostMessageW(
                        hwnd,
                        WM_HOTKEY,
                        SECONDARY as WPARAM,
                        ((vk << 16) | selected.modifiers) as LPARAM,
                    ) != 0
                    {
                        return 1;
                    }
                    POINTER_DOWN.store(false, Ordering::Release);
                }
            }
        }
        CallNextHookEx(null_mut(), code, wp, lp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_real_button_edges_match() {
        for (down, up, extra, key) in [
            (WM_XBUTTONDOWN, WM_XBUTTONUP, 1, 5),
            (WM_XBUTTONDOWN, WM_XBUTTONUP, 2, 6),
            (WM_MBUTTONDOWN, WM_MBUTTONUP, 0, 4),
            (WM_LBUTTONDOWN, WM_LBUTTONUP, 0, 1),
            (WM_RBUTTONDOWN, WM_RBUTTONUP, 0, 2),
        ] {
            assert_eq!(button(down, extra), Some((key, true)));
            assert_eq!(button(up, extra), Some((key, false)));
        }
        assert_eq!(button(WM_MOUSEMOVE, 1), None);
        assert_eq!(button(WM_MOUSEWHEEL, 2), None);
        assert_eq!(button(WM_XBUTTONDOWN, 3), None);
    }
}
