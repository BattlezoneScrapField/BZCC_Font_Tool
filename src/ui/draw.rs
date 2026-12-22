//! Drawing with GDI: hard pixels, no smoothing. All sizes are in units of a
//! 96 dpi screen; the canvas scales them.

use windows_sys::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;

use crate::face::Mask;

const fn rgb(hex: u32) -> COLORREF {
    (hex & 0xFF) << 16 | (hex & 0xFF00) | hex >> 16
}

pub const BACKGROUND: COLORREF = rgb(0x1A1810);
pub const SURFACE: COLORREF = rgb(0x332E22);
pub const SURFACE_RAISED: COLORREF = rgb(0x3D372A);
pub const SURFACE_ALT: COLORREF = rgb(0x453D30);
pub const BORDER_DARK: COLORREF = rgb(0x100E08);
pub const BORDER_HIGHLIGHT: COLORREF = rgb(0xF0D060);
pub const BEVEL_LIGHT: COLORREF = rgb(0x75663D);
pub const TEXT: COLORREF = rgb(0xD4C89A);
pub const TEXT_SECONDARY: COLORREF = rgb(0x9C9371);
pub const TEXT_MUTED: COLORREF = rgb(0x6E674E);
pub const ACCENT_DEEP: COLORREF = rgb(0x004C4C);
pub const DANGER_TEXT: COLORREF = rgb(0xD66464);
pub const DEEP: COLORREF = rgb(0x14120C);
pub const WHITE: COLORREF = rgb(0xFFFFFF);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

impl Rect {
    pub fn new(l: i32, t: i32, w: i32, h: i32) -> Rect {
        Rect { l, t, r: l + w, b: t + h }
    }
    pub fn w(&self) -> i32 {
        self.r - self.l
    }
    pub fn h(&self) -> i32 {
        self.b - self.t
    }
    pub fn has(&self, (x, y): (i32, i32)) -> bool {
        x >= self.l && x < self.r && y >= self.t && y < self.b
    }
    pub fn inset(&self, n: i32) -> Rect {
        Rect { l: self.l + n, t: self.t + n, r: self.r - n, b: self.b - n }
    }
    /// Cuts a strip off and leaves the rest.
    pub fn top(&mut self, h: i32) -> Rect {
        let cut = Rect { b: self.t + h, ..*self };
        self.t += h;
        cut
    }
    pub fn bottom(&mut self, h: i32) -> Rect {
        let cut = Rect { t: self.b - h, ..*self };
        self.b -= h;
        cut
    }
    pub fn left(&mut self, w: i32) -> Rect {
        let cut = Rect { r: self.l + w, ..*self };
        self.l += w;
        cut
    }
    pub fn right(&mut self, w: i32) -> Rect {
        let cut = Rect { l: self.r - w, ..*self };
        self.r -= w;
        cut
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Font {
    Small,
    Normal,
    Bold,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
}

pub struct Fonts {
    pub dpi: i32,
    handles: [HFONT; 3],
}

impl Fonts {
    pub fn new(dpi: i32) -> Fonts {
        let make = |size: i32, weight: u32| {
            let face = crate::wide("Verdana");
            unsafe {
                CreateFontW(
                    -(size * dpi + 48) / 96,
                    0,
                    0,
                    0,
                    weight as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    OUT_DEFAULT_PRECIS as u32,
                    CLIP_DEFAULT_PRECIS as u32,
                    NONANTIALIASED_QUALITY as u32,
                    0,
                    face.as_ptr(),
                )
            }
        };
        Fonts { dpi, handles: [make(10, FW_NORMAL), make(11, FW_NORMAL), make(11, FW_BOLD)] }
    }
    pub fn get(&self, f: Font) -> HFONT {
        self.handles[f as usize]
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in self.handles {
            unsafe { DeleteObject(f) };
        }
    }
}

pub struct Canvas<'a> {
    pub dc: HDC,
    pub fonts: &'a Fonts,
}

impl Canvas<'_> {
    pub fn px(&self, n: i32) -> i32 {
        (n * self.fonts.dpi + 48).div_euclid(96)
    }
    pub fn rect(&self, r: Rect) -> RECT {
        RECT { left: self.px(r.l), top: self.px(r.t), right: self.px(r.r), bottom: self.px(r.b) }
    }

    fn fill_px(&self, r: RECT, color: COLORREF) {
        unsafe {
            SetDCBrushColor(self.dc, color);
            FillRect(self.dc, &r, GetStockObject(DC_BRUSH));
        }
    }
    pub fn fill(&self, r: Rect, color: COLORREF) {
        self.fill_px(self.rect(r), color);
    }

