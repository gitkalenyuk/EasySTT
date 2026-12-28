#[cfg_attr(all(unix, not(test)), path = "native.rs")]
#[cfg_attr(test, path = "headless.rs")]
mod window;
use easystt::{
    Insertion, catalog, download,
    motion::*,
    prefs::*,
    record::Control,
    speech::{Engine, Failure, Transcript},
    ui::{Action, Page, Row, Status, View},
};
#[cfg(all(unix, not(test)))]
use easystt::{portable as win, record};
#[cfg(all(windows, not(test)))]
use easystt::{record, win};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
};
use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
use window::Windows;
#[cfg(test)]
use window::{record, win};
#[cfg_attr(test, allow(dead_code))]
enum Event {
    Open,
    Close,
    #[cfg(windows)]
    Tray,
    Tick,
    #[cfg(windows)]
    Restored,
    Hotkey(i32),
    Key(u32),
    Char(char),
    FocusLost,
    Pointer(i32, i32, bool),
    Theme,
    Resize(u32, i32, i32),
    Wheel(i16),
    #[cfg(unix)]
    Menu(usize),
    #[cfg(unix)]
    Quit,
    #[cfg(unix)]
    Toggle,
    #[cfg(unix)]
    Permission,
}
#[cfg(windows)]
use windows_sys::Win32::Foundation::HWND;
#[cfg(unix)]
#[allow(clippy::upper_case_acronyms)]
type HWND = *mut std::ffi::c_void;

enum Signal {
    Progress(u64, u64, String),
    Download(Result<bool, String>),
    Live(String),
    Heard(Result<Transcript, Problem>),
}
enum Problem {
    Mic(String),
    Speech(Failure),
}
struct Session {
    control: Arc<Control>,
    target: Option<win::Destination>,
    monitor: HWND,
    internal: bool,
    held: bool,
    live: Option<LiveInput>,
    started: Instant,
    pending: Option<(Transcript, Instant)>,
}
#[derive(Default)]
struct LiveInput {
    text: String,
    typed: usize,
    waiting_for_release: bool,
}
struct App {
    windows: Windows,
    view: View,
    root: PathBuf,
    models: PathBuf,
    engine: Arc<Mutex<Option<Engine>>>,
    tx: Sender<Signal>,
    rx: Receiver<Signal>,
    downloading: Option<Arc<AtomicBool>>,
    session: Option<Session>,
    exit: bool,
    dirty: bool,
    start: Instant,
    notice_deadline: Option<Instant>,
    hide_deadline: Option<Instant>,
    cache_deadline: Option<Instant>,
    last_paint: Instant,
    bound: Option<Shortcut>,
}
pub fn run() -> Result<(), String> {
    let Some(windows) = Windows::new()? else {
        return Ok(());
    };
    #[cfg(all(unix, not(test)))]
    if std::env::var_os("EASYSTT_UI_TEST").is_some()
        && std::env::args_os().any(|a| a == "--check-ui")
    {
        return window::check_install(windows);
    }
    #[cfg(all(windows, not(debug_assertions)))]
    let root =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA")?).join("EasySTT");
    #[cfg(all(unix, not(debug_assertions)))]
    let root = easystt::portable::data_dir()?;
    #[cfg(debug_assertions)]
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/checks/desktop-profile");
    let mut app = App::new(windows, root);
    app.initialize();
    while !app.exit && window::dispatch() {
        while let Some(e) = window::next() {
            app.event(e);
            if app.exit {
                break;
            }
        }
        app.paint();
    }
    if let Some(s) = app.session.take() {
        s.control.cancel()
    }
    if let Some(flag) = app.downloading.take() {
        flag.store(true, Ordering::Relaxed)
    }
    win::bind(app.windows.main, None);
    win::cancel_binding(app.windows.main, false);
    Ok(())
}

