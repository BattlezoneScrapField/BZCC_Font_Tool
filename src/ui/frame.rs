//! Widgets. Every repaint draws them anew and remembers where they are, so a
//! click or a key only has to look up what lies there.

use super::app::{Act, Field, Knob};
use super::draw::*;

pub struct Hot {
    pub rect: Rect,
    pub act: Act,
    pub hint: String,
    pub off: bool,
}

pub struct ListArea {
    pub rect: Rect,
    pub rows: usize,
    pub visible: usize,
    pub track: Rect,
    pub thumb: Rect,
}

/// What outlives a repaint.
#[derive(Default)]
pub struct State {
    pub scroll: usize,
    pub focus: Option<Act>,
    /// The focus frame is drawn only for people who use the keyboard.
    pub keyboard: bool,
    pub pressed: Option<Act>,
    pub mouse: (i32, i32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Normal,
    /// The main action of a page.
    Primary,
    /// A choice that is active now.
    On,
}

pub struct Frame<'a> {
    pub c: Canvas<'a>,
    pub st: &'a mut State,
    pub hots: Vec<Hot>,
    pub list: Option<ListArea>,
}

pub const ROW: i32 = 18;
pub const BUTTON: i32 = 20;
pub const PRIMARY: i32 = 24;
pub const GAP: i32 = 4;
const BAR: i32 = 14;

impl Frame<'_> {
    pub fn hot(&mut self, rect: Rect, act: Act, hint: &str, off: bool) {
        if self.st.keyboard && self.st.focus.as_ref() == Some(&act) {
            self.c.outline(rect.inset(2), BORDER_HIGHLIGHT);
        }
        self.hots.push(Hot { rect, act, hint: hint.into(), off });
    }

    fn down(&self, r: Rect, act: &Act) -> bool {
        self.st.pressed.as_ref() == Some(act) && r.has(self.st.mouse)
    }

    pub fn button(&mut self, r: Rect, label: &str, act: Act, look: Look, hint: &str, off: bool) {
        let down = !off && self.down(r, &act);
        let color = match look {
            _ if off => TEXT_MUTED,
            Look::Normal => TEXT,
            Look::Primary | Look::On => BORDER_HIGHLIGHT,
        };
        let font = if look == Look::Primary { Font::Bold } else { Font::Normal };
        if down || look == Look::On {
            self.c.sunken(r, if look == Look::On { ACCENT_DEEP } else { SURFACE });
        } else {
            self.c.raised(r, if look == Look::Primary { SURFACE_ALT } else { SURFACE_RAISED });
        }
        let shift = down as i32;
        let inner = Rect { l: r.l + 4 + shift, t: r.t + shift, r: r.r - 4 + shift, b: r.b + shift };
        self.c.text(inner, label, font, color, Align::Center);
        self.hot(r, act, hint, off);
    }

    pub fn button_width(&self, label: &str, look: Look) -> i32 {
        self.c.width(label, if look == Look::Primary { Font::Bold } else { Font::Normal }) + 18
    }

    /// A button as wide as its text, cut from the left of the strip.
    pub fn put(&mut self, line: &mut Rect, label: &str, act: Act, look: Look, hint: &str, off: bool) {
        let w = self.button_width(label, look);
        let r = line.left(w);
        line.l += GAP;
        self.button(r, label, act, look, hint, off);
    }

    pub fn tick_box(&mut self, r: Rect, on: bool, off: bool) {
        let r = Rect::new(r.l, r.t + (r.h() - 13) / 2, 13, 13);
        self.c.sunken(r, DEEP);
        if on {
            self.c.tick(r, if off { TEXT_MUTED } else { BORDER_HIGHLIGHT });
        }
    }

    /// A tick box with its text, cut from the left of the strip.
    pub fn check(&mut self, line: &mut Rect, label: &str, on: bool, act: Act, hint: &str, off: bool) {
        let w = self.c.width(label, Font::Normal) + 26;
        let mut r = line.left(w);
        line.l += GAP;
        let whole = r;
        self.tick_box(r.left(18), on, off);
        self.c.text(r, label, Font::Normal, if off { TEXT_MUTED } else { TEXT }, Align::Left);
        self.hot(whole, act, hint, off);
    }

    /// `− 24 +`. The number itself sets the usual value again, the wheel turns it.
    pub fn stepper(&mut self, r: Rect, text: &str, knob: Knob, hint: &str, off: bool) {
        let mut value = r;
        self.button(value.left(BUTTON), "−", Act::Step(knob, -1), Look::Normal, hint, off);
        self.button(value.right(BUTTON), "+", Act::Step(knob, 1), Look::Normal, hint, off);
        self.c.sunken(value, DEEP);
        self.c.text(value, text, Font::Normal, if off { TEXT_MUTED } else { TEXT }, Align::Center);
        self.hot(value, Act::Step(knob, 0), hint, off);
    }

    /// A line of text that can be typed into.
    pub fn field(&mut self, r: Rect, text: &str, empty: &str, field: Field, active: bool, hint: &str) {
        self.c.sunken(r, DEEP);
        let mut inner = Rect { l: r.l + 6, t: r.t + 2, r: r.r - 6, b: r.b - 2 };
        // The end stays in sight, because that is where one types.
        let mut shown = text;
        while self.c.width(shown, Font::Normal) > inner.w() - 4 {
            let mut rest = shown.chars();
            rest.next();
            shown = rest.as_str();
        }
        if active {
            let x = inner.l + self.c.width(shown, Font::Normal);
            self.c.fill(Rect::new(x + 1, r.t + 4, 1, r.h() - 8), BORDER_HIGHLIGHT);
            inner.l += if text.is_empty() { 4 } else { 0 };
        }
        let (words, color) = if text.is_empty() { (empty, TEXT_MUTED) } else { (shown, TEXT) };
        self.c.text(inner, words, Font::Normal, color, Align::Left);
        self.hot(r, Act::Field(field), hint, false);
    }

    /// A sunken box with rows. Only whole rows are shown.
    pub fn list(
        &mut self,
        r: Rect,
        rows: usize,
        height: i32,
        empty: &str,
        mut draw: impl FnMut(&mut Frame, usize, Rect),
    ) {
        self.c.sunken(r, DEEP);
        let mut inner = r.inset(2);
        let visible = (inner.h() / height).max(1) as usize;
        let last = rows.saturating_sub(visible);
        self.st.scroll = self.st.scroll.min(last);
        let first = self.st.scroll;
        if rows == 0 {
            self.c.paragraph(inner.inset(6), empty, TEXT_MUTED);
        }
        let (mut track, mut thumb) = (Rect::default(), Rect::default());
        if last > 0 {
            track = inner.right(BAR);
            self.c.fill(track, BACKGROUND);
            let size = (track.h() * visible as i32 / rows as i32).max(20);
            let top = (track.h() - size) as i64 * first as i64 / last as i64;
            thumb = Rect::new(track.l, track.t + top as i32, BAR, size);
            self.c.raised(thumb, SURFACE_RAISED);
        }
        for i in first..rows.min(first + visible) {
            let row = inner.top(height);
            draw(self, i, row);
        }
        self.list = Some(ListArea { rect: r, rows, visible, track, thumb });
    }
}
