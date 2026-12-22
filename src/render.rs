//! Turns a Windows font into fonts of the game, with FreeType.

use std::fs::File;
use std::path::Path;
use std::ptr::null_mut;

use freetype_sys::*;
use memmap2::Mmap;

use crate::face::{Face, Glyph, PAIRS, letter};
use crate::stock::Measure;

/// How the letters are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Percent of the size of the game's own letters.
    pub size: i32,
    /// Pixels between letters, added to those of the font.
    pub spacing: i32,
    /// Pixels added around every stroke.
    pub thicker: i32,
    /// Grey edges instead of hard pixels.
    pub smooth: bool,
    pub sharpen: bool,
    /// Percent.
    pub brightness: i32,
    pub contrast: i32,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            size: 100,
            spacing: 0,
            thicker: 0,
            smooth: false,
            sharpen: false,
            brightness: 100,
            contrast: 100,
        }
    }
}

/// An open font file.
pub struct Source {
    library: FT_Library,
    face: FT_Face,
    // FreeType reads from it as long as the face is open.
    _data: Mmap,
}

/// One letter as FreeType draws it.
struct Drawn {
    advance: i32,
    left: i32,
    /// Up from the line the letters stand on.
    top: i32,
    w: usize,
    h: usize,
    pixels: Vec<u8>,
}

impl Source {
    pub fn open(path: &Path, index: i32) -> Result<Source, String> {
        let data = File::open(path).and_then(|f| unsafe { Mmap::map(&f) }).map_err(|e| e.to_string())?;
        let (mut library, mut face) = (null_mut(), null_mut());
        unsafe {
            if FT_Init_FreeType(&mut library) != 0 {
                return Err("FreeType".into());
            }
            let code = FT_New_Memory_Face(library, data.as_ptr(), data.len() as _, index as _, &mut face);
            if code != 0 {
                FT_Done_FreeType(library);
                return Err(format!("FreeType {code}"));
            }
        }
        Ok(Source { library, face, _data: data })
    }

    /// How many fonts the file holds.
    pub fn count(&self) -> i32 {
        unsafe { (*self.face).num_faces }
    }

    /// Family and style: `Arial Bold`.
    pub fn name(&self) -> String {
        let text = |p: *mut std::ffi::c_char| {
            if p.is_null() {
                return String::new();
            }
            unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().trim().to_string()
        };
        let (family, style) = unsafe { (text((*self.face).family_name), text((*self.face).style_name)) };
        if style.is_empty() || style == "Regular" || family.contains(&style) {
            family
        } else {
            format!("{family} {style}")
        }
    }

    /// Only outlines can be drawn in every size, and only a font with Latin
    /// letters can show the game's texts.
    pub fn usable(&self) -> bool {
        unsafe {
            (*self.face).face_flags & FT_FACE_FLAG_SCALABLE != 0
                && ['A', 'Z', 'a', 'z', '0'].iter().all(|&c| FT_Get_Char_Index(self.face, c as _) != 0)
        }
    }

    fn set_size(&self, pixels: i32) -> Result<(), String> {
        match unsafe { FT_Set_Pixel_Sizes(self.face, 0, pixels as _) } {
            0 => Ok(()),
            code => Err(format!("FreeType {code}")),
        }
    }

    /// Draws a letter by its number inside the font.
    fn glyph(&self, index: u32, smooth: bool) -> Option<Drawn> {
        let flags = FT_LOAD_RENDER
            | if smooth { FT_LOAD_TARGET_NORMAL | FT_LOAD_NO_BITMAP } else { FT_LOAD_TARGET_MONO };
        unsafe {
            if FT_Load_Glyph(self.face, index, flags) != 0 {
                return None;
            }
            let slot = &*(*self.face).glyph;
            let bitmap = &slot.bitmap;
            let (w, h) = (bitmap.width as usize, bitmap.rows as usize);
            let mut pixels = Vec::with_capacity(w * h);
            for y in 0..h {
                let row = bitmap.buffer.offset(y as isize * bitmap.pitch as isize);
                for x in 0..w {
                    pixels.push(if bitmap.pixel_mode as u32 == FT_PIXEL_MODE_MONO {
                        if *row.add(x / 8) >> (7 - x % 8) & 1 == 1 { 255 } else { 0 }
                    } else {
                        *row.add(x)
                    });
                }
            }
            Some(Drawn {
                advance: slot.metrics.horiAdvance >> 6,
                left: slot.bitmap_left,
                top: slot.bitmap_top,
                w,
                h,
                pixels,
            })
        }
    }

    fn cap(&self, smooth: bool) -> i32 {
        let h = unsafe { FT_Get_Char_Index(self.face, 'H' as _) };
        self.glyph(h, smooth).map_or(0, |g| g.h as i32)
    }

