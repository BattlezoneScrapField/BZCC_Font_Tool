//! The game's bitmap font: a `.bmf` file with the letters and a `.bm2` file
//! with their left offsets and the kerning.

use std::collections::BTreeMap;

pub const MAGIC: &[u8; 4] = b"FONT";
pub const PAIRS: usize = 256 * 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Glyph {
    /// How far the pen goes on, without `left`.
    pub advance: u8,
    /// Shift to the left of the pen: zero or less.
    pub left: i8,
    pub x: u8,
    /// Down from the top of the line.
    pub y: u8,
    pub w: u8,
    pub h: u8,
    pub pixels: Vec<u8>,
}

/// One size of a font. Letters are numbered by the Windows-1252 code page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face {
    pub height: u8,
    pub ascent: u8,
    pub descent: u8,
    pub glyphs: BTreeMap<u8, Glyph>,
    /// Pairs of letters that stand closer or wider, first letter times 256.
    pub kerning: Vec<i8>,
}

/// A picture of a line of text, one byte a pixel.
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u8>,
}

impl Face {
    /// Reads what the game reads; `None` for anything else.
    pub fn read(bmf: &[u8], bm2: &[u8]) -> Option<Face> {
        let [count, height, ascent, descent] = *bmf.strip_prefix(MAGIC)?.first_chunk()?;
        if bm2.len() != 256 + PAIRS {
            return None;
        }
        let table = bmf.get(8..8 + count as usize * 6)?;
        let mut rest = &bmf[8 + table.len()..];
        let mut glyphs = BTreeMap::new();
        for row in table.as_chunks::<6>().0 {
            let [code, advance, x, y, right, bottom] = *row;
            let ([w, h], after) = rest.split_first_chunk()?;
            let (pixels, after) = after.split_at_checked(*w as usize * *h as usize)?;
            rest = after;
            if right.checked_sub(x)? != *w || bottom.checked_sub(y)? != *h {
                return None;
            }
            let left = bm2[code as usize] as i8;
            let glyph = Glyph { advance, left, x, y, w: *w, h: *h, pixels: pixels.to_vec() };
            if glyphs.insert(code, glyph).is_some() {
                return None;
            }
        }
        let kerning = bm2[256..].iter().map(|&b| b as i8).collect();
        rest.is_empty().then_some(Face { height, ascent, descent, glyphs, kerning })
    }

    pub fn write(&self) -> (Vec<u8>, Vec<u8>) {
        let mut bmf = MAGIC.to_vec();
        bmf.extend([self.glyphs.len() as u8, self.height, self.ascent, self.descent]);
        for (code, g) in &self.glyphs {
            bmf.extend([*code, g.advance, g.x, g.y, g.x + g.w, g.y + g.h]);
        }
        for g in self.glyphs.values() {
            bmf.extend([g.w, g.h]);
            bmf.extend(&g.pixels);
        }
        let mut bm2 = vec![0; 256];
        for (code, g) in &self.glyphs {
            bm2[*code as usize] = g.left as u8;
        }
        bm2.extend(self.kerning.iter().map(|&k| k as u8));
        bm2.resize(256 + PAIRS, 0);
        (bmf, bm2)
    }

    /// The letter the game shows for a code: its own or a question mark.
    fn glyph(&self, code: u8) -> Option<&Glyph> {
        self.glyphs.get(&code).or_else(|| self.glyphs.get(&b'?'))
    }

    fn step(&self, code: u8, next: Option<&u8>) -> i32 {
        let Some(g) = self.glyph(code) else { return 0 };
        let pair = next.and_then(|n| self.kerning.get(code as usize * 256 + *n as usize));
        g.advance as i32 + g.left as i32 + pair.copied().unwrap_or(0) as i32
    }

    pub fn width(&self, text: &[u8]) -> i32 {
        text.iter().enumerate().map(|(i, &c)| self.step(c, text.get(i + 1))).sum()
    }

    /// Draws a line the way the game does.
    pub fn draw(&self, text: &[u8]) -> Mask {
        let w = (self.width(text).max(0) + 2 * self.height as i32) as usize;
        let h = self.height as usize;
        let mut mask = Mask { w, h, pixels: vec![0; w * h] };
        let mut pen = 0;
        for (i, &code) in text.iter().enumerate() {
            if let Some(g) = self.glyph(code) {
                let start = pen + g.x as i32 + g.left as i32;
                for (at, &p) in g.pixels.iter().enumerate() {
                    let x = start + (at % g.w as usize) as i32;
                    let y = g.y as usize + at / g.w as usize;
                    if (0..w as i32).contains(&x) && y < h {
                        let to = &mut mask.pixels[y * w + x as usize];
                        *to = p.max(*to);
                    }
                }
            }
            pen += self.step(code, text.get(i + 1));
        }
        mask
    }
}

/// Codes 128 to 159 of Windows-1252; zero where it has no letter.
const UPPER: [u16; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0,
    0x017D, 0, 0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A,
    0x0153, 0, 0x017E, 0x0178,
];

/// The character behind a code of the game.
pub fn letter(code: u8) -> Option<char> {
    match code {
        32..=126 | 160.. => Some(code as char),
        128..=159 => char::from_u32(UPPER[code as usize - 128] as u32).filter(|&c| c != '\0'),
        _ => None,
    }
}

/// Text in the game's codes; what it cannot show becomes a question mark.
pub fn encode(text: &str) -> Vec<u8> {
    text.chars().map(|c| (32..=255).find(|&b| letter(b) == Some(c)).unwrap_or(b'?')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Face {
        let glyph = |advance, left, x, y, w, h, pixels: &[u8]| Glyph {
            advance,
            left,
            x,
            y,
            w,
            h,
            pixels: pixels.to_vec(),
        };
        let mut kerning = vec![0; PAIRS];
        kerning[b'A' as usize * 256 + b'A' as usize] = -1;
        Face {
            height: 5,
            ascent: 4,
            descent: 1,
            glyphs: BTreeMap::from([
                (b'?', glyph(2, 0, 0, 0, 1, 1, &[128])),
                (b'A', glyph(4, -1, 1, 1, 2, 3, &[255, 0, 255, 255, 255, 0])),
            ]),
            kerning,
        }
    }

    #[test]
    fn files_come_back_as_they_were() {
        let (bmf, bm2) = sample().write();
        assert_eq!(Face::read(&bmf, &bm2), Some(sample()));
        assert_eq!(&bmf[..8], b"FONT\x02\x05\x04\x01");
        for cut in 0..bmf.len() {
            assert_eq!(Face::read(&bmf[..cut], &bm2), None, "cut at {cut}");
        }
        assert_eq!(Face::read(&[&bmf[..], b"x"].concat(), &bm2), None);
        assert_eq!(Face::read(&bmf, &bm2[1..]), None);
    }

    #[test]
    fn a_line_uses_offsets_kerning_and_the_question_mark() {
        let face = sample();
        assert_eq!(face.width(b"AA"), 5);
        assert_eq!(face.width(b"A\x01"), 5);
        let mask = face.draw(b"A");
        assert_eq!(mask.pixels[mask.w..mask.w + 2], [255, 0]);
    }

    #[test]
    fn letters_follow_windows_1252() {
        assert_eq!(encode("A€é“Ж"), [b'A', 128, 233, 147, b'?']);
        assert_eq!((letter(1), letter(127), letter(129)), (None, None, None));
    }
}
