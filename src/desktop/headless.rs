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
    pub fn held(_: Shortcut) -> bool {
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
    pub fn capture(name: Option<&str>, ctl: &Arc<Control>) -> Result<Vec<f32>, String> {
        ctl.live.store(true, Ordering::SeqCst);
        let start = Instant::now();
        while !ctl.stop.load(Ordering::Acquire) && start.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(1))
        }
        if ctl.is_canceled() {
            return Ok(vec![]);
        }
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
fn session(a: &mut App) {
    a.view.prefs.setup = true;
    a.navigate(Page::Home);
    a.view.status = Status::Listening;
    a.session = Some(Session {
        control: Default::default(),
        target: win::Destination::now(),
        monitor: win::foreground(),
        held: false,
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
