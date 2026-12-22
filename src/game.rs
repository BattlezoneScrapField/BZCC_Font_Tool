//! The folders of the game, and putting fonts into them.
//!
//! The game reads `Documents\My Games\Battlezone Combat Commander\addon` before
//! its own files. Fonts in a folder of ours there replace its own without a
//! change to the game, and go away with the folder.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};

use crate::face::{Face, MAGIC};
use crate::render::{Look, Source};
use crate::stock::{FACES, measure, sizes};
use crate::{tr, wide};

const FOLDER: &str = "BZCC Font Tool";
/// Tells our folder from any other and says what is in it.
const NOTE: &str = "BZCC Font Tool.txt";

/// `Documents\My Games\Battlezone Combat Commander`, once the game has run.
pub fn documents() -> Option<PathBuf> {
    let path = unsafe {
        let mut text: *mut u16 = null_mut();
        let found = SHGetKnownFolderPath(&FOLDERID_Documents, 0, null_mut(), &mut text) >= 0;
        let len = if found { (0..).take_while(|&i| *text.add(i) != 0).count() } else { 0 };
        let path = if found {
            String::from_utf16_lossy(std::slice::from_raw_parts(text, len))
        } else {
            String::new()
        };
        CoTaskMemFree(text as *const _);
        PathBuf::from(path)
    };
    Some(path.join(r"My Games\Battlezone Combat Commander")).filter(|p| p.is_dir())
}

fn registry(root: HKEY, key: &str, value: &str) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut size = size_of_val(&text) as u32;
    let (key, value) = (wide(key), wide(value));
    let code = unsafe {
        let to = text.as_mut_ptr() as *mut _;
        RegGetValueW(root, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, null_mut(), to, &mut size)
    };
    let len = text.iter().position(|&c| c == 0)?;
    (code == 0 && len > 0).then(|| String::from_utf16_lossy(&text[..len]))
}