mod commands;
mod jobs;
impl App {
    fn new(windows: Windows, root: PathBuf) -> Self {
        let prefs = Prefs::read(&root);
        let mut view = View {
            prefs,
            system_dark: win::dark_mode(),
            startup: win::starts_with_windows(),
            ..View::default()
        };
        if view.prefs.setup {
            view.page = Page::Home
        }
        let (tx, rx) = mpsc::channel();
        Self {
            windows,
            view,
            models: root.join("models"),
            root,
            engine: Default::default(),
            tx,
            rx,
            downloading: None,
            session: None,
            exit: false,
            dirty: true,
            start: Instant::now(),
            notice_deadline: None,
            hide_deadline: None,
            cache_deadline: None,
            last_paint: Instant::now(),
            bound: None,
        }
    }
    fn initialize(&mut self) {
        if self.view.prefs.history {
            match win::load_history(&self.root) {
                Ok(items) => {
                    self.view.entries = items
                        .into_iter()
                        .take(50)
                        .map(|e| Row {
                            at: e.at,
                            code: e.code,
                            text: e.text,
                        })
                        .collect()
                }
                Err(_) => {
                    self.view.prefs.history = false;
                    self.notice(
                        self.view.prefs.locale.t(
                            "Не вдалося прочитати історію",
                            "Cannot read history",
                            "Не удалось прочитать историю",
                        ),
                        true,
                    )
                }
            }
        }
        self.scan();
        self.rebind();
        self.tray(false);
        self.windows.theme(self.view.dark());
        let force = std::env::args_os().any(|a| a == "--settings");
        let tray = std::env::args_os().any(|a| a == "--tray");
        if !self.view.prefs.setup
            || self.view.conflict
            || !self.view.ready()
            || !self.windows.can_hide()
            || force
            || (!tray && !self.view.prefs.start_hidden)
        {
            if self.view.prefs.setup && !self.view.ready() {
                self.navigate(Page::Speech)
            }
            self.windows.draw(&self.view);
            self.windows.show();
        }
        self.paint()
    }
    fn scan(&mut self) {
        self.view.installed = catalog::languages()
            .keys()
            .filter(|name| catalog::find(name).is_some_and(|s| s.present(&self.models)))
            .cloned()
            .collect();
        self.view.pending_bytes = self
            .view
            .prefs
            .assets(&self.view.installed)
            .into_iter()
            .filter(|s| !s.present(&self.models))
            .map(|s| s.bytes)
            .sum();
    }
    fn save(&mut self) -> bool {
        if self.view.prefs.save(&self.root).is_err() {
            self.notice(
                self.view.prefs.locale.t(
                    "Не вдалося зберегти налаштування",
                    "Cannot save settings",
                    "Не удалось сохранить настройки",
                ),
                true,
            );
            false
        } else {
            true
        }
    }
    fn remember(&mut self) -> bool {
        let history: Vec<_> = self
            .view
            .entries
            .iter()
            .map(|e| win::Entry {
                at: e.at.clone(),
                code: e.code.clone(),
                text: e.text.clone(),
            })
            .collect();
        if win::save_history(&self.root, &history).is_err() {
            self.notice(
                self.view.prefs.locale.t(
                    "Не вдалося оновити історію",
                    "Cannot update history",
                    "Не удалось обновить историю",
                ),
                true,
            );
            false
        } else {
            true
        }
    }
    fn notice(&mut self, msg: &str, error: bool) {
        if !self.windows.visible() {
            self.windows.balloon(msg)
        }
        self.view.notice = Some((msg.to_string(), error));
        self.notice_deadline =
            Some(Instant::now() + Duration::from_secs(if error { 7 } else { 4 }));
        self.dirty = true;
    }
    fn dismiss(&mut self) {
        self.view.notice = None;
        self.notice_deadline = None;
        self.dirty = true
    }
    fn navigate(&mut self, page: Page) {
        self.dismiss();
        self.view.capturing = false;
        self.view.picker = None;
        self.view.details = None;
        self.view.page = page;
        self.view.list_page = 0;
        self.view.hover = None;
        self.view.focused = None;
        if page != Page::Home && page != Page::Practice {
            self.view.test_text.clear()
        }
        self.dirty = true;
    }
    fn tray(&mut self, restore: bool) {
        #[cfg(all(unix, not(test)))]
        self.windows.menu(&self.tray_items());
        let v = &self.view;
        let l = v.prefs.locale;
        let status = if v.paused {
            l.t("Пауза", "Paused", "Пауза").to_string()
        } else if v.listening() {
            l.t("Диктування", "Dictating", "Диктовка").into()
        } else if v.conflict {
            l.t("Клавіші зайняті", "Shortcut busy", "Клавиши заняты")
                .into()
        } else if !v.prefs.setup {
            l.t("Налаштування", "Setup", "Настройка").into()
        } else {
            format!("{} · {}", v.keys(), v.prefs.lang_name())
        };
        self.windows.tray(&format!("EasySTT · {status}"), restore);
    }
    fn rebind(&mut self) {
        let v = &self.view;
        let enabled = !v.capturing
            && !v.paused
            && v.picker.is_none()
            && v.details.is_none()
            && (!v.page.setup() || v.page == Page::Practice)
            && v.ready();
        let wanted = enabled.then_some(v.prefs.shortcut);
        if self.bound != wanted || self.view.conflict {
            self.view.conflict = !win::bind(self.windows.main, wanted);
            self.bound = if self.view.conflict { None } else { wanted };
        }
    }
    fn paint(&mut self) {
        let visible = self.windows.visible();
        if self.dirty && visible {
            self.view.time = self.start.elapsed().as_secs_f32();
            self.windows.draw(&self.view);
            self.last_paint = Instant::now();
            self.dirty = false;
        }
        let delay = if self.session.is_some() {
            16
        } else if self.downloading.is_some()
            || visible && self.view.page == Page::Appearance && !self.view.prefs.reduce_motion
        {
            50
        } else if self.hide_deadline.is_some() || self.notice_deadline.is_some() {
            100
        } else if self.cache_deadline.is_some() {
            10000
        } else {
            0
        };
        self.windows.tick_ms(delay)
    }
    fn open(&mut self) {
        self.windows.show();
        self.dirty = true;
        if self.session.is_none() {
            self.scan();
            self.rebind();
            self.tray(false)
        }
    }
    fn close(&mut self) {
        if self.view.picker.is_some() || self.view.details.is_some() {
            self.action(Action::Cancel);
            return;
        }
        if self.session.is_some() {
            self.cancel_recording()
        }
        if !self.view.prefs.setup || !self.windows.can_hide() {
            self.exit = true;
            return;
        }
        self.view.test_text.clear();
        self.view.capturing = false;
        if self.view.page.setup() {
            self.navigate(Page::Home)
        }
        self.rebind();
        self.windows.hide();
    }
    fn timer(&mut self) {
        while let Ok(signal) = self.rx.try_recv() {
            match signal {
                Signal::Progress(now, total, name) => {
                    self.view.progress = Some((now, total, name));
                    self.dirty = true
                }
                Signal::Download(result) => self.downloaded(result),
                Signal::Live(text) => self.live_text(text),
                Signal::Heard(result) => self.heard(result),
            }
        }
        let now = Instant::now();
        if self.notice_deadline.is_some_and(|t| t <= now) {
            self.dismiss()
        }
        if self.hide_deadline.is_some_and(|t| t <= now) {
            self.windows.hide_hud();
            self.hide_deadline = None;
        }
        if self.cache_deadline.is_some_and(|t| t <= now)
            && self.session.is_none()
            && let Ok(mut engine) = self.engine.try_lock()
        {
            *engine = None;
            self.cache_deadline = None;
        }
        if self.session.is_some() {
            self.record_tick()
        }
        if self.windows.visible()
            && self.view.page == Page::Appearance
            && win::foreground() == self.windows.main
            && !self.view.prefs.reduce_motion
            && self.last_paint.elapsed().as_millis() >= 55
        {
            self.dirty = true
        }
    }
    fn event(&mut self, e: Event) {
        match e {
            Event::Tick => self.timer(),
            #[cfg(windows)]
            Event::Restored => self.tray(true),
            Event::Close => self.close(),
            #[cfg(windows)]
            Event::Tray => self.tray_menu(),
            #[cfg(unix)]
            Event::Menu(i) => self.tray_action(Some(i)),
            #[cfg(unix)]
            Event::Quit => self.exit = true,
            #[cfg(unix)]
            Event::Toggle if self.session.is_some() => self.stop(),
            #[cfg(unix)]
            Event::Toggle
                if self.view.prefs.setup
                    && !self.view.paused
                    && self.view.picker.is_none()
                    && self.view.details.is_none() =>
            {
                self.begin(win::foreground() == self.windows.main, false)
            }
            #[cfg(unix)]
            Event::Toggle => (),
            #[cfg(unix)]
            Event::Permission => self.notice(
                self.view.prefs.locale.t(
                    "Призначте системну комбінацію для easystt --toggle",
                    "Set a system shortcut for easystt --toggle.",
                    "Назначьте системное сочетание для easystt --toggle",
                ),
                true,
            ),
            Event::Open => self.open(),
            Event::Theme => {
                self.view.system_dark = win::dark_mode();
                self.windows.theme(self.view.dark());
                self.dirty = true
            }
            Event::FocusLost => {
                if self.view.capturing {
                    self.view.capturing = false;
                    self.rebind();
                    self.dirty = true
                }
            }
            Event::Resize(dpi, x, y) => {
                self.windows.resize(dpi, Some((x, y)));
                self.dirty = true
            }
            Event::Key(key) => self.key(key),
            Event::Char(ch) => {
                if let Some(p) = self.view.picker.as_mut()
                    && !ch.is_control()
                    && p.query.chars().count() < 48
                    && (win::modifiers() & 2) == 0
                {
                    p.query.push(ch);
                    p.page = 0;
                    self.view.focused = None;
                    self.dirty = true;
                }
            }
            Event::Pointer(x, y, click) => {
                let hit = self.windows.hit(x, y);
                if self.view.hover != hit {
                    self.view.hover = hit;
                    self.dirty = true
                }
                if click {
                    self.view.focused = None;
                    if let Some(action) = hit {
                        self.action(action)
                    }
                }
            }
            Event::Hotkey(win::HOTKEY) if self.bound.is_some() => {
                if self.session.is_none() {
                    let internal =
                        self.view.page == Page::Practice || win::foreground() == self.windows.main;
                    self.begin(internal, true)
                } else if self.view.prefs.mode == Mode::Toggle {
                    self.stop()
                }
            }
            Event::Hotkey(win::CANCEL) => self.cancel_recording(),
            Event::Hotkey(_) => (),
            Event::Wheel(n) => {
                if self.view.details.is_some() {
                    self.windows.scroll_text(n);
                } else if self.view.picker.is_some()
                    || matches!(self.view.page, Page::History | Page::Speech)
                {
                    self.action(if n > 0 {
                        Action::PrevList
                    } else {
                        Action::NextList
                    });
                }
            }
        }
    }
    fn key(&mut self, key: u32) {
        let l = self.view.prefs.locale;
        if self.view.capturing {
            if key == 27 {
                self.view.capturing = false;
                self.dismiss();
                self.rebind();
                return;
            }
            if matches!(key,16..=18|91|92|160..=165) {
                return;
            }
            let new = Shortcut {
                modifiers: win::modifiers(),
                key,
            };
            if !new.valid() {
                self.notice(
                    l.t(
                        "Виберіть комбінацію з Ctrl, Shift, Alt або клавішу F1–F11",
                        "Choose a modified shortcut or F1–F11",
                        "Выберите сочетание с Ctrl, Shift, Alt или клавишу F1–F11",
                    ),
                    true,
                );
                return;
            }
            let old = self.view.prefs.shortcut;
            self.view.capturing = false;
            if !win::bind(self.windows.main, Some(new)) {
                self.view.prefs.shortcut = old;
                self.bound = None;
                self.notice(
                    l.t(
                        "Клавіші вже зайняті. Залишено попередню комбінацію",
                        "Shortcut taken. Kept the previous one",
                        "Клавиши уже заняты. Оставлена прежняя комбинация",
                    ),
                    true,
                )
            } else {
                self.bound = Some(new);
                self.view.prefs.shortcut = new;
                self.view.conflict = false;
                self.dismiss();
                self.save();
            }
            self.rebind();
            self.tray(false);
            self.dirty = true;
            return;
        }
        let picker = self.view.picker.is_some();
        if key == 27 {
            if self.session.is_some() {
                self.cancel_recording()
            } else if picker || self.view.details.is_some() {
                self.action(Action::Cancel)
            } else if self.downloading.is_some() {
                self.action(Action::CancelDownload)
            } else if self.view.notice.is_some() {
                self.dismiss()
            } else if self.view.prefs.setup {
                self.close()
            }
            return;
        }
        if self.view.details.is_some() && matches!(key, 33 | 34 | 38 | 40) {
            let delta = if matches!(key, 33 | 38) { 120 } else { -120 };
            self.windows
                .scroll_text(if key <= 34 { delta * 4 } else { delta });
            return;
        }
        if let Some(p) = self.view.picker.as_mut() {
            if key == 8 {
                p.query.pop();
                p.page = 0;
                self.view.focused = None;
                self.dirty = true;
                return;
            }
            if key == 13 && self.view.focused.is_none() {
                if let Some(&id) = p.filtered(l).get(p.page * 7) {
                    self.action(Action::Pick(id))
                }
                return;
            }
            if key == 33 || key == 34 {
                self.action(if key == 33 {
                    Action::PrevList
                } else {
                    Action::NextList
                });
                return;
            }
        }
        if key == 9 || picker && matches!(key, 38 | 40) {
            let actions = &self.windows.hits;
            let n = actions.len();
            if n == 0 {
                return;
            }
            let prev = actions
                .iter()
                .position(|h| Some(h.action) == self.view.focused);
            let back = key == 38 || key == 9 && win::key_down(16);
            let idx = if back {
                prev.map_or(n - 1, |i| (i + n - 1) % n)
            } else {
                prev.map_or(0, |i| (i + 1) % n)
            };
            self.view.focused = Some(actions[idx].action);
            self.dirty = true
        } else if (key == 13 || key == 32 && !picker) && win::modifiers() == 0 {
            if let Some(a) = self.view.focused {
                self.action(a)
            } else if key == 13
                && self.view.page.setup()
                && self.downloading.is_none()
                && self.view.details.is_none()
            {
                self.action(match self.view.page {
                    Page::Welcome => Action::Next,
                    Page::Models if !self.view.ready() => Action::Download,
                    Page::Models => Action::Next,
                    _ => Action::Finish,
                });
            }
        }
    }
}
