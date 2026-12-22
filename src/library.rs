//! The fonts of this computer.

use std::path::{Path, PathBuf};

use crate::render::Source;

pub struct Font {
    pub name: String,
    pub path: PathBuf,
    pub index: i32,
}

/// Every font of a file that can be used.
pub fn read(path: &Path) -> Vec<Font> {
    let mut out = Vec::new();
    let mut index = 0;
    while let Ok(font) = Source::open(path, index) {
        if font.usable() {
            out.push(Font { name: font.name(), path: path.to_owned(), index });
        }
        index += 1;
        if index >= font.count() {
            break;
        }
    }
    out
}

/// Fonts of Windows and of the user, by name.
pub fn list() -> Vec<Font> {
    let folders = [("WINDIR", "Fonts"), ("LOCALAPPDATA", r"Microsoft\Windows\Fonts")];
    let files: Vec<PathBuf> = folders
        .iter()
        .filter_map(|(base, rest)| Some(PathBuf::from(std::env::var_os(base)?).join(rest)))
        .filter_map(|folder| folder.read_dir().ok())
        .flat_map(|entries| entries.flatten().map(|e| e.path()))
        .filter(|p| {
            let end = p.extension().unwrap_or_default().to_ascii_lowercase();
            ["ttf", "otf", "ttc", "otc"].iter().any(|e| end == *e)
        })
        .collect();
    let mut fonts: Vec<Font> = files.iter().flat_map(|p| read(p)).filter(|f| !f.name.is_empty()).collect();
    fonts.sort_by_cached_key(|f| f.name.to_lowercase());
    fonts.dedup_by(|a, b| a.name == b.name);
    fonts
}
