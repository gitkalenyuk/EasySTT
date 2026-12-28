//! Only entered by the guarded GitHub-hosted Windows fixture in windows_input.rs.
use easystt::{
    prefs::{Prefs, Shortcut},
    win::{self, wide},
};
use std::{
    path::Path,
    process::Command,
    ptr::null_mut,
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::*,
        Shell::{NIN_BALLOONUSERCLICK, NIN_SELECT},
        WindowsAndMessaging::*,
    },
};

#[track_caller]
fn until(mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    while !check() {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "Native window timeout"
        );
        sleep(Duration::from_millis(20));
    }
}

fn expect_trigger(window: HWND, id: i32) {
    let mut msg = MSG::default();
    until(|| unsafe { PeekMessageW(&mut msg, window, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) != 0 });
    assert_eq!(msg.wParam as i32, id);
}

fn shortcuts() {
    unsafe {
        // The helper receives only its own WM_HOTKEY messages. Synthetic
        // down/up events never move the cursor on this disposable machine.
        let window = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            null_mut(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null_mut(),
        );
        assert!(!window.is_null());
        assert!(win::bind(
            window,
            Some(Shortcut {
                modifiers: 0,
                key: 75
            })
        ));
        for (vk, down, up, data) in [
            (5, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
            (6, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
            (4, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        ] {
            let mouse = Shortcut {
                key: vk,
                modifiers: 0,
            };
            assert!(win::bind_secondary(window, Some(mouse)));
            mouse_event(down, 0, 0, data, 0);
            expect_trigger(window, win::SECONDARY);
            assert!(win::held(mouse));
            mouse_event(up, 0, 0, data, 0);
            until(|| !win::held(mouse));
            keybd_event(75, 0, 0, 0);
            keybd_event(75, 0, KEYEVENTF_KEYUP, 0);
            expect_trigger(window, win::HOTKEY);
            println!("Mouse VK {vk} and keyboard K worked concurrently");
        }
        assert!(win::bind_secondary(window, None));
        assert!(win::bind(window, None));
        DestroyWindow(window);
    }
}

fn tray() {
    let root = Path::new("target/checks/desktop-profile");
    assert!(!root.exists());
    std::fs::create_dir_all(root).unwrap();
    let prefs = Prefs {
        setup: true,
        start_hidden: false,
        ..Prefs::default()
    };
    std::fs::write(
        root.join("settings.json"),
        serde_json::to_vec(&prefs).unwrap(),
    )
    .unwrap();
    let exe = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("EasySTT.exe");
    let mut child = Command::new(exe).spawn().unwrap();
    unsafe {
        let mut hwnd = null_mut();
        until(|| {
            hwnd = FindWindowW(wide("EasySTT.Desktop.1").as_ptr(), null_mut());
            !hwnd.is_null() && IsWindowVisible(hwnd) != 0
        });
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        assert_eq!(pid, child.id());
        let shown = || IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0;
        let send = |msg, wp, lp| {
            assert_ne!(
                SendMessageTimeoutW(hwnd, msg, wp, lp, SMTO_ABORTIFHUNG, 5000, null_mut()),
                0
            );
        };
        let click = |x: usize, y: usize| {
            let dpi = GetDpiForWindow(hwnd) as usize;
            assert_ne!(
                PostMessageW(
                    hwnd,
                    WM_LBUTTONUP,
                    0,
                    ((x * dpi / 96) | ((y * dpi / 96) << 16)) as isize
                ),
                0
            );
        };
        // Choose a side button through the real settings UI. No models
        // are installed here, so no microphone or capture session can start.
        click(85, 201);
        sleep(Duration::from_millis(300));
        click(727, 165);
        sleep(Duration::from_millis(200));
        assert_ne!(PostMessageW(hwnd, WM_XBUTTONUP, 1 << 16, 0), 0);
        until(|| {
            Prefs::read(root).secondary
                == Some(Shortcut {
                    key: 5,
                    modifiers: 0,
                })
        });
        assert_eq!(Prefs::read(root).shortcut, Shortcut::default());
        println!(
            "Side button captured in the real settings window with keyboard binding preserved"
        );
        let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        let notifications = [
            WM_LBUTTONUP,
            NIN_SELECT,
            NIN_SELECT | 1,
            NIN_BALLOONUSERCLICK,
            WM_LBUTTONUP,
        ];
        for (i, event) in notifications.into_iter().enumerate() {
            if i == 1 {
                ShowWindowAsync(hwnd, SW_MINIMIZE);
            } else {
                assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
            }
            until(|| !shown());
            if i == 2 {
                send(taskbar, 0, 0);
            }
            sleep(Duration::from_millis(300));
            // Synchronous shell callback while the main loop is idle. No
            // second click, mouse movement, or extra message should be needed.
            let packed = if i == 0 { event } else { event | (1 << 16) };
            send(WM_APP + 10, 1, packed as isize);
            until(shown);
            println!("Tray callback {i} restored the window on the first attempt");
        }
        send(WM_ENDSESSION, 1, 0);
    }
    until(|| child.try_wait().unwrap().is_some());
}

pub(super) fn check() {
    shortcuts();
    tray();
}
