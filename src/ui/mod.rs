//! The window: messages, keyboard, mouse.

pub mod app;
mod dialog;
mod draw;
mod frame;
#[cfg(test)]
mod tests;
mod view;

use std::cell::RefCell;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::settings::Settings;
use crate::{game, library, wide};
use app::{Act, App, Later};
use draw::{Canvas, Fonts, Rect};
use frame::{Frame, Hot, ListArea, State};

const NAME: &str = "BZCC Font Tool";
const MIN: (i32, i32) = (760, 540);
const USUAL: (i32, i32) = (900, 640);

struct Shell {
    app: App,
    st: State,
    fonts: Fonts,
    hots: Vec<Hot>,
    list: Option<ListArea>,
    hover: Option<usize>,
    /// Where the scroll bar was taken when it is held.
    drag: Option<i32>,
    /// Parts of a step of a fine mouse wheel.
    wheel: i32,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

/// Runs with the state of the window, or not at all when it is in use: Windows
/// sends some messages from inside of calls made here.
fn with<R>(f: impl FnOnce(&mut Shell) -> R) -> Option<R> {
    SHELL.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

pub fn run() {
    let settings = Settings::load();
    let place = settings.window;
    let app = App::new(settings, library::list(), game::documents(), game::installed_game());
    unsafe {
        let instance = GetModuleHandleW(null());
        let name = wide(NAME);
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(procedure);
        wc.hInstance = instance;
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hIcon = LoadIconW(instance, 1 as _);
        wc.lpszClassName = name.as_ptr();
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            name.as_ptr(),
            name.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            USUAL.0,
            USUAL.1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        let square = DWMWCP_DONOTROUND;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &raw const square as *const _, 4);
        let edge = draw::BORDER_DARK;
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR as u32, &raw const edge as *const _, 4);
        DragAcceptFiles(hwnd, 1);
        let dpi = GetDpiForWindow(hwnd) as i32;
        put(hwnd, place, dpi);
        let mut shell = Shell::new(app, dpi);
        shell.show_chosen();
        SHELL.with(|s| *s.borrow_mut() = Some(shell));
        ShowWindow(hwnd, SW_SHOW);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Where the window was, if that is still on a screen.
unsafe fn put(hwnd: HWND, saved: Option<[i32; 4]>, dpi: i32) {
    unsafe {
        let (w, h) = (USUAL.0 * dpi / 96, USUAL.1 * dpi / 96);
        if let Some([x, y, w, h]) = saved {
            let r = RECT { left: x, top: y, right: x.saturating_add(w), bottom: y.saturating_add(h) };
            if !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null() {
                SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_FRAMECHANGED);
                return;
            }
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY), &mut info);
        let a = info.rcWork;
        let (x, y) = ((a.left + a.right - w) / 2, (a.top + a.bottom - h) / 2);
        SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_FRAMECHANGED);
    }
}

fn remember(hwnd: HWND) {
    unsafe {
        let mut p: WINDOWPLACEMENT = std::mem::zeroed();
        p.length = size_of::<WINDOWPLACEMENT>() as u32;
        let mut now: RECT = std::mem::zeroed();
        let known = GetWindowPlacement(hwnd, &mut p) != 0 && GetWindowRect(hwnd, &mut now) != 0;
        let r = if IsZoomed(hwnd) != 0 || IsIconic(hwnd) != 0 { p.rcNormalPosition } else { now };
        with(|s| {
            if known {
                s.app.settings.window = Some([r.left, r.top, r.right - r.left, r.bottom - r.top]);
            }
            s.app.settings.save();
        });
    }
}

// ---- Input --------------------------------------------------------------

