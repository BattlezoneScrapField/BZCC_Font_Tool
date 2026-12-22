//! The Windows dialog for choosing a file or a folder, and dropped files.

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::core::{GUID, HRESULT};

use super::app::Ask;
use crate::{tr, wide};

const FILE_OPEN_DIALOG: GUID = GUID::from_u128(0xdc1c5a9c_e88a_4dde_a5a1_60f82a20aef7);
const IID_FILE_OPEN_DIALOG: GUID = GUID::from_u128(0xd57c7288_d4ad_4768_be02_9d969532d960);

/// Calls method number `$n` of a COM object.
macro_rules! call {
    ($object:expr, $n:expr, ($($t:ty),*), $($v:expr),*) => {{
        let object = $object;
        let table = *(object as *const *const *const c_void);
        let method: unsafe extern "system" fn(*mut c_void, $($t),*) -> HRESULT =
            std::mem::transmute(*table.add($n));
        method(object, $($v),*)
    }};
}

const RELEASE: usize = 2;
const SHOW: usize = 3;
const SET_FILE_TYPES: usize = 4;
const SET_OPTIONS: usize = 9;
const GET_OPTIONS: usize = 10;
const SET_TITLE: usize = 17;
const GET_RESULT: usize = 20;
const GET_DISPLAY_NAME: usize = 5;

/// One path, or nothing when the user gave up.
pub fn pick(owner: HWND, ask: Ask) -> Option<PathBuf> {
    let folder = ask == Ask::Folder;
    unsafe {
        CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
        let mut dialog: *mut c_void = std::ptr::null_mut();
        let made = CoCreateInstance(
            &FILE_OPEN_DIALOG,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_FILE_OPEN_DIALOG,
            &mut dialog,
        );
        if made < 0 || dialog.is_null() {
            return None;
        }
        let mut options = 0u32;
        call!(dialog, GET_OPTIONS, (*mut u32), &mut options);
        options |= FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        if folder {
            options |= FOS_PICKFOLDERS;
        }
        call!(dialog, SET_OPTIONS, (u32), options);
        let title = wide(match ask {
            Ask::Folder => tr!("The folder of the mod", "Папка мода"),
            Ask::Font => tr!("A font file", "Файл шрифта"),
        });
        call!(dialog, SET_TITLE, (*const u16), title.as_ptr());
        let (name, mask) = (wide(tr!("Fonts", "Шрифты")), wide("*.ttf;*.otf;*.ttc;*.otc"));
        if !folder {
            // A pair of a name and a mask.
            let types = [name.as_ptr(), mask.as_ptr()];
            call!(dialog, SET_FILE_TYPES, (u32, *const *const u16), 1, types.as_ptr());
        }
        let mut out = None;
        let mut item: *mut c_void = std::ptr::null_mut();
        if call!(dialog, SHOW, (HWND), owner) >= 0
            && call!(dialog, GET_RESULT, (*mut *mut c_void), &mut item) >= 0
            && !item.is_null()
        {
            let mut path: *mut u16 = std::ptr::null_mut();
            if call!(item, GET_DISPLAY_NAME, (i32, *mut *mut u16), SIGDN_FILESYSPATH, &mut path) >= 0 {
                let len = (0..).take_while(|&i| *path.add(i) != 0).count();
                out = Some(OsString::from_wide(std::slice::from_raw_parts(path, len)).into());
                CoTaskMemFree(path as *const _);
            }
            call!(item, RELEASE, (),);
        }
        call!(dialog, RELEASE, (),);
        out
    }
}

/// The first of the files dropped on the window.
pub fn dropped(drop: HDROP) -> PathBuf {
    unsafe {
        let len = DragQueryFileW(drop, 0, std::ptr::null_mut(), 0) as usize;
        let mut path = vec![0u16; len + 1];
        DragQueryFileW(drop, 0, path.as_mut_ptr(), len as u32 + 1);
        DragFinish(drop);
        OsString::from_wide(&path[..len]).into()
    }
}
