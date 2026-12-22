//! The page of the window.

use super::app::*;
use super::draw::*;
use super::frame::*;
use crate::stock::ROLES;
use crate::tr;

pub const TITLE: i32 = 20;
/// Of the buttons at the right end of the title.
pub const TITLE_BUTTONS: i32 = 3 * 24 + 64;

pub fn window(f: &mut Frame, app: &App, mut all: Rect, maximized: bool) {
    f.c.fill(all, BACKGROUND);
    title(f, all.top(TITLE), maximized);
    status(f, app, all.bottom(24));
    let hint = all.bottom(18);
    let mut page = Rect { l: all.l + 8, t: all.t + 8, r: all.r - 8, b: all.b - 2 };
    actions(f, app, page.bottom(PRIMARY + 4));
    page.b -= 4;
    let left = page.left((page.w() * 3 / 10).min(260));
    page.l += 8;
    fonts(f, app, left);
    looks(f, app, page.bottom(3 * 24));
    page.b -= 4;
    preview(f, app, page);
    if let Some(m) = &app.modal {
        modal(f, m, Rect { l: 0, t: TITLE, r: all.r, b: all.b });
    }
    let text = f
        .hots
        .iter()
        .rev()
        .find(|h| h.rect.has(f.st.mouse))
        .or_else(|| f.hots.iter().find(|h| f.st.keyboard && f.st.focus.as_ref() == Some(&h.act)))
        .map(|h| h.hint.clone())
        .unwrap_or_default();
    let hint = Rect { l: hint.l + 10, r: hint.r - 10, ..hint };
    f.c.text(hint, &text, Font::Normal, TEXT_SECONDARY, Align::Left);
}

fn title(f: &mut Frame, mut r: Rect, maximized: bool) {
    f.c.fill(r, SURFACE);
    f.button(r.right(24), "×", Act::Close, Look::Normal, "", false);
    f.button(r.right(24), if maximized { "▫" } else { "□" }, Act::Maximize, Look::Normal, "", false);
    f.button(r.right(24), "_", Act::Minimize, Look::Normal, "", false);
    f.button(r.right(64), tr!("Русский", "English"), Act::Language, Look::Normal, "", false);
    r.l += 8;
    let name = r.left(f.c.width("BZCC Font Tool", Font::Bold) + 8);
    f.c.text(name, "BZCC Font Tool", Font::Bold, BORDER_HIGHLIGHT, Align::Left);
    f.c.text(r, env!("CARGO_PKG_VERSION"), Font::Small, TEXT_MUTED, Align::Left);
}

fn fonts(f: &mut Frame, app: &App, mut r: Rect) {
    let search = r.top(BUTTON + 2);
    r.t += GAP;
    f.field(
        search,
        &app.search,
        tr!("Type to search", "Печатай, чтобы найти"),
        Field::Search,
        app.typing == Field::Search,
        tr!("Fonts of this computer. Arrows go through them.", "Шрифты этого компьютера. Листай стрелками."),
    );
    let file = r.bottom(BUTTON);
    r.b -= GAP;
    let empty = tr!("Nothing found.", "Ничего не нашлось.");
    f.list(r, app.shown.len(), ROW, empty, |f, i, row| {
        let font = app.shown[i];
        let chosen = app.chosen == Some(font);
        if chosen {
            f.c.fill(row, ACCENT_DEEP);
        }
        let color = if chosen { BORDER_HIGHLIGHT } else { TEXT };
        let name = Rect { l: row.l + 6, ..row };
        f.c.text(name, &app.fonts[font].name, Font::Normal, color, Align::Left);
        f.hot(row, Act::Row(i), "", false);
    });
    f.button(
        file,
        tr!("Open a font file…", "Открыть файл шрифта…"),
        Act::File,
        Look::Normal,
        tr!(
            "A font that is not installed. You can also drop it on the window.",
            "Шрифт, который не установлен. Можно и просто бросить его в окно."
        ),
        false,
    );
}