fn repaint(hwnd: HWND) {
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

/// Does what a button says, then whatever needs the state to be free.
fn perform(hwnd: HWND, act: Act) {
    if matches!(act, Act::Install | Act::Yes) {
        unsafe { SetCursor(LoadCursorW(null_mut(), IDC_WAIT)) };
    }
    let later = with(|s| s.app.act(act)).flatten();
    match later {
        None => {}
        Some(Later::Minimize) => unsafe { _ = ShowWindow(hwnd, SW_MINIMIZE) },
        Some(Later::Maximize) => unsafe {
            ShowWindow(hwnd, if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE });
        },
        Some(Later::Close) => unsafe { _ = PostMessageW(hwnd, WM_CLOSE, 0, 0) },
        Some(Later::Pick(ask)) => {
            if let Some(path) = dialog::pick(hwnd, ask) {
                with(|s| s.open(&path));
            }
        }
    }
    repaint(hwnd);
}

fn mouse(l: LPARAM) -> (i32, i32) {
    ((l & 0xFFFF) as i16 as i32, (l >> 16 & 0xFFFF) as i16 as i32)
}

impl Shell {
    fn new(app: App, dpi: i32) -> Shell {
        Shell {
            app,
            st: State { mouse: (-1, -1), ..State::default() },
            fonts: Fonts::new(dpi),
            hots: Vec::new(),
            list: None,
            hover: None,
            drag: None,
            wheel: 0,
        }
    }

    fn unscale(&self, (x, y): (i32, i32)) -> (i32, i32) {
        ((x * 96).div_euclid(self.fonts.dpi), (y * 96).div_euclid(self.fonts.dpi))
    }

    fn under_mouse(&self) -> Option<usize> {
        self.hots.iter().rposition(|h| h.rect.has(self.st.mouse))
    }

    fn visible(&self) -> usize {
        self.list.as_ref().map_or(20, |a| a.visible)
    }

    /// Scrolls the list so that the chosen font is in sight.
    fn show_chosen(&mut self) {
        let Some(row) = self.app.row() else {
            self.st.scroll = 0;
            return;
        };
        let visible = self.visible();
        if row < self.st.scroll || row >= self.st.scroll + visible {
            self.st.scroll = row.saturating_sub(visible / 2);
        }
    }

    fn open(&mut self, path: &std::path::Path) {
        self.app.open(path);
        self.show_chosen();
    }

    fn drag_to(&mut self, y: i32) {
        let (Some(offset), Some(a)) = (self.drag, &self.list) else { return };
        let room = (a.track.h() - a.thumb.h()).max(1);
        let last = a.rows.saturating_sub(a.visible) as i32;
        let top = (y - offset - a.track.t).clamp(0, room);
        self.st.scroll = ((top * last + room / 2) / room) as usize;
    }

    fn scroll(&mut self, by: i32) {
        let Some(a) = &self.list else { return };
        let last = a.rows.saturating_sub(a.visible) as i32;
        self.st.scroll = (self.st.scroll as i32 + by).clamp(0, last) as usize;
    }

    fn turn(&mut self, at: (i32, i32), delta: i32) -> Option<Act> {
        self.wheel += delta;
        let steps = self.wheel / 120;
        self.wheel %= 120;
        if self.list.as_ref().is_some_and(|a| a.rect.has(at)) {
            self.scroll(-steps * 3);
            return None;
        }
        let hot = self.hots.iter().rfind(|h| h.rect.has(at) && !h.off)?;
        match hot.act {
            Act::Step(knob, _) if steps != 0 => Some(Act::Step(knob, steps.signum())),
            _ => None,
        }
    }

    fn mouse_down(&mut self, x: i32, y: i32) {
        self.st.mouse = self.unscale((x, y));
        self.st.keyboard = false;
        let m = self.st.mouse;
        if let Some(a) = self.list.as_ref().filter(|a| a.track.w() > 0 && a.track.has(m)) {
            let (thumb, visible) = (a.thumb, a.visible as i32);
            if thumb.has(m) {
                self.drag = Some(m.1 - thumb.t);
            } else {
                self.scroll(if m.1 < thumb.t { -visible } else { visible });
            }
            return;
        }
        if let Some(h) = self.under_mouse().map(|i| &self.hots[i])
            && !h.off
        {
            self.st.pressed = Some(h.act);
            self.st.focus = Some(h.act);
        }
    }