    /// The font size at which H is as high as wanted.
    fn fit(&self, cap: i32, smooth: bool) -> Result<i32, String> {
        let unscaled = unsafe {
            let h = FT_Get_Char_Index(self.face, 'H' as _);
            let loaded = FT_Load_Glyph(self.face, h, FT_LOAD_NO_SCALE) == 0;
            if loaded {
                (*(*self.face).glyph).metrics.height as f64 / (*self.face).units_per_EM as f64
            } else {
                0.0
            }
        };
        let exact = cap as f64 / if unscaled > 0.1 { unscaled } else { 0.7 };
        let middle = exact.round() as i32;
        let mut best = (i32::MAX, f64::MAX, middle.max(1));
        for size in (middle - 3).max(1)..=middle + 3 {
            self.set_size(size)?;
            let off = ((self.cap(smooth) - cap).abs(), (size as f64 - exact).abs(), size);
            if (off.0, off.1) < (best.0, best.1) {
                best = off;
            }
        }
        Ok(best.2)
    }

    /// A font of the game in place of the one with these measures: letters as
    /// high as its own, on the same line.
    pub fn build(&self, own: Measure, look: &Look) -> Result<Face, String> {
        let cap = (own.cap as i32 * look.size + 50) / 100;
        self.build_at(self.fit(cap.max(3), look.smooth)?, own, look)
    }

    pub fn build_at(&self, size: i32, own: Measure, look: &Look) -> Result<Face, String> {
        self.set_size(size)?;
        let mut drawn: Vec<(u8, Drawn)> = Vec::new();
        for code in 1..=255 {
            let index = match letter(code) {
                // The game draws this one in place of what it does not know.
                None if code == 1 => 0,
                None => continue,
                Some(c) => match unsafe { FT_Get_Char_Index(self.face, c as _) } {
                    0 => continue,
                    index => index,
                },
            };
            if let Some(mut g) = self.glyph(index, look.smooth) {
                paint(&mut g, look);
                drawn.push((code, g));
            }
        }
        // Letters that are higher or lower than the line make the line higher.
        let ascent = drawn.iter().map(|(_, g)| g.top).fold(own.ascent as i32, i32::max);
        let below = drawn.iter().map(|(_, g)| g.h as i32 - g.top);
        let descent = below.fold(own.height as i32 - own.ascent as i32, i32::max);
        let byte = |n: i32| u8::try_from(n).map_err(|_| "too big".to_string());
        let mut face = Face {
            height: byte(ascent + descent)?,
            ascent: byte(ascent)?,
            descent: byte(descent)?,
            glyphs: Default::default(),
            kerning: vec![0; PAIRS],
        };
        for (code, g) in drawn {
            let step = (g.advance + look.spacing).max(0);
            let left = g.left.min(0);
            let x = g.left.max(0);
            byte(x + g.w as i32)?;
            face.glyphs.insert(
                code,
                Glyph {
                    advance: byte(step - left)?,
                    left: i8::try_from(left).map_err(|_| "too big")?,
                    x: byte(x)?,
                    y: byte(ascent - g.top)?,
                    w: byte(g.w as i32)?,
                    h: byte(g.h as i32)?,
                    pixels: g.pixels,
                },
            );
        }
        Ok(face)
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        unsafe {
            FT_Done_Face(self.face);
            FT_Done_FreeType(self.library);
        }
    }
}

fn paint(g: &mut Drawn, look: &Look) {
    if g.pixels.is_empty() {
        return;
    }
    for p in &mut g.pixels {
        // Empty stays empty, or a box would show around every letter.
        if *p != 0 {
            let bright = (*p as i32 * look.brightness / 100).min(255);
            *p = (128 + (bright - 128) * look.contrast / 100).clamp(0, 255) as u8;
        }
    }
    if look.sharpen {
        g.pixels = sharpen(g);
    }
    if look.thicker > 0 {
        let n = look.thicker as usize;
        g.pixels = thicken(g, n);
        g.w += 2 * n;
        g.h += 2 * n;
        g.left -= n as i32;
        g.top += n as i32;
        g.advance += 2 * n as i32;
    }
}

/// Takes from every pixel what its neighbours have.
fn sharpen(g: &Drawn) -> Vec<u8> {
    let at = |x: usize, y: usize| if x < g.w && y < g.h { g.pixels[y * g.w + x] as i32 } else { 0 };
    let mut out = Vec::with_capacity(g.pixels.len());
    for y in 0..g.h {
        for x in 0..g.w {
            // One to the left of the first column is beyond the last one.
            let near = |n: usize| [n.wrapping_sub(1), n, n + 1];
            let sum: i32 = near(y).iter().flat_map(|&v| near(x).map(|u| at(u, v))).sum();
            out.push(((at(x, y) * 34 - sum * 2 + 8) >> 4).clamp(0, 255) as u8);
        }
    }
    out
}

/// The brightest pixel of the square around each one.
fn thicken(g: &Drawn, n: usize) -> Vec<u8> {
    let (w, h) = (g.w + 2 * n, g.h + 2 * n);
    let mut out = vec![0u8; w * h];
    for y in 0..g.h {
        for x in 0..g.w {
            let p = g.pixels[y * g.w + x];
            if p != 0 {
                for row in y..=y + 2 * n {
                    for to in &mut out[row * w + x..=row * w + x + 2 * n] {
                        *to = p.max(*to);
                    }
                }
            }
        }
    }
    out
}
