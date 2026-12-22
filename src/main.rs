//! BZCC Font Tool: puts any Windows font into Battlezone: Combat Commander.

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod face;
mod game;
mod i18n;
mod library;
mod render;
mod settings;
mod stock;
#[cfg(test)]
mod tests;
mod ui;

/// Text for Windows, with a zero at the end.
fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain([0]).collect()
}

fn main() {
    ui::run();
}
