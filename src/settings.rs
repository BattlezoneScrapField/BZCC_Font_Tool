//! What the program remembers: `name=value` lines in the user's folder.

use std::fs;
use std::path::PathBuf;

use crate::i18n;
use crate::render::Look;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub font: String,
    /// A font file chosen by hand.
    pub file: Option<PathBuf>,
    pub look: Look,
    /// HUD scale of the preview: 0 is 1.0, 8 is 5.0.
    pub scale: i32,
    pub sample: String,
    pub russian: bool,
    /// Where the old fonts of the last changed mod are.
    pub copy: Option<PathBuf>,
    pub window: Option<[i32; 4]>,
}

pub const SAMPLE: &str = "Battlezone 0123456789 Scrap 40/60";

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            font: "Verdana".into(),
            file: None,
            look: Look::default(),
            scale: 2,
            sample: SAMPLE.into(),
            russian: i18n::system_russian(),
            copy: None,
            window: None,
        }
    }
}

/// `%LOCALAPPDATA%\BZCC Font Tool`
pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("BZCC Font Tool")
}

impl Settings {
    pub fn load() -> Settings {
        Settings::parse(&fs::read_to_string(folder().join("settings.txt")).unwrap_or_default())
    }

    /// Lines that make no sense are left out.
    fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let number = |to: &mut i32| *to = value.parse().unwrap_or(*to);
            let path = || Some(PathBuf::from(value)).filter(|p| p.is_absolute());
            match name {
                "font" => s.font = value.into(),
                "file" => s.file = path(),
                "size" => number(&mut s.look.size),
                "spacing" => number(&mut s.look.spacing),
                "thicker" => number(&mut s.look.thicker),
                "smooth" => s.look.smooth = value == "true",
                "sharpen" => s.look.sharpen = value == "true",
                "brightness" => number(&mut s.look.brightness),
                "contrast" => number(&mut s.look.contrast),
                "scale" => number(&mut s.scale),
                "sample" => s.sample = value.into(),
                "russian" => s.russian = value == "true",
                "copy" => s.copy = path(),
                "window" => {
                    let numbers: Vec<i32> = value.split(' ').filter_map(|n| n.parse().ok()).collect();
                    s.window = numbers.try_into().ok();
                }
                _ => {}
            }
        }
        s
    }

    fn text(&self) -> String {
        let path = |p: &Option<PathBuf>| p.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
        let Look { size, spacing, thicker, smooth, sharpen, brightness, contrast } = self.look;
        let mut text = format!(
            "font={}\nfile={}\nsize={size}\nspacing={spacing}\nthicker={thicker}\nsmooth={smooth}\n\
             sharpen={sharpen}\nbrightness={brightness}\ncontrast={contrast}\nscale={}\nsample={}\n\
             russian={}\ncopy={}\n",
            self.font,
            path(&self.file),
            self.scale,
            self.sample,
            self.russian,
            path(&self.copy),
        );
        if let Some(w) = self.window {
            text += &format!("window={}\n", w.map(|n| n.to_string()).join(" "));
        }
        text
    }

    pub fn save(&self) {
        _ = fs::create_dir_all(folder()).and_then(|_| fs::write(folder().join("settings.txt"), self.text()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back() {
        let s = Settings {
            font: "Comic Sans = MS".into(),
            file: Some(r"C:\a b\c.ttf".into()),
            look: Look { size: 120, smooth: true, spacing: -2, ..Look::default() },
            russian: true,
            window: Some([1, -2, 3, 4]),
            ..Settings::default()
        };
        assert_eq!(Settings::parse(&s.text()), s);
        assert_eq!(Settings::parse("size=big\nnonsense\n\u{0}=1"), Settings::default());
    }
}
