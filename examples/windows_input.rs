//! Manual GitHub Actions acceptance check. Never touch a local desktop.
//! Two processes exercise the same Windows input API as the released app.
#[cfg(windows)]
#[path = "windows_input/shell.rs"]
mod shell;

#[cfg(windows)]
fn main() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    assert_eq!(
        std::env::var("EASYSTT_RUNNER").as_deref(),
        Ok("github-hosted")
    );
    assert_eq!(std::env::var("RUNNER_OS").as_deref(), Ok("Windows"));
    fixture::run();
}
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod fixture {
    use easystt::{
        Insertion,
        prefs::Shortcut,
        win::{self, Destination, wide},
    };
    use std::{
        process::Command,
        ptr::null_mut,
        thread::sleep,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::{
        Foundation::HWND,
        System::DataExchange::GetClipboardSequenceNumber,
        UI::{Controls::EM_SETSEL, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    };
    const MARK: &str = "EasySTT input fixture";
    const FIRST: &str = "Слово Test,";
    const SECOND: &str = " за словом 123 🚀";
    const SENTENCE: &str = "Слово Test, за словом 123 🚀!";
    fn pause() {
        sleep(Duration::from_millis(25))
    }

    fn value(window: HWND) -> String {
        let mut buf = [0u16; 300];
        let n = unsafe { GetWindowTextW(window, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n as usize])
    }

    #[track_caller]
    fn wait_for(mut check: impl FnMut() -> bool) {
        let begin = Instant::now();
        while !check() {
            assert!(
                begin.elapsed().as_secs() < 15,
                "Timed out waiting for fixture. Foreground title {:?}, mods {}",
                value(win::foreground()),
                win::modifiers()
            );
            pause();
        }
    }

    struct Held;
    impl Drop for Held {
        fn drop(&mut self) {
            unsafe {
                for key in [VK_SPACE, VK_SHIFT, VK_CONTROL] {
                    keybd_event(key as u8, 0, KEYEVENTF_KEYUP, 0);
                }
                UnregisterHotKey(null_mut(), win::HOTKEY);
            }
        }
    }
    fn type_into(window: HWND, browser: bool) {
        let dest = Destination::now().expect("No input focus");
        assert_eq!(dest.window, window);
        let clipboard = unsafe { GetClipboardSequenceNumber() };
        let shortcut = Shortcut::default();
        assert_eq!(win::modifiers(), 0);
        assert!(win::bind(null_mut(), Some(shortcut)));
        let keys = Held;
        unsafe {
            for key in [VK_CONTROL, VK_SHIFT, VK_SPACE] {
                keybd_event(key as u8, 0, 0, 0);
            }
        }
        wait_for(|| win::held(shortcut));
        // A registered hotkey is asynchronous. Let the receiver consume
        // its WM_HOTKEY before sending a phrase, just as the real app does.
        let mut hotkey = MSG::default();
        wait_for(|| unsafe {
            PeekMessageW(&mut hotkey, null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE) != 0
        });
        assert_eq!(hotkey.wParam as i32, win::HOTKEY);
        sleep(Duration::from_millis(900));
        assert_eq!(Destination::now(), Some(dest));
        println!("Shortcut down, browser={browser}");
        for (i, part) in [FIRST, SECOND].into_iter().enumerate() {
            let inserted = dest.type_live(part, shortcut.modifiers);
            if inserted != Insertion::Sent {
                let error = unsafe { windows_sys::Win32::Foundation::GetLastError() };
                eprintln!(
                    "Windows error {error}, focus unchanged={}, mods={}",
                    Some(dest) == Destination::now(),
                    win::modifiers()
                );
            }
            assert_eq!(inserted, Insertion::Sent);
            if browser {
                wait_for(|| value(window).contains(&format!("{MARK} {}", i + 1)));
            }
            sleep(Duration::from_millis(350));
            assert!(win::held(shortcut));
            assert_eq!(win::modifiers(), shortcut.modifiers);
            assert_eq!(Destination::now(), Some(dest));
            println!("Fragment {} sent with Ctrl+Shift+Space still held", i + 1);
        }
        drop(keys);
        wait_for(|| win::modifiers() == 0);
        assert_eq!(dest.type_live("!", 0), Insertion::Sent);
        if browser {
            wait_for(|| value(window).contains(&format!("{MARK} 3")));
        }
        assert_eq!(unsafe { GetClipboardSequenceNumber() }, clipboard);
        assert_eq!(Destination::now(), Some(dest));
    }

    fn standard_edit() {
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                wide("До.  Після.").as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE | ES_MULTILINE as u32,
                0,
                0,
                600,
                240,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            assert!(!hwnd.is_null());
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            SendMessageW(hwnd, EM_SETSEL, 4, 4);
            let mut child = Command::new(std::env::current_exe().unwrap())
                .arg((hwnd as usize).to_string())
                .spawn()
                .unwrap();
            let mut seen = [false; 2];
            loop {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let s = value(hwnd);
                if win::held(Shortcut::default()) {
                    seen[0] |= s == format!("До. {FIRST} Після.");
                    seen[1] |= s == format!("До. {FIRST}{SECOND} Після.");
                }
                if let Some(status) = child.try_wait().unwrap() {
                    assert!(status.success());
                    break;
                }
                MsgWaitForMultipleObjectsEx(
                    0,
                    std::ptr::null(),
                    25,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
            }
            assert_eq!(seen, [true; 2]);
            assert_eq!(value(hwnd), format!("До. {SENTENCE} Після."));
            SetWindowLongW(
                hwnd,
                GWL_STYLE,
                GetWindowLongW(hwnd, GWL_STYLE) | ES_PASSWORD,
            );
            assert!(Destination::now().is_none());
            DestroyWindow(hwnd);
            println!(
                "External Windows Edit passed. Surrounding text preserved, password rejected."
            );
        }
    }

    fn browser() {
        let dir = std::env::temp_dir().join("easystt-windows-fixture");
        std::fs::create_dir_all(&dir).unwrap();
        let html = dir.join("input.html");
        std::fs::write(
            &html,
            format!(
                r#"<!doctype html><meta charset="utf-8">
            <title>Waiting for fixture</title><textarea autofocus></textarea>
            <script>const box = document.querySelector("textarea");
            const update=() => document.title = "{MARK} " +
              ["", "{FIRST}", "{FIRST}{SECOND}", "{SENTENCE}"].indexOf(box.value) +
              " active=" + (document.hasFocus() && document.activeElement===box) + " text=" + box.value;
            box.focus(); box.oninput = box.onfocus = box.onblur = window.onblur = window.onfocus = update;
            setInterval(update, 150); update();</script>"#
            ),
        )
        .unwrap();
        let exe = std::path::Path::new(r"C:\Program Files\Google\Chrome\Application\chrome.exe");
        let mut child = Command::new(exe)
            .arg(format!("--user-data-dir={}", dir.join("profile").display()))
            .args([
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-background-networking",
                "--disable-search-engine-choice-screen",
            ])
            .arg(format!(
                "file:///{}",
                html.display().to_string().replace('\\', "/")
            ))
            .spawn()
            .unwrap();
        wait_for(|| value(win::foreground()).contains(&format!("{MARK} 0 active=true")));
        sleep(Duration::from_millis(500));
        let window = win::foreground();
        assert!(value(window).contains(&format!("{MARK} 0 active=true")));
        println!("Local Chrome textarea is focused");
        type_into(window, true);
        unsafe {
            PostMessageW(window, WM_CLOSE, 0, 0);
        }
        let started = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if started.elapsed().as_secs() >= 5 {
                let _ = child.kill();
                break;
            }
            pause();
        }
        println!("Chrome textarea passed. Both updates arrived before release.");
    }

    pub fn run() {
        match std::env::args().nth(1).as_deref() {
            Some("chrome") => browser(),
            Some(hwnd) => type_into(hwnd.parse::<usize>().unwrap() as HWND, false),
            None => {
                super::shell::check();
                standard_edit();
                let browser_ok = Command::new(std::env::current_exe().unwrap())
                    .arg("chrome")
                    .status()
                    .unwrap()
                    .success();
                assert!(browser_ok, "Browser field failed");
            }
        }
    }
}