fn preview(f: &mut Frame, app: &App, mut r: Rect) {
    let mut top = r.top(BUTTON + 2);
    r.t += GAP;
    let own = tr!("Game's own", "Родной");
    let own_button = top.right(f.button_width(own, Look::Normal));
    top.r -= GAP;
    let scale = top.right(170);
    top.r -= GAP;
    f.button(
        own_button,
        own,
        Act::Own,
        if app.show_own { Look::On } else { Look::Normal },
        tr!(
            "The same text in the font of the game, to compare.",
            "Тот же текст родным шрифтом игры, для сравнения."
        ),
        app.game.is_none(),
    );
    let text = format!("HUD scale {:.1}", 1.0 + app.settings.scale as f32 / 2.0);
    f.stepper(
        scale,
        &text,
        Knob::Scale,
        tr!("Set it as in the options of the game.", "Поставь, как в настройках игры."),
        false,
    );
    f.field(
        top,
        &app.settings.sample,
        tr!("Text to show", "Текст для показа"),
        Field::Sample,
        app.typing == Field::Sample,
        tr!(
            "Any text to look at. It changes nothing.",
            "Любой текст, чтобы посмотреть. Ни на что не влияет."
        ),
    );
    f.c.sunken(r, DEEP);
    r = r.inset(8);
    let sample = app.sample();
    for (role, face) in ROLES.iter().zip(&app.preview) {
        if r.h() < 14 {
            break;
        }
        f.c.text(r.top(14), role.name, Font::Small, TEXT_MUTED, Align::Left);
        r.t += f.c.mask(r, &face.draw(&sample), WHITE);
        r.t += 8;
    }
}

fn looks(f: &mut Frame, app: &App, mut r: Rect) {
    let look = &app.settings.look;
    let w = (r.w() - 2 * GAP) / 3;
    let mut row = r.top(24);
    let cell = |row: &mut Rect| {
        let cell = row.left(w);
        row.l += GAP;
        Rect { b: cell.b - 4, ..cell }
    };
    let text = format!("{} {} %", tr!("Size", "Размер"), look.size);
    let hint = tr!("100 % is as high as the letters of the game.", "100 % значит вровень с буквами игры.");
    f.stepper(cell(&mut row), &text, Knob::Size, hint, false);
    let text = format!("{} {:+}", tr!("Spacing", "Промежуток"), look.spacing);
    f.stepper(
        cell(&mut row),
        &text,
        Knob::Spacing,
        tr!("Pixels between letters.", "Пиксели между буквами."),
        false,
    );
    let text = format!("{} {:+}", tr!("Thicker", "Толщина"), look.thicker);
    f.stepper(
        cell(&mut row),
        &text,
        Knob::Thicker,
        tr!("Makes the strokes thicker.", "Делает штрихи толще."),
        false,
    );

    let mut row = r.top(24);
    let text = format!("{} {} %", tr!("Brightness", "Яркость"), look.brightness);
    let hint = tr!("Less makes the letters darker.", "Меньше значит темнее.");
    f.stepper(cell(&mut row), &text, Knob::Brightness, hint, false);
    let text = format!("{} {} %", tr!("Contrast", "Контраст"), look.contrast);
    let hint = tr!("Makes smooth edges harder or softer.", "Делает сглаженные края резче или мягче.");
    f.stepper(cell(&mut row), &text, Knob::Contrast, hint, !look.smooth);
    let mut cell = cell(&mut row);
    let hint = tr!("Grey edges instead of hard pixels.", "Серые края вместо чётких пикселей.");
    f.check(&mut cell, tr!("Smooth", "Сгладить"), look.smooth, Act::Smooth, hint, false);
    let hint = tr!("Sharpens smooth edges.", "Делает сглаженные края чётче.");
    f.check(&mut cell, tr!("Sharpen", "Резче"), look.sharpen, Act::Sharpen, hint, !look.smooth);

    let mut row = r.top(24);
    let reset = tr!("Reset", "Сбросить");
    let button = Rect { b: row.b - 4, ..row.right(f.button_width(reset, Look::Normal)) };
    let same = *look == Default::default();
    f.button(
        button,
        reset,
        Act::Reset,
        Look::Normal,
        tr!("All of these as they were.", "Всё это как было."),
        same,
    );
    if !app.preview.is_empty() && !app.show_own {
        let wide = app.width > 105;
        let mut text =
            format!("{} {} %", tr!("Width of the game's texts:", "Ширина текста против родного:"), app.width);
        if wide {
            text += tr!(". Long labels may be cut.", ". Длинные надписи могут обрезаться.");
        }
        let line = Rect { l: row.l + 2, b: row.b - 4, ..row };
        f.c.text(
            line,
            &text,
            Font::Normal,
            if wide { BORDER_HIGHLIGHT } else { TEXT_SECONDARY },
            Align::Left,
        );
    }
}

