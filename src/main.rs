#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod blocking;
#[cfg(any(windows, test))]
mod bookmarks;
#[cfg(any(windows, test))]
mod budget;
#[cfg(windows)]
mod https;
#[cfg(windows)]
mod installer;
#[cfg(any(windows, test))]
mod lifecycle;
#[cfg(any(windows, test))]
mod lists;
#[cfg(any(windows, test))]
mod metrics;
#[cfg(any(windows, test))]
mod navigation;
#[cfg(any(windows, test))]
mod permissions;
#[cfg(any(windows, test))]
mod private_dir;
#[cfg(any(windows, test))]
mod profile;
#[cfg(any(windows, test))]
mod retention;
#[cfg(any(windows, test))]
mod sites;
#[cfg(any(windows, test))]
mod updates;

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
mod cosmetic;
#[cfg(windows)]
mod dialogs;
#[cfg(windows)]
mod downloads;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod filtering;
#[cfg(windows)]
mod memory;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod recovery;
#[cfg(windows)]
mod subscriptions;

#[cfg(windows)]
fn main() {
    use windows::{Win32::UI::WindowsAndMessaging::*, core::*};
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--check-runtime")) {
        // Setup probes the actual statically linked loader before installing.
        let mut version = PWSTR::null();
        let result = unsafe {
            webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version)
        };
        if result.is_err() || version.is_null() || webview2_com::take_pwstr(version).is_empty() {
            std::process::exit(2);
        }
        return;
    }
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
