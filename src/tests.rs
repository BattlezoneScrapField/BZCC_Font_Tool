//! Fonts from beginning to end: drawn, put into a game folder, taken out.

use std::fs;
use std::path::{Path, PathBuf};

use crate::face::{Face, encode, letter};
use crate::render::{Look, Source};
use crate::stock::{FACES, measure, sizes};
use crate::{game, library};

/// Verdana comes with every Windows.
fn verdana() -> Source {
    let path = PathBuf::from(std::env::var_os("WINDIR").unwrap()).join(r"Fonts\verdana.ttf");
    Source::open(&path, 0).unwrap()
}

/// An empty folder of its own for a test.
pub fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("bzcc-font-tool-{}-{name}", std::process::id()));
    _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn read(path: &Path) -> Face {
    Face::read(&fs::read(path).unwrap(), &fs::read(path.with_extension("bm2")).unwrap()).unwrap()
}

#[test]
fn letters_stand_where_those_of_the_game_stood() {
    let font = verdana();
    for look in [Look::default(), Look { smooth: true, ..Look::default() }] {
        for (face, _, table) in FACES {
            for size in sizes(table) {
                let own = measure(face, size);
                let new = font.build(own, &look).unwrap();
                let h = &new.glyphs[&b'H'];
                let place = format!("{face}_{size}");
                assert!(
                    (h.h as i32 - own.cap as i32).abs() <= 1,
                    "{place}: H is {} high, not {}",
                    h.h,
                    own.cap
                );
                assert_eq!(h.y + h.h, new.ascent, "{place}: on the line");
                assert!(new.ascent >= own.ascent && new.height >= own.height, "{place}");
                assert!(
                    new.ascent - own.ascent <= 2 + own.cap / 4,
                    "{place}: line moved from {} to {}",
                    own.ascent,
                    new.ascent
                );
                assert!(new.glyphs.values().all(|g| g.y + g.h <= new.height), "{place}: inside of the line");
                let (bmf, bm2) = new.write();
                assert_eq!(Face::read(&bmf, &bm2).unwrap().glyphs, new.glyphs, "{place}");
            }
        }
    }
}

#[test]
fn a_font_has_every_letter_of_the_game() {
    let face = verdana().build(measure("bgmm", 16), &Look::default()).unwrap();
    let wanted: Vec<u8> = (1..=255).filter(|&c| c == 1 || letter(c).is_some()).collect();
    assert_eq!(face.glyphs.keys().copied().collect::<Vec<_>>(), wanted);
    assert!(face.glyphs.values().all(|g| g.pixels.iter().all(|&p| p == 0 || p == 255)), "hard pixels");
}

#[test]
fn the_look_does_what_it_says() {
    let font = verdana();
    let own = measure("bgmm", 24);
    let make = |look: Look| font.build(own, &look).unwrap();
    let usual = make(Look::default());
    let text = encode("Battlezone");
    let width = |f: &Face| f.width(&text);
    assert_eq!(width(&make(Look { spacing: 2, ..Look::default() })), width(&usual) + 20);
    let close = make(Look { spacing: -10, ..Look::default() });
    assert!((0..=255).all(|c| close.width(&[c]) >= 0), "the pen never goes back");

    // Thicker strokes keep the holes of the letters and the gaps between them.
    let thick = make(Look { thicker: 1, ..Look::default() });
    let (l, o) = (&usual.glyphs[&b'l'], &usual.glyphs[&b'O']);
    let (thick_l, thick_o) = (&thick.glyphs[&b'l'], &thick.glyphs[&b'O']);
    assert_eq!((thick_l.w, thick_l.h), (l.w + 2, l.h + 2));
    assert!(thick_l.pixels.iter().all(|&p| p == 255));
    let middle = thick_o.h as usize / 2 * thick_o.w as usize + thick_o.w as usize / 2;
    assert!(o.w > 6 && thick_o.pixels[middle] == 0);
    assert_eq!(width(&thick), width(&usual) + 20);

    // Less contrast paints no box around a letter.
    let smooth = Look { smooth: true, ..Look::default() };
    let (plain, soft) = (make(smooth), make(Look { contrast: 50, ..smooth }));
    for (code, g) in &plain.glyphs {
        let empty = |g: &crate::face::Glyph| g.pixels.iter().map(|&p| p == 0).collect::<Vec<_>>();
        assert_eq!(empty(g), empty(&soft.glyphs[code]), "{code}");
    }
    let sum = |f: &Face| f.glyphs.values().flat_map(|g| &g.pixels).map(|&p| p as u64).sum::<u64>();
    assert!(sum(&make(Look { brightness: 50, ..Look::default() })) < sum(&usual) * 6 / 10);
    assert!(make(Look { sharpen: true, ..smooth }) != plain);
    let big = make(Look { size: 200, ..Look::default() });
    assert_eq!(big.glyphs[&b'H'].h, own.cap * 2);
}

