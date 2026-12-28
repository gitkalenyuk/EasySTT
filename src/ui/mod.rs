//! Immediate, CPU-rendered desktop UI. The Windows host owns the focus, menus and commands.
//! Offscreen previews use exactly these same render functions and hit regions.
#![allow(clippy::too_many_arguments)]
use crate::{catalog, draw::*, icons::*, motion::*, prefs::*};
mod pages;
mod picker;
mod setup;
pub use pages::position_label;
pub use picker::Picker;

pub const W: f32 = 920.;
pub const H: f32 = 622.;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Welcome,
    Models,
    Practice,
    Home,
    Speech,
    Recording,
    Appearance,
    History,
    General,
}
impl Page {
    pub fn setup(self) -> bool {
        matches!(self, Self::Welcome | Self::Models | Self::Practice)
    }
    pub fn label(self, l: Locale) -> &'static str {
        match self {
            Self::Home => l.t("Диктування", "Dictation", "Диктовка"),
            Self::Speech | Self::Models => {
                l.t("Мови й моделі", "Languages & models", "Языки и модели")
            }
            Self::Recording => l.t("Запис і текст", "Recording & text", "Запись и текст"),
            Self::Appearance => l.t("Індикатор", "Indicator", "Индикатор"),
            Self::History => l.t("Історія", "History", "История"),
            Self::General => l.t("Налаштування", "Settings", "Настройки"),
            Self::Welcome => l.t("Початок", "Welcome", "Начало"),
            Self::Practice => l.t("Перевірка", "Test", "Проверка"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Go(Page),
    Next,
    Previous,
    Finish,
    Locale(Locale),
    Theme(Theme),
    CycleTheme,
    Microphone,
    Bind,
    #[cfg(windows)]
    BindSecondary,
    #[cfg(windows)]
    ClearSecondary,
    Mode(Mode),
    Target(Output),
    LiveTyping,
    Language,
    AutoLanguages,
    Download,
    CancelDownload,
    Test,
    Stop,
    Pause,
    Indicator(Style),
    ShowIndicator,
    ReduceMotion,
    History,
    ClearHistory,
    Copy(usize),
    Remove(usize),
    CopyTest,
    ClearTest,
    Autostart,
    StartHidden,
    Fast,
    Paragraphs,
    Help,
    GitHub,
    License,
    Privacy,
    PrevList,
    NextList,
    RemovePack(usize),
    Dismiss,
    Details(TextSource),
    AddPack,
    Positions,
    Pick(usize),
    Confirm,
    Cancel,
    ResetSearch,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextSource {
    Recent,
    Saved(usize),
}
#[derive(Clone, Debug)]
pub struct Hit {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: Action,
}
impl Hit {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}
#[derive(Clone, Debug)]
pub struct Row {
    pub at: String,
    pub code: String,
    pub text: String,
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Idle,
    Starting,
    Listening,
    Processing,
}
#[derive(Clone, Default)]
pub struct View {
    pub prefs: Prefs,
    pub page: Page,
    pub system_dark: bool,
    pub status: Status,
    pub paused: bool,
    pub capturing: bool,
    pub capturing_secondary: bool,
    #[cfg(windows)]
    pub secondary_conflict: bool,
    pub conflict: bool,
    pub hover: Option<Action>,
    pub focused: Option<Action>,
    pub installed: Vec<String>,
    pub pending_bytes: u64,
    pub verify_needed: bool,
    pub progress: Option<(u64, u64, String)>,
    pub test_text: String,
    pub notice: Option<(String, bool)>,
    pub entries: Vec<Row>,
    pub list_page: usize,
    pub startup: bool,
    pub elapsed: f32,
    pub meter: Meter,
    pub time: f32,
    pub picker: Option<Picker>,
    pub details: Option<TextSource>,
}
impl View {
    pub fn detail_text(&self, source: TextSource) -> Option<&str> {
        match source {
            TextSource::Recent => Some(self.test_text.as_str()),
            TextSource::Saved(i) => self.entries.get(i).map(|row| row.text.as_str()),
        }
        .filter(|s| !s.is_empty())
    }
    pub fn dark(&self) -> bool {
        self.prefs.theme == Theme::Dark || self.prefs.theme == Theme::System && self.system_dark
    }
    pub fn ready(&self) -> bool {
        self.pending_bytes == 0 && !self.verify_needed && self.progress.is_none()
    }
    pub fn repair_label(&self) -> &'static str {
        self.prefs.locale.t(
            "Перевірити й відновити",
            "Verify and repair",
            "Проверить и исправить",
        )
    }
    pub fn repair_info(&self) -> &'static str {
        self.prefs.locale.t(
            "Потрібно перевірити файли моделей",
            "Model files need verification",
            "Нужно проверить файлы моделей",
        )
    }
    pub fn mic(&self) -> &str {
        self.prefs.microphone.as_deref().unwrap_or_else(|| {
            self.prefs
                .locale
                .t("Системний", "System default", "Системный")
        })
    }
    pub fn keys(&self) -> String {
        self.prefs.shortcut.names(self.prefs.locale).join(" + ")
    }
    pub fn candidates(&self) -> String {
        self.prefs
            .candidates
            .iter()
            .map(|s| self.prefs.locale.language(s))
            .collect::<Vec<_>>()
            .join(", ")
    }
    pub fn listening(&self) -> bool {
        self.status != Status::Idle
    }
    pub fn action_label(&self) -> &'static str {
        let l = self.prefs.locale;
        match self.status {
            Status::Starting => l.t("Мікрофон…", "Starting…", "Микрофон…"),
            Status::Listening => l.t("Завершити", "Stop", "Завершить"),
            Status::Processing => l.t("Скасувати", "Cancel", "Отменить"),
            Status::Idle => l.t("Спробувати", "Try dictation", "Попробовать"),
        }
    }
}
#[derive(Clone, Copy)]
struct Colors {
    bg: Ink,
    panel: Ink,
    line: Ink,
    ink: Ink,
    muted: Ink,
    sub: Ink,
    hover: Ink,
    accent: Ink,
    soft: Ink,
    hero: Ink,
    good: Ink,
    goodbg: Ink,
    bad: Ink,
    badbg: Ink,
    cta: Ink,
}
impl Colors {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x131521,
                panel: 0x1c1f2e,
                line: 0x303447,
                ink: 0xf0f0fb,
                muted: 0xb1b5cc,
                sub: 0x969cb6,
                hover: 0x25283b,
                accent: 0xb4a4ff,
                soft: 0x332e54,
                hero: 0x282440,
                good: 0x5cddbb,
                goodbg: 0x163b37,
                bad: 0xff9fa9,
                badbg: 0x482837,
                cta: 0x6a4bea,
            }
        } else {
            Self {
                bg: 0xf6f7fb,
                panel: 0xffffff,
                line: 0xe1e4ee,
                ink: 0x1b1e33,
                muted: 0x515972,
                sub: 0x68728c,
                hover: 0xf1f2f8,
                accent: 0x6041db,
                soft: 0xede9ff,
                hero: 0xebe7ff,
                good: 0x087d60,
                goodbg: 0xd9f6ec,
                bad: 0xbd3047,
                badbg: 0xffe6ea,
                cta: 0x6548df,
            }
        }
    }
}
struct Ui<'a> {
    g: Canvas,
    v: &'a View,
    p: Colors,
    l: Locale,
    hits: Vec<Hit>,
}
pub fn render(view: &View, scale: f32) -> (Canvas, Vec<Hit>) {
    let mut u = Ui {
        g: Canvas::new(W, H, scale),
        v: view,
        p: Colors::new(view.dark()),
        l: view.prefs.locale,
        hits: vec![],
    };
    u.g.clear(u.p.bg);
    if view.page.setup() {
        u.setup()
    } else {
        u.shell()
    }
    if let Some(picker) = &view.picker {
        u.hits.clear();
        u.picker(picker);
    }
    if let Some(source) = view.details
        && let Some(text) = view.detail_text(source)
    {
        u.hits.clear();
        u.transcript(source, text);
    }
    if let Some((note, error)) = &view.notice {
        let p = u.p;
        let w = (width(note, 13., Medium) + 90.).clamp(246., 655.);
        let x = if view.page.setup() || view.details.is_some() {
            (W - w) / 2.
        } else {
            (W + 194. - w) / 2.
        };
        let y = if view.details.is_some() {
            8.
        } else if view.page.setup() {
            492.
        } else {
            H - 64.
        };
        let tone = if *error { p.bad } else { p.good };
        u.g.rect(x, y + 3., w, 44., 12., p.line);
        u.g.rect(x, y, w, 44., 12., tone);
        u.g.rect(
            x + 1.,
            y + 1.,
            w - 2.,
            42.,
            11.,
            if *error { p.badbg } else { p.goodbg },
        );
        icon(
            &mut u.g,
            if *error { Icon::Info } else { Icon::Check },
            x + 22.,
            y + 22.,
            19.,
            tone,
        );
        u.g.text(
            x + 40.,
            y + 22.,
            &fit(note, w - 84., 13., Medium),
            13.,
            Medium,
            tone,
        );
        icon(&mut u.g, Icon::Close, x + w - 21., y + 22., 15., tone);
        u.hit(x, y, w, 44., Action::Dismiss);
    }
    if let Some(item) = u.hits.iter().find(|h| Some(h.action) == view.focused) {
        u.g.stroke(
            &rounded(item.x - 2., item.y - 2., item.w + 4., item.h + 4., 10.),
            2.,
            u.p.accent,
            230,
        )
    }
    (u.g, u.hits)
}
impl Ui<'_> {
    fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, action: Action) {
        self.hits.push(Hit { x, y, w, h, action });
    }
    fn hover(&self, act: Action) -> bool {
        self.v.hover == Some(act)
    }
    fn card(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.g.panel(
            x,
            y + 2.,
            w,
            h,
            15.,
            0x473d79,
            if self.v.dark() { 32 } else { 6 },
        );
        self.g.rect(x, y, w, h, 15., self.p.line);
        self.g
            .rect(x + 1., y + 1., w - 2., h - 2., 14., self.p.panel)
    }
    fn text(&mut self, x: f32, y: f32, s: &str, size: f32, f: Face, c: Ink) {
        self.g.text(x, y, s, size, f, c)
    }
    fn btn(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        glyph: Option<Icon>,
        primary: bool,
        action: Action,
    ) {
        let hot = self.hover(action);
        let c = if primary { 0xffffff } else { self.p.ink };
        if primary {
            self.g.panel(x, y + 2., w, h, 10., 0x442daf, 35);
            self.g
                .rect(x, y, w, h, 10., if hot { 0x5433d4 } else { self.p.cta });
            self.g.panel(x + 4., y + 0.6, w - 8., 1., 0.5, 0xffffff, 40);
        } else {
            self.g.rect(
                x,
                y,
                w,
                h,
                10.,
                if hot { self.p.accent } else { self.p.line },
            );
            self.g.rect(
                x + 1.,
                y + 1.,
                w - 2.,
                h - 2.,
                9.,
                if hot { self.p.hover } else { self.p.panel },
            );
        }
        let offset = if glyph.is_some() { 23. } else { 0. };
        let s = fit(label, w - offset - 14., 13.5, Medium);
        let left = x + (w - width(&s, 13.5, Medium) - offset) / 2.;
        if let Some(ic) = glyph {
            icon(&mut self.g, ic, left + 7., y + h / 2., 17., c)
        }
        self.g.text(left + offset, y + h / 2., &s, 13.5, Medium, c);
        self.hit(x, y, w, h, action)
    }
    fn mini(&mut self, x: f32, y: f32, id: Icon, action: Action) {
        let hot = self.hover(action);
        if hot {
            self.g.rect(x - 16., y - 16., 32., 32., 8., self.p.soft)
        }
        icon(
            &mut self.g,
            id,
            x,
            y,
            18.,
            if hot { self.p.accent } else { self.p.muted },
        );
        self.hit(x - 16., y - 16., 32., 32., action)
    }
    fn select(&mut self, x: f32, y: f32, w: f32, label: &str, action: Action) {
        let hot = self.hover(action);
        self.g.rect(
            x,
            y,
            w,
            38.,
            9.,
            if hot { self.p.accent } else { self.p.line },
        );
        self.g.rect(
            x + 1.,
            y + 1.,
            w - 2.,
            36.,
            8.,
            if hot { self.p.hover } else { self.p.panel },
        );
        self.g.text(
            x + 13.,
            y + 19.,
            &fit(label, w - 44., 13.5, Medium),
            13.5,
            Medium,
            self.p.ink,
        );
        icon(
            &mut self.g,
            Icon::Down,
            x + w - 18.,
            y + 19.,
            14.,
            self.p.muted,
        );
        self.hit(x, y, w, 38., action)
    }
    fn segments(&mut self, x: f32, y: f32, w: f32, items: &[(&str, Action, bool)]) {
        self.g.rect(x, y, w, 38., 10., self.p.hover);
        let space = (w - 6.) / items.len() as f32;
        for (i, &(s, act, on)) in items.iter().enumerate() {
            let a = x + 3. + space * i as f32;
            if on {
                self.g.rect(a, y + 3., space, 33., 7., self.p.line);
                self.g
                    .rect(a + 0.7, y + 3.4, space - 1.4, 31., 6.5, self.p.panel);
            } else if self.hover(act) {
                self.g.rect(a, y + 3., space, 32., 7., self.p.soft)
            }
            let fg = if on { self.p.accent } else { self.p.muted };
            self.g.center(
                a + space * 0.5,
                y + 19.,
                &fit(s, space - 7., 13., Medium),
                13.,
                Medium,
                fg,
            );
            self.hit(a, y + 3., space, 32., act)
        }
    }
    fn toggle(&mut self, x: f32, cy: f32, on: bool, action: Action) {
        let bg = if on {
            self.p.cta
        } else {
            mix(self.p.line, self.p.sub, 0.38)
        };
        self.g.rect(
            x,
            cy - 11.,
            40.,
            22.,
            11.,
            if self.hover(action) {
                mix(bg, self.p.accent, 0.32)
            } else {
                bg
            },
        );
        self.g
            .dot(x + if on { 29. } else { 11. }, cy + 0.5, 8.5, 0x262540, 60);
        self.g
            .dot(x + if on { 29. } else { 11. }, cy, 8., 0xffffff, 255);
        self.hit(x - 6., cy - 18., 52., 36., action)
    }
    fn title_row(&mut self, x: f32, y: f32, ic: Icon, label: &str, sub: &str) {
        self.g.rect(x, y - 17., 34., 34., 10., self.p.soft);
        icon(&mut self.g, ic, x + 17., y, 19., self.p.accent);
        self.g.text(
            x + 48.,
            y - if sub.is_empty() { 0. } else { 10. },
            label,
            14.,
            Medium,
            self.p.ink,
        );
        if !sub.is_empty() {
            self.g
                .text(x + 48., y + 11., sub, 12.5, Regular, self.p.sub)
        }
    }
    fn sep(&mut self, x: f32, y: f32, w: f32) {
        self.g.rect(x, y, w, 1., 0., self.p.line)
    }
    fn locale(&mut self, x: f32, y: f32, w: f32) {
        let v = self.v.prefs.locale;
        self.segments(
            x,
            y,
            w,
            &[Locale::Uk, Locale::En, Locale::Ru].map(|l| (l.native(), Action::Locale(l), v == l)),
        )
    }
    fn keycaps(&mut self, x: f32, cy: f32, max: f32) {
        let mut a = x;
        let keys = self.v.prefs.shortcut.names(self.l);
        let size = if width(&self.v.keys(), 14., Medium) + 56. > max {
            12.
        } else {
            14.
        };
        for (i, key) in keys.iter().enumerate() {
            if i > 0 {
                self.g
                    .center(a + 11., cy - 1., "+", 14., Medium, self.p.muted);
                a += 22.
            }
            let w = width(key, size, Medium) + 21.;
            self.g
                .rect(a, cy - 17., w, 36., 8., mix(self.p.hero, self.p.sub, 0.52));
            self.g.rect(a, cy - 17., w, 33., 8., self.p.panel);
            self.g
                .center(a + w / 2., cy - 1., key, size, Medium, self.p.ink);
            a += w;
        }
    }
    fn wave(&mut self, x: f32, y: f32, w: f32, amp: f32) {
        for i in 0..74 {
            let u = i as f32 / 73.;
            let a = u * std::f32::consts::PI;
            let value =
                (a * 7.).sin() * 0.22 + (a * 21.4).cos() * 0.2 + (a * 37.).sin() * 0.19 + 0.78;
            let dy = amp * a.sin().powi(2) * value + 1.;
            let c = mix(self.p.hero, self.p.accent, 0.11 + 0.27 * a.sin());
            self.g.line(x + w * u, y - dy, x + w * u, y + dy, 2.1, c)
        }
    }
    fn progress(&mut self, x: f32, y: f32, w: f32) {
        if let Some((n, total, file)) = &self.v.progress {
            let f = (*n as f32 / (*total).max(1) as f32).clamp(0., 1.);
            self.g.text(x, y, file, 12., Mono, self.p.muted);
            self.g.right(
                x + w,
                y,
                &format!("{:.1} / {:.1} MB", *n as f64 / 1e6, *total as f64 / 1e6),
                12.5,
                Medium,
                self.p.accent,
            );
            self.g.rect(x, y + 15., w, 6., 3., self.p.line);
            self.g.rect(x, y + 15., (w * f).max(4.), 6., 3., self.p.cta);
        }
    }
    fn hotkey(&mut self, x: f32, cy: f32, w: f32) {
        let keys = self.v.keys();
        let label = if self.v.capturing && !self.v.capturing_secondary {
            self.l
                .t("Натисніть клавіші…", "Press new keys…", "Нажмите клавиши…")
        } else {
            &keys
        };
        self.btn(
            x,
            cy - 19.,
            w,
            38.,
            label,
            Some(Icon::Keyboard),
            self.v.capturing && !self.v.capturing_secondary,
            Action::Bind,
        );
        if self.v.conflict {
            self.g
                .stroke(&rounded(x, cy - 19., w, 38., 10.), 1.5, self.p.bad, 255)
        }
    }
    fn status(&mut self, x: f32, y: f32) {
        let l = self.l;
        let p = self.p;
        let (s, c, bg) = if self.v.paused {
            (l.t("Пауза", "Paused", "Пауза"), p.muted, p.hover)
        } else if self.v.conflict {
            (
                l.t("Клавіші зайняті", "Shortcut busy", "Клавиши заняты"),
                p.bad,
                p.badbg,
            )
        } else if !self.v.ready() {
            (
                l.t("Потрібна модель", "Model needed", "Нужна модель"),
                p.bad,
                p.badbg,
            )
        } else if self.v.status == Status::Listening {
            (l.t("Запис", "Recording", "Запись"), p.bad, p.badbg)
        } else if self.v.listening() {
            (l.t("Обробка", "Processing", "Обработка"), p.accent, p.soft)
        } else {
            (l.t("Готово", "Ready", "Готово"), p.good, p.goodbg)
        };
        let w = width(s, 12., Medium) + 35.;
        self.g.rect(x - w, y - 13., w, 26., 13., bg);
        self.g.dot(x - w + 14., y, 3.3, c, 255);
        self.g.text(x - w + 24., y, s, 12., Medium, c);
    }
    fn test_action(&mut self, x: f32, y: f32, w: f32) {
        let active = self.v.listening();
        self.btn(
            x,
            y,
            w,
            40.,
            self.v.action_label(),
            Some(if active { Icon::Stop } else { Icon::Mic }),
            true,
            if active { Action::Stop } else { Action::Test },
        )
    }
}
