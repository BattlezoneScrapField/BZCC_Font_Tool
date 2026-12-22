//! The fonts that come with the game: how big they are and where they are used.

#[path = "stock_table.rs"]
mod table;

use table::{BGMM, DS, DSM};

/// Sizes of one font file of the game, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measure {
    pub height: u8,
    pub ascent: u8,
    /// Height of the letter H.
    pub cap: u8,
    /// Width of the letters a to z in a row.
    pub width: u16,
}

/// Names of the files are `<face>_<size>.bmf`, with sizes from 6 up.
pub const FACES: [(&str, &str, &[Measure]); 3] =
    [("bgmm", "BGMM", &BGMM), ("ds", "DS", &DS), ("dsm", "DSM", &DSM)];
const FIRST: usize = 6;

pub fn sizes(table: &[Measure]) -> impl Iterator<Item = usize> {
    FIRST..FIRST + table.len()
}

/// What a file is measured by. A font of some mod is taken for `bgmm`, and a
/// size the game does not have for the nearest one.
pub fn measure(face: &str, size: usize) -> Measure {
    let table = FACES.iter().find(|f| f.0.eq_ignore_ascii_case(face)).map_or(FACES[0].2, |f| f.2);
    table[size.clamp(FIRST, FIRST + table.len() - 1) - FIRST]
}

/// A font the interface asks for by its use, and the file behind it.
pub struct Role {
    pub name: &'static str,
    pub face: &'static str,
    first: usize,
    step: usize,
}

/// `bzgame_init.cfg` of the game.
pub const ROLES: [Role; 5] = [
    Role { name: "LARGE", face: "bgmm", first: 12, step: 6 },
    Role { name: "MEDIUM", face: "bgmm", first: 10, step: 5 },
    Role { name: "SYSTEM", face: "bgmm", first: 8, step: 4 },
    Role { name: "SMALL", face: "bgmm", first: 8, step: 4 },
    Role { name: "TINY", face: "ds", first: 6, step: 4 },
];
/// HUD scale 1.0 to 5.0 by halves.
pub const SCALES: usize = 9;

impl Role {
    pub fn size(&self, scale: usize) -> usize {
        self.first + self.step * scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_has_a_file_at_every_scale() {
        for role in &ROLES {
            let table = FACES.iter().find(|f| f.0 == role.face).unwrap().2;
            assert!((0..SCALES).all(|s| sizes(table).any(|n| n == role.size(s))), "{}", role.name);
        }
        assert_eq!(measure("DS", 6), DS[0]);
        assert_eq!(measure("some_mod", 16), BGMM[10]);
        assert_eq!(measure("ds", 200), DS[DS.len() - 1]);
    }
}
