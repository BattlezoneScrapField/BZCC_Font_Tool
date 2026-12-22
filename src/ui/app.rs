//! What the window shows and what its buttons do.

use std::path::{Path, PathBuf};

use crate::face::{Face, encode};
use crate::library::{self, Font};
use crate::render::Source;
use crate::settings::{self, SAMPLE, Settings};
use crate::stock::{ROLES, SCALES, measure};
use crate::{game, i18n, tr};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Search,
    Sample,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Knob {
    Scale,
    Size,
    Spacing,
    Thicker,
    Brightness,
    Contrast,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// A row of the font list.
    Row(usize),
    Field(Field),
    /// One step up or down; zero sets the usual value.
    Step(Knob, i32),
    Smooth,
    Sharpen,
    Reset,
    /// Shows the game's own font.
    Own,
    File,
    Install,
    Remove,
    Mod,
    PutBack,
    Language,
    Yes,
    No,
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Font,
    Folder,
}

/// What only the window can do.
pub enum Later {
    Pick(Ask),
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Plain,
    Good,
    Bad,
}

/// The question before the fonts of a mod are replaced.
pub struct Modal {
    pub text: String,
    folder: PathBuf,
}

pub struct App {
    pub settings: Settings,
    pub fonts: Vec<Font>,
    /// Fonts that match the search.
    pub shown: Vec<usize>,
    pub search: String,
    pub chosen: Option<usize>,
    pub typing: Field,
    /// One font for each role, at the chosen scale.
    pub preview: Vec<Face>,
    /// Percent of the width of the game's own texts.
    pub width: usize,
    pub show_own: bool,
    pub in_game: Option<String>,
    pub message: (Tone, String),
    pub modal: Option<Modal>,
    pub docs: Option<PathBuf>,
    pub game: Option<PathBuf>,
    source: Option<Source>,
}

impl App {
    pub fn new(settings: Settings, fonts: Vec<Font>, docs: Option<PathBuf>, game: Option<PathBuf>) -> App {
        i18n::set(settings.russian);
        let mut app = App {
            shown: (0..fonts.len()).collect(),
            in_game: docs.as_deref().and_then(game::in_game),
            settings,
            fonts,
            search: String::new(),
            chosen: None,
            typing: Field::Search,
            preview: Vec::new(),
            width: 100,
            show_own: false,
            message: (Tone::Plain, String::new()),
            modal: None,
            docs,
            game,
            source: None,
        };
        if let Some(file) = app.settings.file.clone().filter(|f| f.is_file()) {
            app.add_file(&file);
        }
        let find = |name: &str| app.fonts.iter().position(|f| f.name == name);
        if let Some(i) = find(&app.settings.font).or_else(|| find("Verdana")).or(app.fonts.first().map(|_| 0))
        {
            app.choose(i);
        }
        app
    }

    /// Takes the fonts of a file into the list. Returns the first of them.
    fn add_file(&mut self, file: &Path) -> Option<usize> {
        let new = library::read(file);
        self.fonts.retain(|f| !new.iter().any(|n| n.name == f.name));
        let first = new.first()?.name.clone();
        self.fonts.extend(new);
        self.fonts.sort_by_cached_key(|f| f.name.to_lowercase());
        self.filter();
        self.fonts.iter().position(|f| f.name == first)
    }

    pub fn open(&mut self, file: &Path) {
        self.search.clear();
        if file.is_dir() {
            return self.ask_mod(file.to_owned());
        }
        match self.add_file(file) {
            Some(i) => {
                self.settings.file = Some(file.to_owned());
                self.choose(i);
            }
            None => {
                let text =
                    tr!("No outline font with Latin letters in", "Нет контурного шрифта с латиницей в");
                self.say(Tone::Bad, format!("{text} {}", file.display()));
            }
        }
    }

    fn say(&mut self, tone: Tone, text: impl Into<String>) {
        self.message = (tone, text.into());
    }

    pub fn filter(&mut self) {
        let words = self.search.to_lowercase();
        let fits = |f: &Font| words.split(' ').all(|w| f.name.to_lowercase().contains(w));
        self.shown = (0..self.fonts.len()).filter(|&i| fits(&self.fonts[i])).collect();
    }