    fn frame_px(&self, r: RECT, width: i32, top_left: COLORREF, bottom_right: COLORREF) {
        let w = width.max(1);
        self.fill_px(RECT { bottom: r.top + w, ..r }, top_left);
        self.fill_px(RECT { right: r.left + w, ..r }, top_left);
        self.fill_px(RECT { top: r.bottom - w, ..r }, bottom_right);
        self.fill_px(RECT { left: r.right - w, ..r }, bottom_right);
    }
    pub fn raised(&self, r: Rect, face: COLORREF) {
        self.fill(r, face);
        self.frame_px(self.rect(r), self.px(2), BEVEL_LIGHT, BORDER_DARK);
    }
    pub fn sunken(&self, r: Rect, face: COLORREF) {
        self.fill(r, face);
        self.frame_px(self.rect(r), self.px(2), BORDER_DARK, BEVEL_LIGHT);
    }
    pub fn outline(&self, r: Rect, color: COLORREF) {
        self.frame_px(self.rect(r), 1, color, color);
    }

    pub fn width(&self, text: &str, font: Font) -> i32 {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE { cx: 0, cy: 0 };
        unsafe {
            SelectObject(self.dc, self.fonts.get(font));
            GetTextExtentPoint32W(self.dc, units.as_ptr(), units.len() as i32, &mut size);
        }
        (size.cx * 96 + self.fonts.dpi - 1) / self.fonts.dpi
    }

    pub fn text(&self, r: Rect, text: &str, font: Font, color: COLORREF, align: Align) {
        self.draw_text(r, text, font, color, {
            DT_SINGLELINE
                | DT_VCENTER
                | match align {
                    Align::Left => DT_LEFT | DT_END_ELLIPSIS,
                    Align::Center => DT_CENTER | DT_END_ELLIPSIS,
                }
        });
    }
    /// Several lines, broken between words.
    pub fn paragraph(&self, r: Rect, text: &str, color: COLORREF) {
        self.draw_text(r, text, Font::Normal, color, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS);
    }
    fn draw_text(&self, r: Rect, text: &str, font: Font, color: COLORREF, flags: u32) {
        if r.w() <= 0 || text.is_empty() {
            return;
        }
        let mut units: Vec<u16> = text.encode_utf16().collect();
        let mut rect = self.rect(r);
        unsafe {
            SelectObject(self.dc, self.fonts.get(font));
            SetTextColor(self.dc, color);
            SetBkMode(self.dc, TRANSPARENT as i32);
            DrawTextW(self.dc, units.as_mut_ptr(), units.len() as i32, &mut rect, flags | DT_NOPREFIX);
        }
    }

    /// A line in a font of the game, pixel for pixel. Returns its height in units.
    pub fn mask(&self, r: Rect, mask: &Mask, color: COLORREF) -> i32 {
        let r = self.rect(r);
        let w = mask.w.min((r.right - r.left).max(0) as usize);
        let h = mask.h.min((r.bottom - r.top).max(0) as usize);
        let parts = |c: COLORREF| [c >> 16, c >> 8, c].map(|c| c & 0xFF);
        let (ink, paper) = (parts(color), parts(DEEP));
        let mut data: Vec<u32> = Vec::with_capacity(w * h);
        for row in mask.pixels.chunks_exact(mask.w.max(1)).take(h) {
            data.extend(row[..w].iter().map(|&p| {
                let mix = |i: usize| (ink[i] * p as u32 + paper[i] * (255 - p as u32)) / 255;
                mix(0) | mix(1) << 8 | mix(2) << 16
            }));
        }
        if !data.is_empty() {
            unsafe {
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
                (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (w as i32, -(h as i32));
                (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
                let (w, h, bits) = (w as u32, h as u32, data.as_ptr() as *const _);
                SetDIBitsToDevice(self.dc, r.left, r.top, w, h, 0, 0, 0, h, bits, &info, DIB_RGB_COLORS);
            }
        }
        (mask.h as i32 * 96 + self.fonts.dpi - 1) / self.fonts.dpi
    }

    /// A tick made of squares inside a 13 by 13 box.
    pub fn tick(&self, r: Rect, color: COLORREF) {
        for (x, y) in [(3, 6), (4, 7), (5, 8), (6, 7), (7, 6), (8, 5), (9, 4)] {
            self.fill(Rect::new(r.l + x, r.t + y - 1, 1, 3), color);
        }
    }
}
