//! Rust owns the event queue and all application state. AppKit / GTK copy pixels,
//! forward events and implement platform-only controls. No mutable Rust references
//! cross a nested native menu loop.
use super::{Event, HWND};
use easystt::{
    draw::Canvas,
    motion::{Indicator, Phase, Style},
    portable::cstr,
    prefs::Position,
    ui::{self, Hit, View},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    ffi::{CString, c_char, c_int},
    ptr,
};
type Emit = extern "C" fn(c_int, c_int, c_int, c_int);
unsafe extern "C" {
    fn et_init(emit: Emit, toggle: c_int, dir: *const c_char, icon: *const u8, len: usize)
    -> c_int;
    fn et_identifier() -> usize;
    fn et_dispatch();
    fn et_cleanup();
    fn et_show(show: c_int);
    fn et_visible() -> c_int;
    fn et_can_hide() -> c_int;
    fn et_timer(ms: c_int);
    fn et_scale() -> f64;
    fn et_frame(pixels: *const u8, w: c_int, h: c_int);
    fn et_text(text: *const c_char, dark: c_int);
    fn et_scroll(lines: c_int);
    fn et_pointer(hand: c_int);
    fn et_menu(labels: *const *const c_char, n: c_int);
    fn et_tooltip(label: *const c_char);
    fn et_notice(text: *const c_char);
    fn et_popup(labels: *const *const c_char, checked: *const c_int, n: c_int) -> c_int;
    fn et_confirm(question: *const c_char) -> c_int;
    fn et_theme(dark: c_int);
    fn et_hud_scale(target: usize, pos: c_int) -> f64;
    fn et_hud(pixels: *const u8, w: c_int, h: c_int, target: usize, pos: c_int, alpha: c_int);
    fn et_hud_hide();
}
thread_local! {static QUEUE:RefCell<VecDeque<Event>>=const{RefCell::new(VecDeque::new())};}
extern "C" fn push(kind: c_int, a: c_int, b: c_int, c: c_int) {
    use Event::*;
    let event = match kind {
        1 => Open,
        2 => Close,
        3 => Tick,
        4 => Menu(a as usize),
        5 => Hotkey(a),
        6 => Key(a as u32),
        7 => {
            if let Some(ch) = char::from_u32(a as u32) {
                Char(ch)
            } else {
                return;
            }
        }
        8 => FocusLost,
        9 => Pointer(a, b, c != 0),
        10 => Wheel(a.clamp(-32767, 32767) as i16),
        11 => Theme,
        12 => Quit,
        13 => Resize(0, 0, 0),
        14 => Toggle,
        15 => Permission,
        _ => return,
    };
    QUEUE.with_borrow_mut(|q| {
        if matches!(event, Tick) && matches!(q.back(), Some(Tick)) {
            return;
        }
        if matches!(event, Pointer(_, _, false)) && matches!(q.back(), Some(Pointer(_, _, false))) {
            q.pop_back();
        }
        q.push_back(event);
    });
}
pub fn next() -> Option<Event> {
    QUEUE.with_borrow_mut(VecDeque::pop_front)
}
pub fn dispatch() -> bool {
    if QUEUE.with_borrow(|q| q.is_empty()) {
        unsafe { et_dispatch() }
    }
    true
}
fn pixels(c: &mut Canvas) -> (*const u8, i32, i32) {
    let w = c.image.width() as i32;
    let h = c.image.height() as i32;
    for pixel in c.image.data_mut().chunks_exact_mut(4) {
        pixel.swap(0, 2)
    }
    (c.image.data().as_ptr(), w, h)
}
fn labels(items: &[(&str, bool)]) -> (Vec<CString>, Vec<*const c_char>) {
    let strings = items.iter().map(|(s, _)| cstr(s)).collect::<Vec<_>>();
    let ptrs = strings.iter().map(|s| s.as_ptr()).collect::<Vec<_>>();
    (strings, ptrs)
}
pub struct Windows {
    pub main: HWND,
    pub hits: Vec<Hit>,
    timer: u32,
    last_text: Option<(ui::TextSource, bool)>,
}
impl Windows {
    pub fn new() -> Result<Option<Self>, String> {
        let dir = easystt::portable::data_dir()?;
        let icon = include_bytes!("../../docs/assets/icon.png");
        let toggle = cfg!(target_os = "linux") && std::env::args_os().any(|a| a == "--toggle");
        let status = unsafe {
            et_init(
                push,
                toggle.into(),
                cstr(&dir.to_string_lossy()).as_ptr(),
                icon.as_ptr(),
                icon.len(),
            )
        };
        match status {
            0 => Ok(None),
            1 => Ok(Some(Self {
                main: unsafe { et_identifier() } as HWND,
                hits: vec![],
                timer: 0,
                last_text: None,
            })),
            _ => Err(
                "Unable to initialize the native desktop. Check the graphical session.".to_owned(),
            ),
        }
    }
    pub fn show(&self) {
        unsafe { et_show(1) }
    }
    pub fn hide(&self) {
        unsafe { et_show(0) }
    }
    pub fn can_hide(&self) -> bool {
        unsafe { et_can_hide() != 0 }
    }
    pub fn visible(&self) -> bool {
        unsafe { et_visible() != 0 }
    }
    pub fn tick_ms(&mut self, ms: u32) {
        if self.timer != ms {
            self.timer = ms;
            unsafe { et_timer(ms as c_int) }
        }
    }
    pub fn resize(&self, _: u32, _: Option<(i32, i32)>) {}
    pub fn hit(&self, x: i32, y: i32) -> Option<ui::Action> {
        let hit = self
            .hits
            .iter()
            .rev()
            .find(|h| h.contains(x as f32, y as f32))
            .map(|h| h.action);
        unsafe { et_pointer(hit.is_some().into()) }
        hit
    }
    pub fn draw(&mut self, v: &View) {
        let s = unsafe { et_scale() }.clamp(0.5, 4.) as f32;
        let (mut c, hits) = ui::render(v, s);
        self.hits = hits;
        let (p, w, h) = pixels(&mut c);
        unsafe { et_frame(p, w, h) }
        let wanted = v.details.map(|s| (s, v.dark()));
        if self.last_text != wanted {
            let text = v.details.and_then(|s| v.detail_text(s)).map(cstr);
            unsafe {
                et_text(
                    text.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
                    v.dark().into(),
                )
            }
            self.last_text = wanted;
        }
    }
    pub fn scroll_text(&self, wheel: i16) {
        unsafe { et_scroll(-(wheel as i32) / 40) }
    }
    pub fn theme(&self, dark: bool) {
        unsafe { et_theme(dark.into()) }
    }
    pub fn tray(&self, s: &str, _: bool) {
        unsafe { et_tooltip(cstr(s).as_ptr()) }
    }
    pub fn balloon(&self, s: &str) {
        unsafe { et_notice(cstr(s).as_ptr()) }
    }
    pub fn menu(&self, items: &[(&str, bool)]) {
        let (_strings, ptrs) = labels(items);
        unsafe { et_menu(ptrs.as_ptr(), ptrs.len() as i32) }
    }
    pub fn popup(&self, items: &[(&str, bool)], _: Option<ui::Action>) -> Option<usize> {
        let (_strings, ptrs) = labels(items);
        let checked = items.iter().map(|(_, on)| *on as c_int).collect::<Vec<_>>();
        let i = unsafe { et_popup(ptrs.as_ptr(), checked.as_ptr(), ptrs.len() as c_int) } as usize;
        (i < items.len()).then_some(i)
    }
    pub fn confirm(&self, s: &str) -> bool {
        unsafe { et_confirm(cstr(s).as_ptr()) != 0 }
    }
    pub fn hide_hud(&self) {
        unsafe { et_hud_hide() }
    }
    pub fn place_hud(&self, target: HWND, pos: Position, reduced: bool, display: Indicator<'_>) {
        if display.style == Style::Off {
            self.hide_hud();
            return;
        }
        let pos = match pos {
            Position::Bottom => 0,
            Position::Top => 1,
            Position::Corner => 2,
            Position::Pointer => 3,
        };
        let scale = unsafe { et_hud_scale(target as usize, pos) }.clamp(0.5, 4.) as f32;
        let mut c = Canvas::new(260., 100., scale);
        let enter = if !reduced && matches!(display.phase, Phase::Live | Phase::Processing) {
            1. - (1. - display.elapsed / 0.19).clamp(0., 1.).powi(3)
        } else {
            1.
        };
        let zoom = 0.9 + 0.1 * enter;
        c.scale *= zoom;
        display.paint_motion(
            &mut c,
            130. / zoom,
            (50. + 6. * (1. - enter)) / zoom,
            reduced,
        );
        let (p, w, h) = pixels(&mut c);
        unsafe { et_hud(p, w, h, target as usize, pos, (enter * 255.) as i32) }
    }
}
impl Drop for Windows {
    fn drop(&mut self) {
        unsafe { et_cleanup() }
    }
}