    pub fn choose(&mut self, i: usize) {
        self.chosen = Some(i);
        self.settings.font = self.fonts[i].name.clone();
        self.show_own = false;
        self.message.1.clear();
        self.source = match Source::open(&self.fonts[i].path, self.fonts[i].index) {
            Ok(s) => Some(s),
            Err(e) => {
                self.say(Tone::Bad, e);
                None
            }
        };
        self.draw();
    }

    /// Place of the chosen font among those shown.
    pub fn row(&self) -> Option<usize> {
        self.shown.iter().position(|&i| Some(i) == self.chosen)
    }

    /// Goes on in the list, or to its first row.
    pub fn go(&mut self, by: i32) -> Option<usize> {
        let last = self.shown.len().checked_sub(1)?;
        let row = self.row().map_or(0, |r| (r as i32).saturating_add(by).clamp(0, last as i32) as usize);
        self.choose(self.shown[row]);
        Some(row)
    }

    /// Makes the fonts of the preview.
    fn draw(&mut self) {
        let scale = self.settings.scale as usize;
        let make = |role: &crate::stock::Role| {
            let size = role.size(scale);
            if self.show_own {
                return game::own(self.game.as_deref()?, role.face, size).ok_or(String::new()).into();
            }
            Some(self.source.as_ref()?.build(measure(role.face, size), &self.settings.look))
        };
        let faces: Option<Result<Vec<Face>, String>> = ROLES.iter().map(make).collect();
        match faces {
            Some(Ok(faces)) => self.preview = faces,
            Some(Err(e)) => {
                self.preview.clear();
                self.say(Tone::Bad, e);
            }
            None => self.preview.clear(),
        }
        let letters: Vec<u8> = (b'a'..=b'z').collect();
        let now: usize = self.preview.iter().map(|f| f.width(&letters).max(0) as usize).sum();
        let own: usize = ROLES.iter().map(|r| measure(r.face, r.size(scale)).width as usize).sum();
        self.width = (now * 100 + own / 2) / own;
    }

    pub fn sample(&self) -> Vec<u8> {
        encode(if self.settings.sample.is_empty() { SAMPLE } else { &self.settings.sample })
    }

    fn step(&mut self, knob: Knob, by: i32) {
        let usual = Settings::default();
        let s = &mut self.settings;
        let (value, step, range, normal) = match knob {
            Knob::Scale => (&mut s.scale, 1, 0..=SCALES as i32 - 1, usual.scale),
            Knob::Size => (&mut s.look.size, 5, 50..=200, usual.look.size),
            Knob::Spacing => (&mut s.look.spacing, 1, -10..=20, usual.look.spacing),
            Knob::Thicker => (&mut s.look.thicker, 1, 0..=5, usual.look.thicker),
            Knob::Brightness => (&mut s.look.brightness, 10, 10..=300, usual.look.brightness),
            Knob::Contrast => (&mut s.look.contrast, 10, 10..=300, usual.look.contrast),
        };
        *value = if by == 0 { normal } else { *value + step * by }.clamp(*range.start(), *range.end());
    }

    pub fn type_in(&mut self, c: char) {
        let to = match self.typing {
            Field::Search => &mut self.search,
            Field::Sample => &mut self.settings.sample,
        };
        match c {
            '\u{8}' => _ = to.pop(),
            // Ctrl and Backspace.
            '\u{7F}' => to.truncate(to.trim_end().rfind(' ').map_or(0, |i| i + 1)),
            c if !c.is_control() && to.chars().count() < 200 => to.push(c),
            _ => {}
        }
        if self.typing == Field::Search {
            self.filter();
        }
    }

