//! Small Win32 host. WndProc only queues actions, so nested message loops (native
//! menus and dialogs) never create overlapping mutable references to app state.
use easystt::{
    draw::Canvas,
    motion::{Indicator, Phase, Style},
    prefs::Position,
    ui::{self, Hit, View},
    win::wide,
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Controls::{EM_LINESCROLL, EM_SETSEL},
        HiDpi::*,
        Shell::*,
        WindowsAndMessaging::*,
    },
};
const TRAY: u32 = WM_APP + 10;
const REOPEN: u32 = WM_APP + 11;
const TRAY_ACTION: u32 = WM_APP + 12;
const TRAY_RETRY: usize = 2;
const KEY_SELECT: u32 = NIN_SELECT | 1;
const CLASS: &str = "EasySTT.Desktop.1";
const FRAME: WINDOW_STYLE =
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
use super::Event;
thread_local! {
    static QUEUE:RefCell<VecDeque<Event>>=const{RefCell::new(VecDeque::new())};
    static BITMAP:RefCell<Option<Canvas>>=const{RefCell::new(None)};
    static TASKBAR:Cell<u32>=const{Cell::new(0)};
    static MODERN_TRAY:Cell<bool>=const{Cell::new(false)};
    static TRAY_PENDING:Cell<bool>=const{Cell::new(false)};
    static POINTER:Cell<bool>=const{Cell::new(false)};
    static TRANSCRIPT:Cell<HWND>=const{Cell::new(null_mut())};
    static TRANSCRIPT_DARK:Cell<bool>=const{Cell::new(false)};
}
pub fn next() -> Option<Event> {
    QUEUE.with(|q| q.borrow_mut().pop_front())
}
fn post(e: Event) {
    QUEUE.with(|q| q.borrow_mut().push_back(e))
}
// A synchronous shell callback can run inside GetMessageW without returning
// to our event loop. Post a real message so a single click wakes an idle app.
fn queue_tray(hwnd: HWND, event: u32) {
    if !TRAY_PENDING.replace(true)
        && unsafe { PostMessageW(hwnd, TRAY_ACTION, event as WPARAM, 0) } == 0
    {
        TRAY_PENDING.set(false);
    }
}
fn cursor(hand: bool) {
    POINTER.set(hand);
    unsafe {
        SetCursor(LoadCursorW(
            null_mut(),
            if hand { IDC_HAND } else { IDC_ARROW },
        ));
    }
}
fn swap(c: &mut Canvas) {
    for pixel in c.image.data_mut().as_chunks_mut::<4>().0 {
        pixel.swap(0, 2)
    }
}
fn info(c: &Canvas) -> BITMAPINFO {
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = c.image.width() as i32;
    info.bmiHeader.biHeight = -(c.image.height() as i32);
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    info
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: this is a registered window procedure; only the parameter belonging to
    // the current message is interpreted. WM_DPICHANGED's RECT is copied here.
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                BITMAP.with(|slot| {
                    if let Some(c) = slot.borrow().as_ref() {
                        let w = c.image.width();
                        let h = c.image.height();
                        SetDIBitsToDevice(
                            dc,
                            0,
                            0,
                            w,
                            h,
                            0,
                            0,
                            0,
                            h,
                            c.image.data().as_ptr().cast(),
                            &info(c),
                            DIB_RGB_COLORS,
                        );
                    }
                });
                EndPaint(hwnd, &ps);
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT if lp as HWND == TRANSCRIPT.get() && lp != 0 => {
                let dc = wp as HDC;
                let (bg, ink) = if TRANSCRIPT_DARK.get() {
                    (0x2e1f1c, 0xfbf0f0)
                } else {
                    (0xffffff, 0x331e1b)
                };
                SetTextColor(dc, ink);
                SetBkColor(dc, bg);
                SetDCBrushColor(dc, bg);
                return GetStockObject(DC_BRUSH) as LRESULT;
            }
            WM_ERASEBKGND => return 1,
            WM_CLOSE => post(Event::Close),
            WM_DESTROY => PostQuitMessage(0),
            WM_QUERYENDSESSION => return 1,
            WM_ENDSESSION if wp != 0 => {
                DestroyWindow(hwnd);
            }
            WM_SETCURSOR if lp as u16 == HTCLIENT as u16 => {
                cursor(POINTER.get());
                return 1;
            }
            WM_LBUTTONUP | WM_MOUSEMOVE => post(Event::Pointer(
                lp as i16 as i32,
                (lp >> 16) as i16 as i32,
                msg == WM_LBUTTONUP,
            )),
            WM_RBUTTONUP => post(Event::Key(2)),
            WM_MBUTTONUP => post(Event::Key(4)),
            WM_XBUTTONDOWN => return 1,
            WM_XBUTTONUP => {
                let button = (wp >> 16) as u16;
                if matches!(button, 1 | 2) {
                    post(Event::Key(4 + u32::from(button)));
                }
                return 1;
            }
            WM_MOUSEWHEEL => post(Event::Wheel((wp >> 16) as i16)),
            WM_HOTKEY => post(Event::Hotkey(wp as i32)),
            WM_SYSKEYDOWN if wp == 0x73 => return DefWindowProcW(hwnd, msg, wp, lp),
            WM_KEYDOWN | WM_SYSKEYDOWN if (lp & (1 << 30)) == 0 => {
                post(Event::Key(physical_key(wp, lp)))
            }
            WM_KEYUP | WM_SYSKEYUP => post(Event::KeyReleased(physical_key(wp, lp))),
            WM_CHAR => {
                if let Some(ch) = char::from_u32(wp as u32) {
                    post(Event::Char(ch))
                }
            }
            WM_SYSCHAR => (),
            WM_KILLFOCUS => post(Event::FocusLost),
            WM_SETTINGCHANGE | WM_THEMECHANGED => post(Event::Theme),
            WM_DPICHANGED if lp != 0 => {
                let rect = *(lp as *const RECT);
                post(Event::Resize(wp as u16 as u32, rect.left, rect.top));
            }
            WM_DISPLAYCHANGE => {
                let mut rect = RECT::default();
                GetWindowRect(hwnd, &mut rect);
                post(Event::Resize(GetDpiForWindow(hwnd), rect.left, rect.top));
            }
            WM_TIMER if wp == TRAY_RETRY => post(Event::Restored),
            WM_TIMER if wp == 1 => post(Event::Tick),
            WM_TIMER if matches!(wp as i32, easystt::win::HOTKEY | easystt::win::SECONDARY) => {
                if easystt::win::poll_shortcut(hwnd, wp as i32) {
                    post(Event::Hotkey(wp as i32));
                }
            }
            TRAY => {
                // In version 4 the upper word contains the icon ID.
                match lp as u16 as u32 {
                    NIN_SELECT | KEY_SELECT | NIN_BALLOONUSERCLICK | WM_LBUTTONUP
                    | WM_LBUTTONDBLCLK => {
                        queue_tray(hwnd, REOPEN);
                    }
                    WM_CONTEXTMENU => queue_tray(hwnd, TRAY),
                    WM_RBUTTONUP if !MODERN_TRAY.get() => queue_tray(hwnd, TRAY),
                    _ => {}
                }
            }
            TRAY_ACTION => {
                TRAY_PENDING.set(false);
                if wp as u32 == REOPEN {
                    post(Event::Open)
                } else {
                    post(Event::Tray)
                }
            }
            REOPEN => post(Event::Open),
            n if n != 0 && n == TASKBAR.get() => {
                post(Event::Restored);
                PostMessageW(hwnd, WM_NULL, 0, 0);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    0
}
fn physical_key(wp: WPARAM, lp: LPARAM) -> u32 {
    let extended = ((lp >> 24) & 1) as u32;
    match wp as u32 {
        16 => {
            if ((lp >> 16) & 255) == 0x36 {
                161
            } else {
                160
            }
        }
        17 => 162 + extended,
        18 => 164 + extended,
        other => other,
    }
}
pub fn dispatch() -> bool {
    let mut msg = MSG::default();
    unsafe {
        if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
            return false;
        }
        if msg.message == WM_KEYDOWN && msg.hwnd == TRANSCRIPT.get() && !msg.hwnd.is_null() {
            match msg.wParam {
                9 | 13 | 27 => {
                    if msg.lParam & (1 << 30) == 0 {
                        post(Event::Key(msg.wParam as u32))
                    }
                    return true;
                }
                65 if easystt::win::modifiers() == 2 => {
                    SendMessageW(msg.hwnd, EM_SETSEL, 0, -1);
                    return true;
                }
                _ => {}
            }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    true
}
pub struct Windows {
    pub main: HWND,
    hud: HWND,
    icon: HICON,
    lock: HANDLE,
    scale: f32,
    pub hits: Vec<Hit>,
    tray: bool,
    tray_label: String,
    timer: u32,
    pub hud_visible: bool,
    transcript: Option<TranscriptField>,
}
impl Windows {
    pub fn new() -> Result<Option<Self>, String> {
        unsafe {
            let lock = CreateMutexW(null(), 0, wide("Local\\EasySTT.Desktop.1").as_ptr());
            if lock.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(lock);
                for _ in 0..15 {
                    let other = FindWindowW(wide(CLASS).as_ptr(), null());
                    if !other.is_null() {
                        let mut pid = 0;
                        GetWindowThreadProcessId(other, &mut pid);
                        if pid != 0 {
                            AllowSetForegroundWindow(pid);
                        }
                        PostMessageW(other, REOPEN, 0, 0);
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(40));
                }
                return Ok(None);
            }
            let module = GetModuleHandleW(null());
            // MAKEINTRESOURCEW(1) selects the icon embedded by winresource.
            let image = LoadImageW(
                module,
                std::ptr::without_provenance(1),
                IMAGE_ICON,
                32,
                32,
                LR_SHARED,
            );
            let name = wide(CLASS);
            let wc = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: module,
                hIcon: image,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: name.as_ptr(),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            TASKBAR.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
            let hwnd = CreateWindowExW(
                0,
                name.as_ptr(),
                wide("EasySTT").as_ptr(),
                FRAME,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                920,
                622,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            if hwnd.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let hud = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST,
                wide("STATIC").as_ptr(),
                wide("EasySTT Indicator").as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            if hud.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let mut s = Self {
                main: hwnd,
                hud,
                icon: image,
                lock,
                scale: 1.,
                hits: vec![],
                timer: 0,
                tray: false,
                tray_label: String::new(),
                hud_visible: false,
                transcript: None,
            };
            s.resize(GetDpiForWindow(hwnd), None);
            Ok(Some(s))
        }
    }
    pub fn resize(&mut self, dpi: u32, point: Option<(i32, i32)>) {
        let dpi = dpi.clamp(72, 768);
        unsafe {
            let monitor = point.map_or_else(
                || MonitorFromWindow(self.main, MONITOR_DEFAULTTONEAREST),
                |(x, y)| MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST),
            );
            let (work, _) = area(monitor);
            let (ww, hh) = (work.right - work.left, work.bottom - work.top);
            let mut borders = RECT::default();
            AdjustWindowRectExForDpi(&mut borders, FRAME, 0, 0, dpi);
            let dw = borders.right - borders.left;
            let dh = borders.bottom - borders.top;
            let scale = (dpi as f32 / 96.)
                .min((ww - dw - 16) as f32 / ui::W)
                .min((hh - dh - 16) as f32 / ui::H)
                .max(0.5);
            let (w, h) = (
                (ui::W * scale).round() as i32 + dw,
                (ui::H * scale).round() as i32 + dh,
            );
            let (x, y) = point.unwrap_or((work.left + (ww - w) / 2, work.top + (hh - h) / 2));
            self.scale = scale;
            SetWindowPos(
                self.main,
                null_mut(),
                x.clamp(work.left, (work.right - w).max(work.left)),
                y.clamp(work.top, (work.bottom - h).max(work.top)),
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.main) != 0 && IsIconic(self.main) == 0 }
    }
    pub fn show(&self) {
        unsafe {
            if IsIconic(self.main) != 0 {
                ShowWindow(self.main, SW_RESTORE);
            } else if IsWindowVisible(self.main) == 0 {
                ShowWindow(self.main, SW_SHOW);
            }
            if GetForegroundWindow() != self.main {
                BringWindowToTop(self.main);
                SetForegroundWindow(self.main);
            }
            InvalidateRect(self.main, null(), 0);
        }
    }
    pub fn hide(&self) {
        if self.tray {
            unsafe {
                ShowWindow(self.main, SW_HIDE);
            }
        } else {
            unsafe {
                ShowWindow(self.main, SW_MINIMIZE);
            }
        }
    }
    pub fn can_hide(&self) -> bool {
        self.tray
    }
    pub fn draw(&mut self, v: &View) {
        let wanted = v
            .details
            .and_then(|src| v.detail_text(src).map(|text| (src, text)));
        if let Some((source, text)) = wanted {
            if self
                .transcript
                .as_ref()
                .is_none_or(|t| t.source != source || t.scale != self.scale || t.dark != v.dark())
            {
                self.transcript = None;
                self.transcript =
                    TranscriptField::new(self.main, source, text, self.scale, v.dark());
            }
        } else {
            self.transcript = None;
        }
        let (mut c, hits) = ui::render(v, self.scale);
        self.hits = hits;
        swap(&mut c);
        BITMAP.with(|bmp| *bmp.borrow_mut() = Some(c));
        unsafe {
            InvalidateRect(self.main, null(), 0);
        }
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<ui::Action> {
        let hit = self
            .hits
            .iter()
            .rev()
            .find(|h| h.contains(x as f32 / self.scale, y as f32 / self.scale));
        cursor(hit.is_some());
        hit.map(|h| h.action)
    }
    pub fn theme(&self, dark: bool) {
        let value = dark as i32;
        unsafe {
            DwmSetWindowAttribute(
                self.main,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&raw const value).cast(),
                4,
            );
        }
    }
    pub fn tick_ms(&mut self, ms: u32) {
        if ms == self.timer {
            return;
        }
        unsafe {
            if self.timer > 0 {
                KillTimer(self.main, 1);
            }
            if ms > 0 {
                SetTimer(self.main, 1, ms, None);
            }
        }
        self.timer = ms
    }
    fn tray_data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.main,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: TRAY,
            hIcon: self.icon,
            ..Default::default()
        }
    }
    pub fn tray(&mut self, label: &str, restore: bool) {
        if self.tray && !restore && label == self.tray_label {
            return;
        }
        let mut data = self.tray_data();
        data.uFlags |= NIF_SHOWTIP;
        copy_str(&mut data.szTip, label);
        unsafe {
            let updated = self.tray && !restore && Shell_NotifyIconW(NIM_MODIFY, &data) != 0;
            if !updated {
                self.tray = Shell_NotifyIconW(NIM_ADD, &data) != 0
                    || Shell_NotifyIconW(NIM_MODIFY, &data) != 0;
                if self.tray {
                    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                    MODERN_TRAY.set(Shell_NotifyIconW(NIM_SETVERSION, &data) != 0);
                }
            }
            if self.tray {
                KillTimer(self.main, TRAY_RETRY);
                label.clone_into(&mut self.tray_label);
            } else {
                // Explorer can still be starting when TaskbarCreated arrives.
                SetTimer(self.main, TRAY_RETRY, 1500, None);
            }
        }
    }
    pub fn balloon(&self, note: &str) {
        let mut data = self.tray_data();
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
        copy_str(&mut data.szInfoTitle, "EasySTT");
        copy_str(&mut data.szInfo, note);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }
    pub fn popup(&self, items: &[(&str, bool)], anchor: Option<ui::Action>) -> Option<usize> {
        let mut pt = POINT::default();
        unsafe {
            if let Some(h) = self.hits.iter().find(|h| Some(h.action) == anchor) {
                pt.x = (h.x * self.scale) as i32;
                pt.y = ((h.y + h.h) * self.scale) as i32;
                ClientToScreen(self.main, &mut pt);
            } else {
                GetCursorPos(&mut pt);
            }
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return None;
            }
            for (i, &(s, checked)) in items.iter().enumerate() {
                if s.is_empty() {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                } else {
                    let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
                    AppendMenuW(menu, flags, i + 1, wide(&s.replace('&', "&&")).as_ptr());
                }
            }
            SetForegroundWindow(self.main);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                pt.x,
                pt.y,
                0,
                self.main,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(self.main, WM_NULL, 0, 0);
            if anchor.is_none() && id <= 0 {
                Shell_NotifyIconW(NIM_SETFOCUS, &self.tray_data());
            }
            if id <= 0 { None } else { Some(id as usize - 1) }
        }
    }
    pub fn confirm(&self, s: &str) -> bool {
        unsafe {
            MessageBoxW(
                self.main,
                wide(s).as_ptr(),
                wide("EasySTT").as_ptr(),
                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
            ) == IDYES
        }
    }
    pub fn scroll_text(&self, wheel: i16) {
        if let Some(ref child) = self.transcript {
            let lines = if wheel.abs_diff(0) < 40 {
                -wheel.signum() as isize
            } else {
                -(wheel as isize) / 40
            };
            unsafe {
                SendMessageW(child.hwnd, EM_LINESCROLL, 0, lines);
            }
        }
    }
    pub fn hide_hud(&mut self) {
        if self.hud_visible {
            unsafe {
                ShowWindow(self.hud, SW_HIDE);
            }
            self.hud_visible = false
        }
    }
    pub fn place_hud(
        &mut self,
        target: HWND,
        pos: Position,
        reduced: bool,
        display: Indicator<'_>,
    ) {
        if display.style == Style::Off {
            self.hide_hud();
            return;
        }
        let mut point = POINT::default();
        let mon = unsafe {
            GetCursorPos(&mut point);
            if pos == Position::Pointer {
                MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST)
            } else {
                MonitorFromWindow(target, MONITOR_DEFAULTTONEAREST)
            }
        };
        let (work, s) = area(mon);
        let mut c = Canvas::new(260., 100., s);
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
        swap(&mut c);
        let w = c.image.width() as i32;
        let h = c.image.height() as i32;
        let gap = (16. * s) as i32;
        let (x, y) = match pos {
            Position::Pointer => (point.x - w / 2, point.y + gap),
            Position::Corner => (work.right - w - gap, work.bottom - h),
            Position::Top => ((work.left + work.right - w) / 2, work.top),
            Position::Bottom => ((work.left + work.right - w) / 2, work.bottom - h),
        };
        let target = POINT {
            x: x.clamp(work.left, (work.right - w).max(work.left)),
            y: y.clamp(work.top, (work.bottom - h).max(work.top)),
        };
        // SAFETY: a premultiplied BGRA, top-down 32-bit DIB owns the pixels passed to
        // UpdateLayeredWindow. It is deselected before releasing the GDI objects.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return;
            }
            let mut bytes = null_mut();
            let bmp = CreateDIBSection(dc, &info(&c), DIB_RGB_COLORS, &mut bytes, null_mut(), 0);
            if !bmp.is_null() && !bytes.is_null() {
                std::ptr::copy_nonoverlapping(
                    c.image.data().as_ptr(),
                    bytes.cast(),
                    c.image.data().len(),
                );
                let prev = SelectObject(dc, bmp);
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: (enter * 255.) as u8,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let ok = UpdateLayeredWindow(
                    self.hud,
                    null_mut(),
                    &target,
                    &SIZE { cx: w, cy: h },
                    dc,
                    &POINT::default(),
                    0,
                    &blend,
                    ULW_ALPHA,
                );
                if ok != 0 && !self.hud_visible {
                    ShowWindow(self.hud, SW_SHOWNOACTIVATE);
                    self.hud_visible = true;
                }
                SelectObject(dc, prev);
            }
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            DeleteDC(dc);
        }
    }
}
impl Drop for Windows {
    fn drop(&mut self) {
        self.transcript = None;
        unsafe {
            KillTimer(self.main, TRAY_RETRY);
            Shell_NotifyIconW(NIM_DELETE, &self.tray_data());
            DestroyWindow(self.hud);
            DestroyWindow(self.main);
            CloseHandle(self.lock);
        }
    }
}
fn copy_str(buf: &mut [u16], input: &str) {
    let n = buf.len().saturating_sub(1);
    for (dst, val) in buf.iter_mut().take(n).zip(input.encode_utf16()) {
        *dst = val;
    }
}
fn area(monitor: HMONITOR) -> (RECT, f32) {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut x, mut y) = (96, 96);
    unsafe {
        GetMonitorInfoW(monitor, &mut info);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    (info.rcWork, (x as f32 / 96.).clamp(0.75, 6.))
}