#[test]
fn every_font_of_this_computer_can_be_drawn() {
    let fonts = library::list();
    assert!(fonts.iter().any(|f| f.name == "Verdana Bold"), "bold is its own font");
    assert!(!fonts.iter().any(|f| f.name.contains("Wingdings")), "no fonts without letters");
    for f in &fonts {
        let source = Source::open(&f.path, f.index).unwrap();
        for smooth in [false, true] {
            source
                .build(measure("bgmm", 20), &Look { smooth, ..Look::default() })
                .unwrap_or_else(|e| panic!("{}: {e}", f.name));
        }
    }
}

#[test]
fn into_the_game_and_out_again() {
    let docs = folder("install");
    let other = docs.join("addon/My mod/readme.txt");
    fs::create_dir_all(other.parent().unwrap()).unwrap();
    fs::write(&other, "mine").unwrap();
    let font = verdana();
    assert_eq!(game::in_game(&docs), None);
    assert_eq!(game::install(&docs, &font, &Look::default(), "Verdana"), Ok(150));
    assert_eq!(game::in_game(&docs).as_deref(), Some("Verdana"));
    let file = docs.join("addon/BZCC Font Tool/interface/Fonts/BGMM/bgmm_16.bmf");
    let first = read(&file);
    // Once more with another look: replaced whole, nothing left beside it.
    assert_eq!(game::install(&docs, &font, &Look { size: 150, ..Look::default() }, "Big"), Ok(150));
    assert_eq!(game::in_game(&docs).as_deref(), Some("Big"));
    assert!(read(&file) != first);
    assert_eq!(fs::read_dir(&docs).unwrap().count(), 1, "only the addon folder");
    game::remove(&docs).unwrap();
    assert_eq!(game::in_game(&docs), None);
    assert!(!docs.join("addon/BZCC Font Tool").exists());
    assert_eq!(fs::read_to_string(&other).unwrap(), "mine");
    game::remove(&docs).unwrap();

    // The game takes no name twice, so another mod's fonts come first.
    let taken = docs.join("addon/My mod/Fonts/BGMM_16.BMF");
    fs::create_dir_all(taken.parent().unwrap()).unwrap();
    fs::write(&taken, "FONT").unwrap();
    let error = game::install(&docs, &font, &Look::default(), "Verdana").unwrap_err();
    assert!(error.contains("My mod"), "{error}");
    fs::remove_file(&taken).unwrap();

    // A folder of the same name that somebody else made is left alone.
    let foreign = docs.join("addon/BZCC Font Tool/keep.txt");
    fs::create_dir_all(foreign.parent().unwrap()).unwrap();
    fs::write(&foreign, "keep").unwrap();
    assert!(game::install(&docs, &font, &Look::default(), "Verdana").is_err());
    game::remove(&docs).unwrap();
    assert_eq!(fs::read_to_string(&foreign).unwrap(), "keep");
    fs::remove_dir_all(docs).unwrap();
}

#[test]
fn a_mod_gets_new_fonts_and_its_old_ones_back() {
    let root = folder("mod");
    let (fonts, copies) = (root.join("My mod/interface/Fonts"), root.join("copies"));
    fs::create_dir_all(&fonts).unwrap();
    let font = verdana();
    let (bmf, bm2) = font.build(measure("ds", 12), &Look { size: 60, ..Look::default() }).unwrap().write();
    fs::write(fonts.join("bzone_16.bmf"), &bmf).unwrap();
    fs::write(fonts.join("bzone_16.bm2"), &bm2).unwrap();
    // One without its second file, one that is no font, one without a size.
    fs::write(fonts.join("Mine_40.FON"), &bmf).unwrap();
    fs::write(fonts.join("map_12.bmf"), "BM picture").unwrap();
    fs::write(fonts.join("bzone.bmf"), &bmf).unwrap();
    let mine = root.join("My mod");
    assert_eq!(game::fonts_in(&mine).len(), 2);

    let copy = game::replace(&mine, &copies, &font, &Look::default()).unwrap();
    assert!(read(&fonts.join("bzone_16.bmf")) == font.build(measure("bgmm", 16), &Look::default()).unwrap());
    let big = fs::read(fonts.join("Mine_40.FON")).unwrap();
    assert!(big.len() > bmf.len() && fonts.join("Mine_40.bm2").is_file());
    assert_eq!(fs::read(fonts.join("map_12.bmf")).unwrap(), b"BM picture");
    assert_eq!(fs::read(fonts.join("bzone.bmf")).unwrap(), bmf);
    // The size comes from the name, so doing it again changes nothing.
    game::replace(&mine, &copies, &font, &Look::default()).unwrap();
    assert_eq!(fs::read(fonts.join("Mine_40.FON")).unwrap(), big);

    assert_eq!(game::put_back(&copy), Ok(2));
    assert_eq!(fs::read(fonts.join("bzone_16.bmf")).unwrap(), bmf);
    assert_eq!(fs::read(fonts.join("bzone_16.bm2")).unwrap(), bm2);
    assert_eq!(fs::read(fonts.join("Mine_40.FON")).unwrap(), bmf);
    assert!(!fonts.join("Mine_40.bm2").exists(), "it had none");
    fs::remove_dir_all(root).unwrap();
}