    pub fn act(&mut self, act: Act) -> Option<Later> {
        if self.modal.is_some()
            && !matches!(act, Act::Yes | Act::No | Act::Minimize | Act::Maximize | Act::Close)
        {
            return None;
        }
        match act {
            Act::Row(row) => self.choose(*self.shown.get(row)?),
            Act::Field(field) => self.typing = field,
            Act::Step(knob, by) => {
                self.step(knob, by);
                self.changed(knob == Knob::Scale);
            }
            Act::Smooth => {
                self.settings.look.smooth ^= true;
                self.changed(false);
            }
            Act::Sharpen => {
                self.settings.look.sharpen ^= true;
                self.changed(false);
            }
            Act::Reset => {
                self.settings.look = Default::default();
                self.changed(false);
            }
            Act::Own => {
                self.show_own ^= true;
                self.draw();
            }
            Act::File => return Some(Later::Pick(Ask::Font)),
            Act::Mod => return Some(Later::Pick(Ask::Folder)),
            Act::Install => self.install(),
            Act::Remove => self.remove(),
            Act::PutBack => self.put_back(),
            Act::Language => {
                self.settings.russian ^= true;
                i18n::set(self.settings.russian);
                self.message.1.clear();
            }
            Act::Yes => self.replace(),
            Act::No => self.modal = None,
            Act::Minimize => return Some(Later::Minimize),
            Act::Maximize => return Some(Later::Maximize),
            Act::Close => return Some(Later::Close),
        }
        None
    }

    fn changed(&mut self, scale: bool) {
        self.show_own &= scale;
        self.message.1.clear();
        self.draw();
    }

    fn install(&mut self) {
        let (Some(docs), Some(source)) = (&self.docs, &self.source) else { return };
        match game::install(docs, source, &self.settings.look, &self.settings.font) {
            Ok(_) => {
                self.in_game = Some(self.settings.font.clone());
                self.say(
                    Tone::Good,
                    tr!("Done. Start the game again to see it.", "Готово. Перезапусти игру и любуйся."),
                );
            }
            Err(e) => self.say(Tone::Bad, e),
        }
        self.settings.save();
    }

    fn remove(&mut self) {
        let Some(docs) = &self.docs else { return };
        match game::remove(docs) {
            Ok(()) => {
                self.in_game = None;
                self.say(
                    Tone::Good,
                    tr!(
                        "The game's own fonts are back. Start it again.",
                        "Родные шрифты вернулись. Перезапусти игру."
                    ),
                );
            }
            Err(e) => self.say(Tone::Bad, e),
        }
    }

    pub fn ask_mod(&mut self, folder: PathBuf) {
        let count = game::fonts_in(&folder).len();
        if count == 0 {
            let text = tr!("No fonts like bgmm_16.bmf in", "Нет шрифтов вида bgmm_16.bmf в");
            return self.say(Tone::Bad, format!("{text} {}", folder.display()));
        }
        let text = if i18n::russian() {
            format!(
                "Шрифтов в папке: {count}\n{}\n\nВсе они станут «{}» под теми же именами. \
                 Сначала сохраню копию старых: вернуть их можно одной кнопкой.",
                folder.display(),
                self.settings.font
            )
        } else {
            format!(
                "Fonts in the folder: {count}\n{}\n\nAll of them become “{}” under the same names. \
                 The old ones are copied first, and one button puts them back.",
                folder.display(),
                self.settings.font
            )
        };
        self.modal = Some(Modal { text, folder });
    }

    fn replace(&mut self) {
        let (Some(modal), Some(source)) = (self.modal.take(), &self.source) else { return };
        match game::replace(&modal.folder, &settings::folder().join("copies"), source, &self.settings.look) {
            Ok(copy) => {
                self.say(Tone::Good, tr!("The fonts of the mod are replaced.", "Шрифты мода заменены."));
                self.settings.copy = Some(copy);
                self.settings.save();
            }
            Err(e) => self.say(Tone::Bad, e),
        }
    }

    fn put_back(&mut self) {
        let Some(copy) = &self.settings.copy else { return };
        match game::put_back(copy) {
            Ok(_) => {
                self.say(Tone::Good, tr!("The mod has its old fonts again.", "У мода снова старые шрифты."));
                self.settings.copy = None;
                self.settings.save();
            }
            Err(e) => self.say(Tone::Bad, e),
        }
    }
}
