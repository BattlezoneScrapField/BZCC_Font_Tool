use super::app::{Field, Knob, Tone};
use super::*;
use crate::library::Font;
use crate::tests::folder;

fn app(settings: Settings) -> App {
    let fonts = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts");
    let font = |name: &str, file: &str| Font { name: name.into(), path: fonts.join(file), index: 0 };
    let mut list = vec![
        font("Arial", "arial.ttf"),
        font("Arial Bold", "arialbd.ttf"),
        font("Comic Sans MS", "comic.ttf"),
        font("Consolas", "consola.ttf"),
        font("Courier New", "cour.ttf"),
        font("Georgia", "georgia.ttf"),
        font("Impact", "impact.ttf"),
        font("Lucida Console", "lucon.ttf"),
        font("Segoe UI", "segoeui.ttf"),
        font("Tahoma", "tahoma.ttf"),
        font("Tahoma Bold", "tahomabd.ttf"),
        font("Times New Roman", "times.ttf"),
        font("Trebuchet MS", "trebuc.ttf"),
        font("Verdana", "verdana.ttf"),
        font("Verdana Bold", "verdanab.ttf"),
    ];
    list.retain(|f| f.path.is_file());
    App::new(settings, list, None, None)
}

fn canvas(w: i32, h: i32) -> (HDC, HBITMAP) {
    unsafe {
        let screen = GetDC(null_mut());
        let (dc, bitmap) = (CreateCompatibleDC(screen), CreateCompatibleBitmap(screen, w, h));
        SelectObject(dc, bitmap);
        ReleaseDC(null_mut(), screen);
        (dc, bitmap)
    }
}

/// In both languages and on several screens buttons stay inside of the
/// smallest window and do not cover each other.
#[test]
fn everything_fits_the_smallest_window() {
    for (dpi, russian) in [(96, true), (96, false), (120, true), (144, false), (192, true)] {
        let mut settings = Settings { russian, copy: Some("C:\\x".into()), ..Settings::default() };
        settings.look.smooth = true;
        settings.scale = 8;
        let mut shell = Shell::new(app(settings), dpi);
        shell.app.in_game = Some("Very long name of a font ".repeat(20));
        let (w, h) = (MIN.0 * dpi / 96, MIN.1 * dpi / 96);
        let (dc, bitmap) = canvas(w, h);
        shell.paint(dc, w, h, false);
        for (i, a) in shell.hots.iter().enumerate() {
            let r = a.rect;
            let place = format!("{russian} {dpi} {:?} {r:?}", a.act);
            assert!(r.l >= 0 && r.r <= MIN.0 && r.b <= MIN.1 && r.w() > 8 && r.h() > 8, "{place}");
            for b in &shell.hots[i + 1..] {
                let o = b.rect;
                assert!(
                    r.r <= o.l || o.r <= r.l || r.b <= o.t || o.b <= r.t,
                    "{place} and {:?} {o:?}",
                    b.act
                );
            }
        }
        unsafe {
            DeleteDC(dc);
            DeleteObject(bitmap);
        }
    }
}

#[test]
fn search_arrows_and_knobs() {
    let mut app = app(Settings { russian: false, ..Settings::default() });
    assert_eq!(app.fonts[app.chosen.unwrap()].name, "Verdana");
    "bold ar".chars().for_each(|c| app.type_in(c));
    assert_eq!(app.shown.len(), 1);
    app.go(1);
    assert_eq!(app.settings.font, "Arial Bold");
    app.type_in('\u{7F}');
    assert_eq!(app.search, "bold ");
    app.search.clear();
    app.filter();
    app.go(-1);
    assert_eq!(app.settings.font, "Arial");
    app.go(i32::MAX / 2);
    assert_eq!(app.row(), Some(app.fonts.len() - 1));

    for _ in 0..50 {
        app.act(Act::Step(Knob::Size, 1));
    }
    assert_eq!(app.settings.look.size, 200);
    assert_eq!(app.preview.len(), 5);
    app.act(Act::Step(Knob::Size, 0));
    assert_eq!(app.settings.look.size, 100);
    app.act(Act::Field(Field::Sample));
    app.settings.sample.clear();
    "gg".chars().for_each(|c| app.type_in(c));
    assert_eq!(app.sample(), b"gg");
}

#[test]
fn a_mod_is_changed_only_after_a_yes() {
    let root = folder("ask");
    let mut app = app(Settings { russian: false, ..Settings::default() });
    app.ask_mod(root.clone());
    assert!(app.modal.is_none() && app.message.0 == Tone::Bad);
    std::fs::write(root.join("mine_16.bmf"), b"FONT\x01").unwrap();
    app.ask_mod(root.clone());
    assert!(app.modal.is_some());
    app.act(Act::Install);
    app.act(Act::No);
    assert!(app.modal.is_none());
    assert_eq!(std::fs::read(root.join("mine_16.bmf")).unwrap(), b"FONT\x01");
    std::fs::remove_dir_all(root).unwrap();
}

/// `cargo test pictures -- --ignored`: the pictures of the README.
#[test]
#[ignore = "writes to assets"]
fn pictures_for_the_readme() {
    let game = game::installed_game();
    for (russian, own, name) in
        [(false, false, "window-en"), (true, false, "window-ru"), (false, true, "window-own")]
    {
        let mut shell = Shell::new(app(Settings { russian, scale: 2, ..Settings::default() }), 96);
        shell.app.game = game.clone();
        shell.app.docs = Some("docs".into());
        if own {
            shell.app.act(Act::Own);
        }
        let (w, h) = USUAL;
        let (dc, bitmap) = canvas(w, h);
        shell.paint(dc, w, h, false);
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (w, -h);
        (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
        let mut data = vec![0u8; (w * h * 4) as usize];
        unsafe { GetDIBits(dc, bitmap, 0, h as u32, data.as_mut_ptr() as *mut _, &mut info, DIB_RGB_COLORS) };
        for p in data.as_chunks_mut::<4>().0 {
            *p = [p[2], p[1], p[0], 255];
        }
        let to = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/{name}.png"));
        image::save_buffer(to, &data, w as u32, h as u32, image::ColorType::Rgba8).unwrap();
    }
}