/// `BZCC_GAME="...\common\BZ2R" cargo test the_games_own_fonts -- --ignored`
#[test]
#[ignore = "needs the game"]
fn the_games_own_fonts_are_measured_right() {
    let game = PathBuf::from(std::env::var_os("BZCC_GAME").unwrap());
    for (face, _, table) in FACES {
        for size in sizes(table) {
            let own = game::own(&game, face, size).unwrap();
            let m = measure(face, size);
            let h = &own.glyphs[&b'H'];
            assert_eq!(
                (own.height, own.ascent, h.h, h.y + h.h),
                (m.height, m.ascent, m.cap, m.ascent),
                "{face}_{size}"
            );
            let (bmf, bm2) = own.write();
            assert!(Face::read(&bmf, &bm2) == Some(own), "{face}_{size} comes back as it was");
        }
    }
}

/// `BZCC_DOCS=folder BZCC_FONT=file cargo test into_a_profile -- --ignored`,
/// to look at a font in the game itself.
#[test]
#[ignore = "writes into the given folder"]
fn into_a_profile() {
    let docs = PathBuf::from(std::env::var_os("BZCC_DOCS").unwrap());
    let font = library::read(Path::new(&std::env::var_os("BZCC_FONT").unwrap())).remove(0);
    let source = Source::open(&font.path, font.index).unwrap();
    assert_eq!(game::install(&docs, &source, &Look::default(), &font.name), Ok(150));
}

/// `BZCC_OLD=folder cargo test like_the_old_tool -- --ignored`, with files
/// `<font file>_<pixels>_<smooth>.bmf` made by version 0 in Python.
#[test]
#[ignore = "needs fonts made by the old tool"]
fn letters_are_drawn_like_the_old_tool_did() {
    let mut letters = 0;
    let mut moved = std::collections::BTreeMap::new();
    for file in fs::read_dir(std::env::var_os("BZCC_OLD").unwrap()).unwrap().map(|e| e.unwrap().path()) {
        if file.extension().unwrap() != "bmf" {
            continue;
        }
        let old = read(&file);
        let name = file.file_stem().unwrap().to_str().unwrap().to_owned();
        let mut parts = name.rsplitn(3, '_');
        let smooth = parts.next() == Some("1");
        let size = parts.next().unwrap().parse().unwrap();
        let font = Source::open(&Path::new(r"C:\Windows\Fonts").join(parts.next().unwrap()), 0).unwrap();
        let new = font.build_at(size, measure("bgmm", 8), &Look { smooth, ..Look::default() }).unwrap();
        for (code, n) in new.glyphs.iter().filter(|(c, _)| !(128..160).contains(*c)) {
            let o = &old.glyphs[code];
            let step = |g: &crate::face::Glyph| g.advance as i32 + g.left as i32;
            assert_eq!((step(n), n.w, n.h), (step(o), o.w, o.h), "{name} {code}");
            // Hard pixels come from a newer FreeType, whose curves differ here
            // and there by a pixel.
            let far = n.pixels.iter().zip(&o.pixels).filter(|(a, b)| a != b).count();
            assert!(far <= if smooth { 0 } else { 8 }, "{name} {code}: {far} pixels");
            // The old one took the place from the outline, up to a pixel beside
            // the picture, and moved letters higher than the line too low.
            let place =
                |f: &Face, g: &crate::face::Glyph| (g.x as i32 + g.left as i32, f.ascent as i32 - g.y as i32);
            let (was, is) = (place(&old, o), place(&new, n));
            if n.w > 0 && was != is {
                moved.entry((is.0 - was.0, is.1 - was.1)).and_modify(|c| *c += 1).or_insert(1);
            }
            letters += 1;
        }
    }
    println!("{letters} letters are the same; right and up from the old place: {moved:?}");
    assert!(moved.keys().all(|m| (0..=1).contains(&m.0)), "at most a pixel to the right");
    assert!(letters > 0);
}