/// Called only by the explicit package check on a temporary CI desktop.
/// No microphone, key registration, clipboard, typing or personal settings.
pub fn check_install(mut os: Windows) -> Result<(), String> {
    let mut v = View::default();
    os.menu(&[("EasySTT", false), ("", false), ("Quit", false)]);
    os.draw(&v);
    os.show();
    os.tick_ms(40);
    let mut step = 0;
    let start = std::time::Instant::now();
    while step < 8 && start.elapsed().as_secs() < 15 {
        dispatch();
        while let Some(event) = next() {
            if !matches!(event, Event::Tick) {
                continue;
            }
            if step == 0 && !os.visible() {
                continue;
            }
            if os.hits.is_empty() {
                return Err("No active controls in the UI".into());
            }
            v.page = match step {
                0 => ui::Page::Models,
                1 => ui::Page::Practice,
                2 => ui::Page::Home,
                3 => ui::Page::Recording,
                4 => ui::Page::Speech,
                5 => ui::Page::Appearance,
                6 => ui::Page::Home,
                _ => ui::Page::General,
            };
            v.details = None;
            if step == 6 {
                v.test_text = "EasySTT перевірка · test · こんにちは\n".repeat(75);
                v.details = Some(ui::TextSource::Recent);
            }
            os.draw(&v);
            let meter = easystt::motion::Meter::demo(3.);
            os.place_hud(
                os.main,
                Position::Bottom,
                false,
                Indicator {
                    style: [Style::Pulse, Style::Ribbon, Style::Orbit][step % 3],
                    phase: Phase::Live,
                    meter: &meter,
                    elapsed: 3.,
                },
            );
            step += 1;
        }
    }
    os.hide_hud();
    os.hide();
    os.tick_ms(0);
    if step == 8 {
        println!(
            "Native UI smoke test passed, including three HUD styles and a Unicode transcript."
        );
        Ok(())
    } else {
        Err("Native UI did not paint in time".into())
    }
}