    fn mouse_up(&mut self, x: i32, y: i32) -> Option<Act> {
        self.st.mouse = self.unscale((x, y));
        self.drag = None;
        let pressed = self.st.pressed.take()?;
        let h = &self.hots[self.under_mouse()?];
        (h.act == pressed && !h.off).then_some(pressed)
    }

    /// The next thing that can have the focus. The list has the arrows.
    fn next_focus(&mut self, back: bool) {
        let stops: Vec<Act> =
            self.hots.iter().filter(|h| !h.off && !matches!(h.act, Act::Row(_))).map(|h| h.act).collect();
        let n = stops.len();
        if n == 0 {
            return;
        }
        let next = match (stops.iter().position(|a| Some(a) == self.st.focus.as_ref()), back) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        self.st.focus = Some(stops[next]);
        self.st.keyboard = true;
        if let Act::Field(field) = stops[next] {
            self.app.typing = field;
        }
    }

    fn key(&mut self, key: u16) -> Option<Act> {
        let shift = unsafe { GetKeyState(VK_SHIFT as i32) < 0 };
        let page = self.visible() as i32;
        let by = match key {
            VK_UP => -1,
            VK_DOWN => 1,
            VK_PRIOR => -page,
            VK_NEXT => page,
            VK_HOME => i32::MIN / 2,
            VK_END => i32::MAX / 2,
            VK_TAB => {
                self.next_focus(shift);
                return None;
            }
            VK_RETURN => {
                let focus = self.st.focus.filter(|_| self.st.keyboard)?;
                return self.hots.iter().any(|h| h.act == focus && !h.off).then_some(focus);
            }
            VK_ESCAPE if self.app.modal.is_some() => return Some(Act::No),
            VK_ESCAPE => {
                self.app.search.clear();
                self.app.filter();
                self.show_chosen();
                return None;
            }
            _ => return None,
        };
        if self.app.modal.is_none() {
            self.app.go(by);
            self.show_chosen();
        }
        None
    }

    fn type_in(&mut self, c: char) {
        if self.app.modal.is_none() {
            self.app.type_in(c);
            if self.app.typing == app::Field::Search {
                self.st.scroll = 0;
            }
        }
    }

    fn paint(&mut self, dc: HDC, w: i32, h: i32, maximized: bool) {
        let all = Rect::new(0, 0, w * 96 / self.fonts.dpi, h * 96 / self.fonts.dpi);
        let canvas = Canvas { dc, fonts: &self.fonts };
        let mut f = Frame { c: canvas, st: &mut self.st, hots: Vec::new(), list: None };
        view::window(&mut f, &self.app, all, maximized);
        (self.hots, self.list) = (f.hots, f.list);
        self.hover = self.under_mouse();
    }
}

unsafe fn on_paint(hwnd: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut r);
        let (w, h) = (r.right.max(1), r.bottom.max(1));
        let memory = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, w, h);
        let before = SelectObject(memory, bitmap);
        let zoomed = IsZoomed(hwnd) != 0;
        if with(|s| s.paint(memory, w, h, zoomed)).is_some() {
            BitBlt(dc, 0, 0, w, h, memory, 0, 0, SRCCOPY);
        }
        SelectObject(memory, before);
        DeleteObject(bitmap);
        DeleteDC(memory);
        EndPaint(hwnd, &ps);
    }
}

