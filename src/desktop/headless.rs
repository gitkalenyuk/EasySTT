//! Test-only desktop. No windows, shortcuts, access to the actual desktop, clipboard or microphone.
use super::*;
use easystt::ui::{self, Hit};
use std::cell::{Cell, RefCell};
pub fn dispatch() -> bool {
    false
}
pub fn next() -> Option<Event> {
    None
}
pub struct Windows {
    pub main: HWND,
    pub hits: Vec<Hit>,
    visible: bool,
    shown: usize,
    phases: Vec<Phase>,
}
impl Windows {
    pub fn new() -> Result<Option<Self>, String> {
        Ok(Some(Self {
            main: std::ptr::null_mut(),
            hits: vec![],
            visible: false,
            shown: 0,
            phases: vec![],
        }))
    }
    pub fn visible(&self) -> bool {
        self.visible
    }
    pub fn show(&mut self) {
        self.visible = true;
        self.shown += 1
    }
    pub fn hide(&mut self) {
        self.visible = false
    }
    pub fn can_hide(&self) -> bool {
        true
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|h| h.contains(x as f32, y as f32))
            .map(|h| h.action)
    }
    pub fn draw(&mut self, v: &View) {
        self.hits = ui::render(v, 1.).1;
    }
    pub fn resize(&self, _: u32, _: Option<(i32, i32)>) {}
    pub fn tick_ms(&self, _: u32) {}
    pub fn theme(&self, _: bool) {}
    pub fn tray(&self, _: &str, _: bool) {}
    pub fn balloon(&self, _: &str) {}
    pub fn hide_hud(&self) {}
    pub fn place_hud(&mut self, _: HWND, _: Position, _: bool, ind: Indicator<'_>) {
        self.phases.push(ind.phase)
    }
    pub fn popup(&self, _: &[(&str, bool)], _: Option<Action>) -> Option<usize> {
        None
    }
    pub fn confirm(&self, _: &str) -> bool {
        true
    }
    pub fn scroll_text(&self, _: i16) {}
}
pub mod win {
    use super::*;
    #[cfg(unix)]
    pub use easystt::portable::{CANCEL, Entry, HOTKEY, now};
    #[cfg(windows)]
    pub use easystt::win::SECONDARY;
    #[cfg(windows)]
    pub use easystt::win::{CANCEL, Entry, HOTKEY, load_history, now, save_history};
    #[cfg(unix)]
    thread_local! {static ROWS:RefCell<Vec<Entry>>=const{RefCell::new(Vec::new())};}
    #[cfg(unix)]
    pub fn load_history(_: &std::path::Path) -> std::io::Result<Vec<Entry>> {
        Ok(ROWS.with_borrow(Clone::clone))
    }
    #[cfg(unix)]
    pub fn save_history(_: &std::path::Path, entries: &[Entry]) -> std::io::Result<()> {
        ROWS.with_borrow_mut(|rows| *rows = entries.to_vec());
        Ok(())
    }
    thread_local! {
        pub static TYPED:RefCell<String>=const{RefCell::new(String::new())};
        pub static CLIP:RefCell<String>=RefCell::new("original clipboard".into());
        pub static TARGET:Cell<usize>=const{Cell::new(1)};
        pub static MODS:Cell<u32>=const{Cell::new(0)};
        pub static DOWN:Cell<bool>=const{Cell::new(true)};
        #[cfg(windows)]
        pub static MOUSE_DOWN:Cell<bool>=const{Cell::new(false)};
    }
    #[derive(PartialEq, Eq, Clone, Copy)]
    pub struct Destination(usize);
    impl Destination {
        pub fn now() -> Option<Self> {
            Some(Self(TARGET.get()))
        }
        pub fn type_text(self, text: &str) -> bool {
            if Some(self) != Self::now() || modifiers() != 0 {
                return false;
            }
            TYPED.with_borrow_mut(|s| s.push_str(text));
            true
        }
        pub fn type_live(self, text: &str, allowed: u32) -> Insertion {
            if Some(self) != Self::now() {
                return Insertion::Failed;
            }
            if modifiers() & !allowed != 0 {
                return Insertion::Deferred;
            }
            TYPED.with_borrow_mut(|s| s.push_str(text));
            Insertion::Sent
        }
    }
    pub fn copy(_: HWND, text: &str) -> bool {
        CLIP.with_borrow_mut(|s| *s = text.to_owned());
        true
    }
    pub fn foreground() -> HWND {
        std::ptr::without_provenance_mut(TARGET.get())
    }
    pub fn key_down(_: u32) -> bool {
        false
    }
    pub fn held(_key: Shortcut) -> bool {
        #[cfg(windows)]
        if _key.mouse() {
            return MOUSE_DOWN.get();
        }
        DOWN.get()
    }
    pub fn modifiers() -> u32 {
        MODS.get()
    }
    pub fn dark_mode() -> bool {
        false
    }
    pub fn starts_with_windows() -> bool {
        false
    }
    pub fn bind(_: HWND, k: Option<Shortcut>) -> bool {
        k.is_none_or(|k| k.key != 119)
    }
    #[cfg(windows)]
    pub fn bind_secondary(hwnd: HWND, k: Option<Shortcut>) -> bool {
        bind(hwnd, k)
    }
    pub fn cancel_binding(_: HWND, _: bool) {}
    pub fn autostart(_: bool) -> bool {
        true
    }
    pub fn url(_: &str) {}
}
pub mod record {
    use super::*;
    pub fn devices() -> Vec<String> {
        vec![]
    }
    fn fixture(name: Option<&str>) -> Result<Vec<f32>, String> {
        match name {
            Some("fixture-uk") => Ok(hound::WavReader::open("target/checks/uk.wav")
                .unwrap()
                .samples::<i16>()
                .map(|v| v.unwrap() as f32 / 32768.)
                .collect()),
            Some("no-device") => Err("WASAPI".into()),
            _ => Ok(vec![0.; 16000]),
        }
    }
    fn wait_for_stop(ctl: &Control) {
        let start = Instant::now();
        while !ctl.stop.load(Ordering::Acquire) && start.elapsed() < Duration::from_secs(30) {
            thread::sleep(Duration::from_millis(1))
        }
    }
    pub fn capture(name: Option<&str>, ctl: &Arc<Control>) -> Result<Vec<f32>, String> {
        ctl.live.store(true, Ordering::SeqCst);
        wait_for_stop(ctl);
        if ctl.is_canceled() {
            return Ok(vec![]);
        }
        fixture(name)
    }
    pub fn capture_into(
        name: Option<&str>,
        ctl: &Arc<Control>,
        mut send: impl FnMut(Vec<f32>),
    ) -> Result<(), String> {
        let audio = fixture(name)?;
        ctl.live.store(true, Ordering::SeqCst);
        for part in audio.chunks(1280) {
            if ctl.stop.load(Ordering::Acquire) {
                break;
            }
            send(part.to_vec());
        }
        wait_for_stop(ctl);
        Ok(())
    }
}
fn test_app(name: &str) -> App {
    let dir =
        PathBuf::from("target/checks/desktops").join(format!("{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = App::new(Windows::new().unwrap().unwrap(), dir);
    a.view.prefs = Prefs::default();
    a.view.page = Page::Welcome;
    a
}
fn until(a: &mut App, condition: impl Fn(&App) -> bool) {
    let t = Instant::now();
    while !condition(a) {
        assert!(t.elapsed() < Duration::from_secs(45));
        a.event(Event::Tick);
        thread::sleep(Duration::from_millis(5));
    }
}
fn click(a: &mut App, act: Action) {
    a.paint();
    let h = a
        .windows
        .hits
        .iter()
        .find(|h| h.action == act)
        .unwrap_or_else(|| panic!("missing {act:?}"));
    a.event(Event::Pointer(
        (h.x + h.w / 2.) as i32,
        (h.y + h.h / 2.) as i32,
        true,
    ));
}
#[test]
fn fresh_wizard_language_search_and_persistence() {
    let mut a = test_app("setup");
    a.initialize();
    assert!(a.windows.visible());
    assert!(a.bound.is_none());
    click(&mut a, Action::Locale(Locale::Ru));
    click(&mut a, Action::Next);
    assert_eq!(a.view.page, Page::Models);
    assert_eq!(a.view.pending_bytes, 39_930_618);
    click(&mut a, Action::Language);
    for c in "україн".chars() {
        a.event(Event::Char(c))
    }
    a.event(Event::Key(13));
    assert_eq!(a.view.prefs.language, "uk");
    assert!(!a.view.prefs.auto);
    assert_eq!(a.view.pending_bytes, 36_052_622);
    let restored = Prefs::read(&a.root);
    assert_eq!(restored.locale, Locale::Ru);
    assert!(!restored.auto);
    assert!(!a.root.join("history.dat").exists());
    a.event(Event::Close);
    assert!(a.exit)
}
#[test]
fn shortcut_rollback_pause_and_tray() {
    let mut a = test_app("keys");
    a.view.prefs.setup = true;
    a.view.page = Page::Recording;
    a.rebind();
    let default = Some(Shortcut::default());
    assert_eq!(a.bound, default);
    a.action(Action::Bind);
    assert!(a.bound.is_none());
    a.key(119);
    assert_eq!(a.bound, default);
    a.action(Action::Bind);
    win::MODS.set(3);
    a.key(68);
    assert_eq!(
        a.bound,
        Some(Shortcut {
            key: 68,
            modifiers: 3
        })
    );
    a.action(Action::Pause);
    assert!(a.bound.is_none());
    a.action(Action::Pause);
    assert!(a.bound.is_some());
    a.windows.show();
    a.event(Event::Close);
    assert!(!a.windows.visible());
    assert!(!a.exit);
    a.event(Event::Open);
    assert!(a.windows.visible());
}
#[cfg(windows)]
#[test]
fn keyboard_and_mouse_stay_independent_until_cleared() {
    let mut a = test_app("dual");
    a.view.prefs.setup = true;
    a.windows.show();
    a.navigate(Page::Recording);
    a.rebind();
    click(&mut a, Action::Bind);
    a.key(5);
    let mouse = Some(Shortcut {
        modifiers: 0,
        key: 5,
    });
    assert_eq!(a.bound, Some(Shortcut::default()));
    assert_eq!(a.secondary, mouse);
    assert_eq!(Prefs::read(&a.root).secondary, mouse);
    click(&mut a, Action::Bind);
    a.key(75);
    let keyboard = Some(Shortcut {
        modifiers: 0,
        key: 75,
    });
    assert_eq!(a.bound, keyboard);
    assert_eq!(a.secondary, mouse);
    click(&mut a, Action::BindSecondary);
    a.key(75);
    assert_eq!(a.secondary, mouse);
    assert_eq!(a.bound, keyboard);
    click(&mut a, Action::BindSecondary);
    a.key(119); // simulated conflict
    assert_eq!(a.secondary, mouse);
    assert_eq!(a.bound, keyboard);
    click(&mut a, Action::BindSecondary);
    a.key(27);
    assert_eq!(a.secondary, mouse);
    assert_eq!(a.bound, keyboard);
    a.action(Action::Pause);
    assert!(a.secondary.is_none() && a.bound.is_none());
    a.action(Action::Pause);
    assert_eq!(a.secondary, mouse);
    assert_eq!(a.bound, keyboard);
    click(&mut a, Action::ClearSecondary);
    assert!(a.secondary.is_none() && Prefs::read(&a.root).secondary.is_none());
    assert_eq!(a.bound, keyboard);
}
#[cfg(windows)]
#[test]
fn mouse_hold_tracks_its_own_release_and_modifiers() {
    let mut a = test_app("mouse-hold");
    a.view.prefs.setup = true;
    a.view.prefs.live_typing = true;
    a.navigate(Page::Recording);
    a.action(Action::BindSecondary);
    win::MODS.set(2);
    a.key(6);
    assert_eq!(
        a.secondary,
        Some(Shortcut {
            key: 6,
            modifiers: 2
        })
    );
    session(&mut a);
    a.session.as_mut().unwrap().held = a.secondary;
    win::DOWN.set(false);
    win::MOUSE_DOWN.set(true);
    a.live_text("Привіт".into());
    a.record_tick();
    assert_eq!(win::TYPED.with_borrow(Clone::clone), "Привіт");
    assert!(
        !a.session
            .as_ref()
            .unwrap()
            .control
            .stop
            .load(Ordering::Acquire)
    );
    win::MOUSE_DOWN.set(false);
    win::DOWN.set(true);
    a.record_tick();
    assert!(
        a.session
            .as_ref()
            .unwrap()
            .control
            .stop
            .load(Ordering::Acquire)
    );
    win::MODS.set(0);
    a.heard(Ok(phrase()));
    assert_eq!(win::TYPED.with_borrow(Clone::clone), phrase().text);
    a.action(Action::Bind);
    a.key(163);
    a.event(Event::KeyReleased(163));
    assert_eq!(
        a.bound,
        Some(Shortcut {
            key: 163,
            modifiers: 0
        })
    );
    assert_eq!(
        a.secondary,
        Some(Shortcut {
            key: 6,
            modifiers: 2
        })
    );
}
#[cfg(windows)]
#[test]
fn tray_open_can_be_repeated_without_toggling_or_disabling_bindings() {
    let mut a = test_app("tray-reopen");
    a.view.prefs.setup = true;
    a.view.prefs.secondary = Some(Shortcut {
        key: 4,
        modifiers: 0,
    });
    a.navigate(Page::Recording);
    for _ in 0..5 {
        a.event(Event::Open);
        assert!(a.windows.visible() && !a.exit);
        a.event(Event::Restored);
        a.event(Event::Open);
        assert!(a.windows.visible() && !a.exit);
        a.event(Event::Close);
        assert!(!a.windows.visible() && !a.exit);
    }
}
fn session(a: &mut App) {
    a.view.prefs.setup = true;
    a.navigate(Page::Home);
    a.view.status = Status::Listening;
    a.session = Some(Session {
        control: Default::default(),
        target: win::Destination::now(),
        monitor: win::foreground(),
        held: None,
        live: a.view.prefs.live_typing.then(LiveInput::default),
        internal: false,
        started: Instant::now(),
        pending: None,
    })
}
fn phrase() -> Transcript {
    Transcript {
        text: "Привіт, світе!".to_owned(),
        language: "uk".into(),
    }
}
#[test]
fn live_setting_is_opt_in_persistent_and_inactive_for_copy_only() {
    let mut a = test_app("live-settings");
    a.windows.show();
    a.view.prefs.setup = true;
    a.navigate(Page::Recording);
    assert!(!a.view.prefs.live_typing);
    click(&mut a, Action::LiveTyping);
    assert!(Prefs::read(&a.root).live_typing);
    click(&mut a, Action::Target(Output::Copy));
    a.paint();
    assert!(
        !a.windows
            .hits
            .iter()
            .any(|h| h.action == Action::LiveTyping)
    );
    assert!(a.view.prefs.live_typing);
    click(&mut a, Action::Target(Output::Both));
    click(&mut a, Action::LiveTyping);
    assert!(!Prefs::read(&a.root).live_typing);
}
#[test]
fn hold_streams_once_and_only_finishes_after_modifier_release() {
    let mut a = test_app("held-live");
    a.view.prefs.live_typing = true;
    a.view.prefs.history = true;
    a.view.prefs.output = Output::Both;
    session(&mut a);
    a.session.as_mut().unwrap().held = Some(Shortcut::default());
    win::MODS.set(6);
    win::TYPED.with_borrow_mut(|text| text.push_str("До. "));
    a.live_text("Привіт".into());
    a.record_tick();
    assert_eq!(win::TYPED.with_borrow(Clone::clone), "До. Привіт");
    a.live_text("Привіт,".into());
    a.record_tick();
    a.live_text("Привіт,".into());
    a.record_tick();
    assert_eq!(win::TYPED.with_borrow(Clone::clone), "До. Привіт,");
    assert_eq!(win::MODS.get(), 6);
    assert_eq!(win::CLIP.with_borrow(Clone::clone), "original clipboard");
    assert!(a.view.entries.is_empty());
    a.stop();
    a.heard(Ok(phrase()));
    assert!(a.session.is_some());
    win::MODS.set(0);
    a.record_tick();
    assert_eq!(win::TYPED.with_borrow(Clone::clone), "До. Привіт, світе!");
    assert_eq!(win::CLIP.with_borrow(Clone::clone), phrase().text);
    assert_eq!(a.view.entries.len(), 1);
    assert_eq!(a.view.entries[0].text, phrase().text);
}
#[test]
fn toggle_waits_for_unrelated_modifiers_and_disarms_on_focus_change() {
    let mut a = test_app("toggle-live");
    a.view.prefs.live_typing = true;
    a.view.prefs.mode = Mode::Toggle;
    session(&mut a);
    win::MODS.set(2);
    a.live_text("Привіт".into());
    a.record_tick();
    assert!(win::TYPED.with_borrow(|x| x.is_empty()));
    win::MODS.set(0);
    a.record_tick();
    assert_eq!(win::TYPED.with_borrow(Clone::clone), "Привіт");
    win::TARGET.set(2);
    a.live_text("Привіт, світе".into());
    a.record_tick();
    win::TARGET.set(1);
    a.record_tick();
    a.heard(Ok(phrase()));
    assert_eq!(win::TYPED.with_borrow(Clone::clone), "Привіт");
    assert_eq!(a.view.test_text, phrase().text);
    assert_eq!(win::CLIP.with_borrow(Clone::clone), "original clipboard");
    assert_eq!(a.windows.shown, 0);
}
#[test]
fn cancel_drops_queued_updates_and_never_undoes_or_saves_text() {
    let mut a = test_app("cancel-live");
    a.view.prefs.live_typing = true;
    a.view.prefs.history = true;
    a.view.prefs.output = Output::Both;
    session(&mut a);
    a.live_text("Привіт".into());
    a.record_tick();
    a.live_text("Привіт, світе".into());
    a.cancel_recording();
    a.record_tick();
    a.live_text(phrase().text);
    a.heard(Ok(phrase()));
    assert_eq!(win::TYPED.with_borrow(Clone::clone), "Привіт");
    assert_eq!(win::CLIP.with_borrow(Clone::clone), "original clipboard");
    assert!(a.view.entries.is_empty());
    assert!(!a.root.join("history.dat").exists());
    session(&mut a);
    a.session.as_mut().unwrap().internal = true;
    a.live_text("Проба".into());
    assert_eq!(a.view.test_text, "Проба");
    a.cancel_recording();
    a.heard(Ok(phrase()));
    assert!(a.view.test_text.is_empty());
    assert_eq!(win::TYPED.with_borrow(Clone::clone), "Привіт");
}
#[test]
#[ignore = "Run tools/test-models.ps1 and tools/test-speech.ps1 first"]
fn real_live_model_types_multiple_times_while_hotkey_is_down() {
    let mut a = test_app("stream");
    a.models = PathBuf::from("target/checks/models");
    a.view.prefs.setup = true;
    a.view.prefs.live_typing = true;
    a.view.prefs.microphone = Some("fixture-uk".into());
    a.navigate(Page::Home);
    a.initialize();
    win::MODS.set(6);
    a.event(Event::Hotkey(win::HOTKEY));
    until(&mut a, |a| {
        a.session.is_none() || win::TYPED.with_borrow(|x| !x.is_empty())
    });
    let prefix = win::TYPED.with_borrow(Clone::clone);
    assert!(prefix.starts_with("Веселка"));
    until(&mut a, |a| {
        a.session.is_none() || win::TYPED.with_borrow(|x| x.len() > prefix.len())
    });
    assert!(
        !a.session
            .as_ref()
            .unwrap()
            .control
            .stop
            .load(Ordering::Acquire)
    );
    assert!(win::DOWN.get());
    assert_eq!(win::MODS.get(), 6);
    assert!(a.view.status == Status::Listening);
    assert_eq!(win::CLIP.with_borrow(Clone::clone), "original clipboard");
    win::DOWN.set(false);
    win::MODS.set(0);
    until(&mut a, |a| a.session.is_none());
    let text = win::TYPED.with_borrow(Clone::clone);
    assert!(text.starts_with(&prefix) && text.contains("сонця"));
    assert_eq!(text.matches("Веселка").count(), 1);
    assert_eq!(win::CLIP.with_borrow(Clone::clone), "original clipboard");
    assert!(a.view.entries.is_empty());
    assert_eq!(a.windows.phases.last(), Some(&Phase::Success));
}
#[test]
fn focus_change_does_not_activate_or_type_even_after_return() {
    let mut a = test_app("focus");
    session(&mut a);
    win::TARGET.set(2);
    a.record_tick();
    win::TARGET.set(1);
    a.heard(Ok(phrase()));
    assert!(win::TYPED.with_borrow(|x| x.is_empty()));
    assert_eq!(win::CLIP.with_borrow(Clone::clone), "original clipboard");
    assert_eq!(a.view.test_text, phrase().text);
    assert_eq!(a.windows.shown, 0);
    assert_eq!(a.windows.phases.last(), Some(&Phase::Error))
}
#[test]
fn modifiers_cancel_and_all_output_modes() {
    let mut a = test_app("output");
    session(&mut a);
    win::MODS.set(6);
    a.heard(Ok(phrase()));
    assert!(a.session.is_some());
    assert!(win::TYPED.with_borrow(|s| s.is_empty()));
    win::MODS.set(0);
    a.record_tick();
    assert_eq!(win::TYPED.with_borrow(Clone::clone), phrase().text);
    assert_eq!(win::CLIP.with_borrow(Clone::clone), "original clipboard");
    session(&mut a);
    a.cancel_recording();
    a.heard(Ok(phrase()));
    assert!(a.session.is_none());
    assert_eq!(win::TYPED.with_borrow(Clone::clone), phrase().text);
    a.view.prefs.output = Output::Copy;
    session(&mut a);
    a.heard(Ok(phrase()));
    assert_eq!(win::TYPED.with_borrow(Clone::clone), phrase().text);
    assert_eq!(win::CLIP.with_borrow(Clone::clone), phrase().text);
    session(&mut a);
    a.view.prefs.output = Output::Both;
    a.view.prefs.history = true;
    a.heard(Ok(phrase()));
    assert_eq!(
        win::TYPED.with_borrow(Clone::clone),
        phrase().text.repeat(2)
    );
    assert_eq!(win::load_history(&a.root).unwrap().len(), 1);
    a.action(Action::History);
    assert!(!a.root.join("history.dat").exists())
}
#[test]
fn toggle_handles_silence_without_output() {
    let mut a = test_app("silence");
    a.view.prefs.mode = Mode::Toggle;
    a.view.prefs.setup = true;
    a.navigate(Page::Home);
    a.view.pending_bytes = 0;
    a.rebind();
    // This test uses the same worker but enters with an explicit silent fixture.
    session(&mut a);
    let sender = a.tx.clone();
    let control = a.session.as_ref().unwrap().control.clone();
    thread::spawn(move || {
        let pcm = record::capture(None, &control).unwrap();
        let mut engine = Engine::new(PathBuf::new());
        let res = engine
            .recognize(&pcm, &Prefs::default().request(&[]), || false)
            .map_err(Problem::Speech);
        sender.send(Signal::Heard(res)).unwrap();
    });
    a.event(Event::Hotkey(win::HOTKEY));
    until(&mut a, |a| a.session.is_none());
    assert_eq!(a.windows.phases.last(), Some(&Phase::Canceled));
    assert!(win::TYPED.with_borrow(|s| s.is_empty()));
}
#[test]
#[ignore = "Run tools/test-models.ps1 and tools/test-speech.ps1 first"]
fn real_model_from_setup_through_hotkey_to_text() {
    let mut a = test_app("full");
    a.models = PathBuf::from("target/checks/models");
    a.initialize();
    click(&mut a, Action::Next);
    assert!(a.view.ready());
    click(&mut a, Action::Next);
    assert_eq!(a.view.page, Page::Practice);
    assert_eq!(a.bound, Some(Shortcut::default()));
    a.view.prefs.microphone = Some("fixture-uk".into());
    click(&mut a, Action::Test);
    until(&mut a, |a| a.view.status == Status::Listening);
    a.action(Action::Stop);
    until(&mut a, |a| a.session.is_none());
    assert!(a.view.test_text.contains("Веселка"));
    assert!(win::TYPED.with_borrow(|s| s.is_empty()));
    click(&mut a, Action::Finish);
    a.event(Event::Close);
    assert!(a.view.prefs.setup && !a.windows.visible() && !a.exit);
    let n = a.windows.shown;
    a.event(Event::Hotkey(win::HOTKEY));
    until(&mut a, |a| a.view.status == Status::Listening);
    win::DOWN.set(false);
    until(&mut a, |a| a.session.is_none());
    assert!(win::TYPED.with_borrow(|s| s.contains("Веселка")));
    assert_eq!(win::CLIP.with_borrow(Clone::clone), "original clipboard");
    assert!(!a.root.join("history.dat").exists());
    assert_eq!(a.windows.shown, n);
    assert!(a.windows.phases.contains(&Phase::Live));
    assert_eq!(a.windows.phases.last(), Some(&Phase::Success));
}

#[test]
fn full_transcript_modal_scopes_input_and_copies_only_on_request() {
    let mut a = test_app("transcript");
    a.windows.show();
    a.view.prefs.setup = true;
    a.navigate(Page::Home);
    a.view.test_text = "Рядок один. العربية 日本語 💬\nРядок два. ".repeat(120);
    click(&mut a, Action::Details(ui::TextSource::Recent));
    assert_eq!(a.view.details, Some(ui::TextSource::Recent));
    assert!(a.bound.is_none());
    a.event(Event::Wheel(-120));
    assert_eq!(win::CLIP.with_borrow(Clone::clone), "original clipboard");
    click(&mut a, Action::CopyTest);
    assert_eq!(win::CLIP.with_borrow(Clone::clone), a.view.test_text);
    a.event(Event::Key(27));
    assert!(a.view.details.is_none() && a.windows.visible());
    assert_eq!(a.bound, Some(Shortcut::default()));
    a.view.prefs.history = true;
    a.view.entries.push(Row {
        at: "12:00".into(),
        code: "uk".into(),
        text: phrase().text,
    });
    a.navigate(Page::History);
    assert!(a.view.test_text.is_empty());
    click(&mut a, Action::Details(ui::TextSource::Saved(0)));
    a.event(Event::Wheel(-120));
    assert_eq!(a.view.list_page, 0);
    click(&mut a, Action::Copy(0));
    assert_eq!(win::CLIP.with_borrow(Clone::clone), phrase().text);
    click(&mut a, Action::Cancel);
    assert!(a.view.details.is_none());
    assert!(win::TYPED.with_borrow(|s| s.is_empty()));
}

#[test]
fn damaged_model_during_practice_enables_explicit_repair() {
    let mut a = test_app("repair");
    a.windows.show();
    session(&mut a);
    a.view.prefs.setup = false;
    a.navigate(Page::Practice);
    a.heard(Err(Problem::Speech(Failure::Model("SHA-256".into()))));
    assert_eq!(a.view.page, Page::Models);
    // Simulate file sizes matching the manifest, while the actual digest failed.
    a.view.pending_bytes = 0;
    a.paint();
    assert!(a.view.verify_needed && !a.view.ready());
    assert!(a.windows.hits.iter().any(|h| h.action == Action::Download));
    assert!(a.bound.is_none());
    a.downloaded(Ok(false));
    assert!(a.view.verify_needed);
    a.downloaded(Ok(true));
    assert!(!a.view.verify_needed);
}