fn actions(f: &mut Frame, app: &App, r: Rect) {
    let mut r = Rect { t: r.t + 4, ..r };
    let none = app.preview.is_empty();
    f.put(
        &mut r,
        tr!("Put it into the game", "Поставить в игру"),
        Act::Install,
        Look::Primary,
        tr!(
            "Replaces every font of the game. Its own files stay untouched.",
            "Заменяет все шрифты игры. Её собственные файлы не трогает."
        ),
        none || app.docs.is_none(),
    );
    let mut small = Rect { t: r.t + 2, b: r.b - 2, ..r };
    f.put(
        &mut small,
        tr!("Take it out", "Убрать из игры"),
        Act::Remove,
        Look::Normal,
        tr!("Back to the fonts of the game.", "Вернуть родные шрифты игры."),
        app.in_game.is_none(),
    );
    small.l += 12;
    f.put(
        &mut small,
        tr!("Into a mod…", "В мод…"),
        Act::Mod,
        Look::Normal,
        tr!(
            "For authors: replaces the .bmf files in a folder and keeps a copy of the old ones.",
            "Для авторов: заменяет файлы .bmf в папке и хранит копию старых."
        ),
        none,
    );
    if app.settings.copy.is_some() {
        f.put(
            &mut small,
            tr!("Put the old ones back", "Вернуть моду старые"),
            Act::PutBack,
            Look::Normal,
            tr!(
                "The last changed mod gets its fonts back.",
                "Последний изменённый мод получит свои шрифты назад."
            ),
            false,
        );
    }
}

fn status(f: &mut Frame, app: &App, r: Rect) {
    f.c.raised(r, SURFACE);
    let r = Rect { l: r.l + 8, r: r.r - 8, ..r };
    let (tone, text) = &app.message;
    let (color, text) = if !text.is_empty() {
        let color = match tone {
            Tone::Plain => TEXT,
            Tone::Good => BORDER_HIGHLIGHT,
            Tone::Bad => DANGER_TEXT,
        };
        (color, text.clone())
    } else if app.docs.is_none() {
        let text = tr!(
            "The game has made no folder yet. Start it once, then this program again.",
            "Игра ещё не создала свою папку. Запусти её один раз, потом снова эту программу."
        );
        (DANGER_TEXT, text.into())
    } else {
        let own = tr!("its own fonts", "родные шрифты");
        (
            TEXT,
            format!(
                "{} {}",
                tr!("In the game now:", "Сейчас в игре:"),
                app.in_game.as_deref().unwrap_or(own)
            ),
        )
    };
    f.c.text(r, &text, Font::Normal, color, Align::Left);
}

fn modal(f: &mut Frame, m: &Modal, all: Rect) {
    // Only the question can be answered now.
    f.hots.retain(|h| matches!(h.act, Act::Close | Act::Maximize | Act::Minimize));
    f.list = None;
    let w = 460.min(all.w() - 40);
    // Whole words go to the next line, so count a little more than the width.
    let lines: i32 = m.text.lines().map(|l| f.c.width(l, Font::Normal) / (w - 60) + 1).sum();
    let h = (lines * 14 + 24 + PRIMARY + 10).clamp(130, all.h() - 40);
    let mut r = Rect::new(all.l + (all.w() - w) / 2, all.t + (all.h() - h) / 2, w, h);
    f.c.raised(r, SURFACE_RAISED);
    r = r.inset(12);
    let mut buttons = r.bottom(PRIMARY);
    f.c.paragraph(r, &m.text, TEXT);
    let (yes, no) = (tr!("Replace", "Заменить"), tr!("Cancel", "Отмена"));
    f.button(buttons.right(f.button_width(no, Look::Normal)), no, Act::No, Look::Normal, "", false);
    buttons.r -= GAP;
    f.button(buttons.right(f.button_width(yes, Look::Normal)), yes, Act::Yes, Look::Normal, "", false);
}