/// The folder `BZ2R` of the game in one of the Steam libraries.
pub fn installed_game() -> Option<PathBuf> {
    let steam = PathBuf::from(registry(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")?);
    let list = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let mut libraries = libraries(&list);
    libraries.push(steam);
    libraries.into_iter().map(|l| l.join("steamapps/common/BZ2R")).find(|p| p.join("bz2r_res").is_dir())
}

/// Lines `"path" "D:\\Games"` of Steam's list.
fn libraries(list: &str) -> Vec<PathBuf> {
    list.lines()
        .filter_map(|l| l.trim().strip_prefix("\"path\"")?.trim().strip_prefix('"')?.strip_suffix('"'))
        .map(|p| PathBuf::from(p.replace(r"\\", r"\")))
        .collect()
}

/// The game's own font, to compare with.
pub fn own(game: &Path, face: &str, size: usize) -> Option<Face> {
    let folder = FACES.iter().find(|f| f.0 == face)?.1;
    let file = game.join(format!("bz2r_res/interface/Fonts/{folder}/{face}_{size}.bmf"));
    Face::read(&fs::read(&file).ok()?, &fs::read(file.with_extension("bm2")).ok()?)
}

/// What an error of the disk means for the player.
fn explain(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::PermissionDenied => {
            tr!("The files are in use. Close the game and try again.", "Файлы заняты. Закрой игру и повтори.")
                .into()
        }
        _ => e.to_string(),
    }
}

fn save(face: &Face, bmf: &Path) -> io::Result<()> {
    let (letters, offsets) = face.write();
    // First beside the old one, so that a full disk leaves no half of a file.
    for (path, data) in [(bmf.to_owned(), letters), (bmf.with_extension("bm2"), offsets)] {
        let mut part = path.clone().into_os_string();
        part.push(".part");
        fs::write(&part, data)
            .and_then(|_| fs::rename(&part, &path))
            .inspect_err(|_| _ = fs::remove_file(&part))?;
    }
    Ok(())
}

fn ours(docs: &Path) -> PathBuf {
    docs.join("addon").join(FOLDER)
}

/// Name of the font that is in the game now.
pub fn in_game(docs: &Path) -> Option<String> {
    let note = fs::read_to_string(ours(docs).join(NOTE)).ok()?;
    note.lines().next().map(str::to_owned)
}

/// Every size of every font of the game, drawn anew. Returns the number of them.
pub fn install(docs: &Path, source: &Source, look: &Look, name: &str) -> Result<usize, String> {
    let others = others(docs);
    if let Some(first) = others.first() {
        return Err(format!(
            "{} addon\\{first}. {}",
            tr!("These fonts are already in", "Такие шрифты уже есть в"),
            tr!(
                "Take them out or choose that folder with Into a mod",
                "Убери их или выбери ту папку кнопкой В мод"
            )
        ));
    }
    // Made outside of the addon folder, so that the game never sees a half.
    let stage = docs.join(format!("{FOLDER}.new"));
    let old = docs.join(format!("{FOLDER}.old"));
    let clear = |p: &Path| if p.is_dir() { fs::remove_dir_all(p) } else { Ok(()) };
    let result = (|| {
        clear(&stage).map_err(explain)?;
        clear(&old).map_err(explain)?;
        let mut count = 0;
        for (face, folder, table) in FACES {
            let folder = stage.join("interface").join("Fonts").join(folder);
            fs::create_dir_all(&folder).map_err(explain)?;
            for size in sizes(table) {
                let font = source.build(measure(face, size), look)?;
                save(&font, &folder.join(format!("{face}_{size}.bmf"))).map_err(explain)?;
                count += 1;
            }
        }
        let note = format!(
            "{name}\r\n\r\nMade by BZCC Font Tool. These fonts replace those of the game.\r\n\
             Take them out with the tool, or close the game and delete this folder.\r\n\
             https://github.com/vacterro/BZCC_Font_Tool\r\n"
        );
        fs::write(stage.join(NOTE), note).map_err(explain)?;
        let target = ours(docs);
        fs::create_dir_all(docs.join("addon")).map_err(explain)?;
        if target.exists() {
            if !target.join(NOTE).is_file() {
                return Err(format!(
                    "addon\\{FOLDER}: {}",
                    tr!("not made by this tool", "папка не от этой программы")
                ));
            }
            fs::rename(&target, &old).map_err(explain)?;
        }
        fs::rename(&stage, &target).map_err(|e| {
            _ = fs::rename(&old, &target);
            explain(e)
        })?;
        Ok(count)
    })();
    _ = clear(&stage);
    _ = clear(&old);
    result
}

/// Back to the game's own fonts.
pub fn remove(docs: &Path) -> Result<(), String> {
    let target = ours(docs);
    if !target.join(NOTE).is_file() {
        return Ok(());
    }
    // In one step out of the game's sight; a rename fails whole or not at all.
    let old = docs.join(format!("{FOLDER}.old"));
    if old.is_dir() {
        fs::remove_dir_all(&old).map_err(explain)?;
    }
    fs::rename(&target, &old).and_then(|_| fs::remove_dir_all(&old)).map_err(explain)
}

/// `bgmm_16.bmf` is a font `bgmm` of size 16.
fn parse(path: &Path) -> Option<(String, usize)> {
    let end = path.extension()?.to_str()?.to_ascii_lowercase();
    let (face, size) = path.file_stem()?.to_str()?.rsplit_once('_')?;
    ["bmf", "fon"].contains(&end.as_str()).then_some(())?;
    Some((face.to_ascii_lowercase(), size.parse().ok()?))
}

fn walk(folder: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk(&entry.path(), found)?;
        } else if kind.is_file() {
            found.push(entry.path());
        }
    }
    Ok(())
}

/// Other folders of `addon` with fonts of the same names: the game does not
/// take a name twice.
fn others(docs: &Path) -> Vec<String> {
    let addon = docs.join("addon");
    let mut files = Vec::new();
    _ = walk(&addon, &mut files);
    let mut out: Vec<String> = files
        .iter()
        .filter(|p| !p.starts_with(ours(docs)))
        .filter(|p| parse(p).is_some_and(|(face, _)| FACES.iter().any(|f| f.0 == face)))
        .filter_map(|p| Some(p.strip_prefix(&addon).ok()?.iter().next()?.to_string_lossy().into_owned()))
        .collect();
    out.dedup();
    out
}

/// Fonts of a mod that can be replaced.
pub fn fonts_in(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    _ = walk(folder, &mut files);
    files.retain(|p| {
        let is_font = |p: &Path| {
            let mut start = [0; 4];
            fs::File::open(p).and_then(|mut f| io::Read::read_exact(&mut f, &mut start)).is_ok()
                && start == *MAGIC
        };
        parse(p).is_some() && is_font(p)
    });
    files
}

/// Draws the fonts of a mod's folder anew under the same names. The old files
/// are copied first; returns where to.
pub fn replace(folder: &Path, copies: &Path, source: &Source, look: &Look) -> Result<PathBuf, String> {
    let files = fonts_in(folder);
    let mut made: HashMap<_, Face> = HashMap::new();
    let mut plan = Vec::new();
    for path in &files {
        let Some((face, size)) = parse(path) else { continue };
        let own = measure(&face, size);
        let key = (own.height, own.ascent, own.cap);
        if let Entry::Vacant(new) = made.entry(key) {
            new.insert(source.build(own, look)?);
        }
        plan.push((path, key));
    }
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let copy = copies.join(format!("{name} {}", now()));
    let back_up = || -> io::Result<()> {
        for path in &files {
            let to = copy.join("files").join(path.strip_prefix(folder).map_err(io::Error::other)?);
            fs::create_dir_all(to.parent().unwrap_or(&copy))?;
            fs::copy(path, &to)?;
            let offsets = path.with_extension("bm2");
            if offsets.is_file() {
                fs::copy(offsets, to.with_extension("bm2"))?;
            }
        }
        fs::write(copy.join("folder.txt"), folder.to_string_lossy().as_bytes())
    };
    back_up().map_err(explain)?;
    for (path, key) in plan {
        if let Err(e) = save(&made[&key], path) {
            _ = put_back(&copy);
            return Err(explain(e));
        }
    }
    Ok(copy)
}

/// Copies the old fonts back to where they were.
pub fn put_back(copy: &Path) -> Result<usize, String> {
    let folder = PathBuf::from(fs::read_to_string(copy.join("folder.txt")).map_err(explain)?);
    let files = copy.join("files");
    let mut all = Vec::new();
    walk(&files, &mut all).map_err(explain)?;
    let mut count = 0;
    for from in &all {
        let to = folder.join(from.strip_prefix(&files).map_err(|e| e.to_string())?);
        fs::copy(from, &to).map_err(explain)?;
        if parse(from).is_some() {
            count += 1;
            // The mod came without this file.
            if !from.with_extension("bm2").is_file() {
                _ = fs::remove_file(to.with_extension("bm2"));
            }
        }
    }
    Ok(count)
}

fn now() -> String {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let (y, mo, d, h, mi, s) = (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    format!("{y}-{mo:02}-{d:02} {h:02}.{mi:02}.{s:02}.{:03}", t.wMilliseconds)
}