/// The window has no system frame, so its edges and title are found by hand.
unsafe fn hit_test(hwnd: HWND, l: LPARAM) -> LRESULT {
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        let (x, y) = mouse(l);
        let dpi = GetDpiForWindow(hwnd) as i32;
        let edge = 6 * dpi / 96;
        if IsZoomed(hwnd) == 0 {
            let side = |low: bool, high: bool| {
                if low {
                    0
                } else if high {
                    2
                } else {
                    1
                }
            };
            let column = side(x < r.left + edge, x >= r.right - edge);
            let row = side(y < r.top + edge / 2, y >= r.bottom - edge);
            let codes = [
                [HTTOPLEFT, HTTOP, HTTOPRIGHT],
                [HTLEFT, HTCLIENT, HTRIGHT],
                [HTBOTTOMLEFT, HTBOTTOM, HTBOTTOMRIGHT],
            ];
            let code = codes[row][column];
            if code != HTCLIENT {
                return code as LRESULT;
            }
        }
        let title = view::TITLE * dpi / 96;
        let buttons = view::TITLE_BUTTONS * dpi / 96;
        if y < r.top + title && x < r.right - buttons { HTCAPTION as LRESULT } else { HTCLIENT as LRESULT }
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCCALCSIZE if w != 0 => {
                if IsZoomed(hwnd) != 0 {
                    // A maximized window reaches beyond the screen by its frame.
                    let p = &mut *(l as *mut NCCALCSIZE_PARAMS);
                    let mut info: MONITORINFO = std::mem::zeroed();
                    info.cbSize = size_of::<MONITORINFO>() as u32;
                    GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
                    p.rgrc[0] = info.rcWork;
                }
                0
            }
            WM_NCHITTEST => hit_test(hwnd, l),
            // The system would paint its own frame over the title.
            WM_NCACTIVATE => 1,
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                on_paint(hwnd);
                0
            }
            WM_GETMINMAXINFO => {
                let dpi = GetDpiForWindow(hwnd) as i32;
                let info = &mut *(l as *mut MINMAXINFO);
                info.ptMinTrackSize = POINT { x: MIN.0 * dpi / 96, y: MIN.1 * dpi / 96 };
                0
            }
            WM_SIZE => {
                repaint(hwnd);
                0
            }
            WM_DPICHANGED => {
                let r = &*(l as *const RECT);
                with(|s| s.fonts = Fonts::new((w & 0xFFFF) as i32));
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                repaint(hwnd);
                0
            }
            WM_MOUSEMOVE => {
                let changed = with(|s| {
                    let (x, y) = mouse(l);
                    s.st.mouse = s.unscale((x, y));
                    if s.drag.is_some() {
                        let y = s.st.mouse.1;
                        s.drag_to(y);
                        return true;
                    }
                    s.under_mouse() != s.hover
                });
                if changed == Some(true) {
                    repaint(hwnd);
                }
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                0
            }
            WM_MOUSELEAVE => {
                with(|s| s.st.mouse = (-1, -1));
                repaint(hwnd);
                0
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(hwnd);
                let (x, y) = mouse(l);
                with(|s| s.mouse_down(x, y));
                repaint(hwnd);
                0
            }
            WM_LBUTTONUP => {
                let (x, y) = mouse(l);
                let act = with(|s| s.mouse_up(x, y)).flatten();
                // Only now: this sends WM_CAPTURECHANGED, which forgets the press.
                ReleaseCapture();
                repaint(hwnd);
                if let Some(act) = act {
                    perform(hwnd, act);
                }
                0
            }
            WM_CAPTURECHANGED => {
                with(|s| {
                    s.drag = None;
                    s.st.pressed = None;
                });
                repaint(hwnd);
                0
            }
            WM_MOUSEWHEEL => {
                let mut p = POINT { x: mouse(l).0, y: mouse(l).1 };
                ScreenToClient(hwnd, &mut p);
                let act = with(|s| {
                    let at = s.unscale((p.x, p.y));
                    s.turn(at, (w >> 16) as i16 as i32)
                });
                if let Some(act) = act.flatten() {
                    perform(hwnd, act);
                }
                repaint(hwnd);
                0
            }
            WM_KEYDOWN => {
                let act = with(|s| s.key(w as u16)).flatten();
                repaint(hwnd);
                if let Some(act) = act {
                    perform(hwnd, act);
                }
                0
            }
            WM_CHAR => {
                if let Some(c) = char::from_u32(w as u32) {
                    with(|s| s.type_in(c));
                    repaint(hwnd);
                }
                0
            }
            WM_DROPFILES => {
                let path = dialog::dropped(w as HDROP);
                with(|s| s.open(&path));
                repaint(hwnd);
                0
            }
            WM_CLOSE => {
                remember(hwnd);
                DestroyWindow(hwnd);
                0
            }
            // Windows is shutting down.
            WM_ENDSESSION if w != 0 => {
                remember(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