/// A real, read-only multiline control gives Windows users text selection, font
/// fallback and bidirectional shaping without a WebView. It exists only while
/// the user has opened the corresponding transcript.
struct TranscriptField {
    hwnd: HWND,
    font: HFONT,
    source: ui::TextSource,
    scale: f32,
    dark: bool,
}
impl TranscriptField {
    fn new(
        parent: HWND,
        source: ui::TextSource,
        text: &str,
        scale: f32,
        dark: bool,
    ) -> Option<Self> {
        let px = |v: f32| (v * scale).round() as i32;
        // SAFETY: this is a child of our own main window, created and destroyed
        // on its UI thread. The control copies its text and borrows the font.
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                null(),
                WS_CHILD
                    | WS_VSCROLL
                    | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_NOHIDESEL) as u32,
                px(138.),
                px(159.),
                px(644.),
                px(305.),
                parent,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if hwnd.is_null() {
                return None;
            }
            TRANSCRIPT.set(hwnd);
            TRANSCRIPT_DARK.set(dark);
            let font = CreateFontW(
                -px(17.),
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                OUT_DEFAULT_PRECIS.into(),
                CLIP_DEFAULT_PRECIS.into(),
                CLEARTYPE_QUALITY.into(),
                DEFAULT_PITCH.into(),
                wide("Segoe UI").as_ptr(),
            );
            let control = Self {
                hwnd,
                font,
                source,
                scale,
                dark,
            };
            if !font.is_null() {
                SendMessageW(hwnd, WM_SETFONT, font as WPARAM, 0);
            }
            let value = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
            if SetWindowTextW(hwnd, value.as_ptr()) == 0 {
                return None;
            }
            SendMessageW(hwnd, EM_SETSEL, 0, 0);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Some(control)
        }
    }
}
impl Drop for TranscriptField {
    fn drop(&mut self) {
        TRANSCRIPT.set(null_mut());
        unsafe {
            DestroyWindow(self.hwnd);
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
        }
    }
}
