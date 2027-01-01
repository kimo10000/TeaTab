use std::{cell::RefCell, ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{Dialogs::*, EM_SETLIMITTEXT},
            WindowsAndMessaging::*,
        },
    },
    core::{Error, PCWSTR, PWSTR, Result, w},
};

thread_local! {static NAME:RefCell<Option<String>>=const{RefCell::new(None)};}

unsafe extern "system" fn name_dialog(h: HWND, msg: u32, wp: WPARAM, _: LPARAM) -> isize {
    unsafe {
        match msg {
            WM_INITDIALOG => {
                if let Ok(edit) = GetDlgItem(Some(h), 101) {
                    SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(48)), None);
                }
            }
            WM_COMMAND if wp.0 as u16 == IDOK.0 as u16 => {
                let mut buf = [0; 50];
                let n = GetDlgItemTextW(h, 101, &mut buf) as usize;
                let value = String::from_utf16_lossy(&buf[..n]).trim().to_string();
                if !value.is_empty() {
                    NAME.set(Some(value));
                    let _ = EndDialog(h, 1);
                }
            }
            WM_COMMAND if wp.0 as u16 == IDCANCEL.0 as u16 => {
                let _ = EndDialog(h, 0);
            }
            _ => return 0,
        }
    }
    1
}

pub fn folder(owner: HWND) -> Result<Option<String>> {
    NAME.set(None);
    let r = unsafe {
        DialogBoxParamW(
            Some(GetModuleHandleW(None)?.into()),
            PCWSTR(std::ptr::without_provenance(120)),
            Some(owner),
            Some(name_dialog),
            LPARAM(0),
        )
    };
    if r < 0 {
        return Err(Error::from_thread());
    }
    Ok(NAME.take())
}

pub fn backup(owner: HWND, save: bool) -> Result<Option<PathBuf>> {
    pick(owner, save, false)
}
pub fn filters(owner: HWND) -> Result<Option<PathBuf>> {
    pick(owner, false, true)
}
fn pick(owner: HWND, save: bool, list: bool) -> Result<Option<PathBuf>> {
    let mut dest = vec![0u16; 32768];
    let mut cfg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: if list {
            w!("Filter lists (*.txt)\0*.txt\0\0")
        } else {
            w!("TeaTab bookmarks (*.tsv)\0*.tsv\0\0")
        },
        lpstrDefExt: if list { w!("txt") } else { w!("tsv") },
        lpstrFile: PWSTR(dest.as_mut_ptr()),
        nMaxFile: dest.len() as u32,
        lpstrTitle: if list {
            w!("Import filter list")
        } else if save {
            w!("Export bookmarks to a new file")
        } else {
            w!("Merge TeaTab bookmarks")
        },
        Flags: OFN_EXPLORER
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_HIDEREADONLY
            | if save {
                OFN_NOTESTFILECREATE
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let chosen = unsafe {
        if save {
            GetSaveFileNameW(&mut cfg)
        } else {
            GetOpenFileNameW(&mut cfg)
        }
    };
    if !chosen.as_bool() {
        if unsafe { CommDlgExtendedError() }.0 != 0 {
            return Err(Error::from(E_FAIL));
        }
        return Ok(None);
    }
    let len = dest
        .iter()
        .position(|c| *c == 0)
        .ok_or(Error::from(E_FAIL))?;
    let path = PathBuf::from(OsString::from_wide(&dest[..len]));
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(if list { "txt" } else { "tsv" }))
    {
        return Err(Error::from(E_INVALIDARG));
    }
    Ok(Some(path))
}
