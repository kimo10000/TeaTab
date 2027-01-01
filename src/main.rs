#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod bookmarks;
#[cfg(any(windows, test))]
mod budget;
#[cfg(any(windows, test))]
mod lifecycle;
#[cfg(any(windows, test))]
mod navigation;
#[cfg(any(windows, test))]
mod sites;

#[cfg(not(windows))]
fn main() {
    eprintln!("TeaTab requires Windows 10 or 11 and Microsoft Edge WebView2 Evergreen.");
    std::process::exit(1);
}

#[cfg(windows)]
mod activity;
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod chrome;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod memory;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod recovery;

#[cfg(windows)]
fn main() {
    use windows::{Win32::UI::WindowsAndMessaging::*, core::*};
    if let Err(e) = app::run() {
        if std::env::var_os("TEATAB_DIAGNOSTICS").is_some() {
            eprintln!("TeaTab error: {e:?}");
            std::process::exit(1);
        }
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(format!("TeaTab could not start.\n{e}")),
                w!("TeaTab"),
                MB_ICONERROR,
            );
        }
        std::process::exit(1);
    }
}
