//! This popup is owned by the host. Only IDs returned by TrackPopupMenu
//! are accepted, never WM_COMMAND data supplied to the browser window.
use crate::{
    app::App,
    bookmarks::Bookmark,
    budget::{Budget, MIB},
    lifecycle::{Mode, Policy},
    sites,
};
use std::time::Duration;
use windows::{
    Win32::{Foundation::POINT, Graphics::Gdi::ClientToScreen, UI::WindowsAndMessaging::*},
    core::{HSTRING, Result},
};

pub enum Choice {
    Policy(Policy),
    Tab,
    Site(String),
}

struct Menu(HMENU);

impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyMenu(self.0);
        }
    }
}

impl Menu {
    fn new() -> Result<Self> {
        unsafe { CreatePopupMenu().map(Self) }
    }

    fn add(&self, flags: MENU_ITEM_FLAGS, id: usize, text: &str) -> Result<()> {
        unsafe { AppendMenuW(self.0, flags, id, &HSTRING::from(text)) }
    }

    fn action<T>(&self, items: &mut Vec<T>, name: &str, choice: T, selected: bool) -> Result<()> {
        items.push(choice);
        self.add(
            if selected { MF_CHECKED } else { MF_STRING },
            items.len(),
            name,
        )
    }

    fn options(
        &self,
        items: &mut Vec<Choice>,
        name: &str,
        options: impl Iterator<Item = (String, Policy, bool)>,
    ) -> Result<()> {
        let child = Menu::new()?;
        for (label, mut policy, selected) in options {
            policy.mode = Mode::Custom;
            child.action(items, &label, Choice::Policy(policy), selected)?;
        }
        self.submenu(name, child)
    }

    fn submenu(&self, name: &str, child: Self) -> Result<()> {
        self.add(MF_POPUP, child.0.0 as usize, name)?;
        // The parent now owns and destroys the submenu.
        std::mem::forget(child);
        Ok(())
    }
}

fn interval(seconds: u64) -> String {
    match seconds {
        0 => "Off".into(),
        n if n.is_multiple_of(60) => format!("{} min", n / 60),
        n => format!("{n} sec"),
    }
}

fn warm(count: usize) -> String {
    if count == usize::MAX {
        "Unlimited".into()
    } else {
        count.to_string()
    }
}

fn budget(limit: Budget) -> String {
    match limit {
        Budget::Off => "Off".into(),
        Budget::Automatic => "Automatic".into(),
        Budget::Fixed(bytes) => format!("{} MiB", bytes / MIB),
    }
}

pub fn show(app: &App, current: Policy, custom: Policy) -> Result<Option<Choice>> {
    let root = Menu::new()?;
    let mut items = Vec::new();
    let status = match (current.budget, current.target) {
        (Budget::Off, _) => "No RAM target".to_owned(),
        (_, Some(bytes)) if app.resident.is_some() => {
            let state = if app.resident.is_some_and(|usage| usage > bytes) {
                " · Over target"
            } else {
                ""
            };
            format!("Target {} MiB{state}", bytes / MIB)
        }
        _ => "Budget unavailable".to_owned(),
    };
    root.add(MF_GRAYED, 0, &format!("{}   ·   {status}", app.reading))?;
    root.add(MF_SEPARATOR, 0, "")?;
    for (label, mode) in [
        ("&Eco", Mode::Eco),
        ("&Balanced", Mode::Balanced),
        ("&Performance", Mode::Performance),
        ("&Custom", Mode::Custom),
    ] {
        let policy = if mode == Mode::Custom {
            custom
        } else {
            Policy::preset(mode)
        };
        root.action(
            &mut items,
            label,
            Choice::Policy(policy),
            current.mode == mode,
        )?;
    }
    root.add(MF_SEPARATOR, 0, "")?;
    let mut limits = vec![Budget::Automatic, Budget::Off];
    limits.extend([512, 1024, 2048, 4096].map(|mib| Budget::Fixed(mib * MIB)));
    if !limits.contains(&current.budget) {
        limits.push(current.budget);
    }
    root.options(
        &mut items,
        &format!("&RAM budget\t{}", budget(current.budget)),
        limits.into_iter().map(|value| {
            let label = match value {
                Budget::Automatic => "&Automatic".into(),
                Budget::Off => "&Off".into(),
                _ => format!("&{}", budget(value)),
            };
            (
                label,
                Policy {
                    budget: value,
                    ..current
                },
                current.budget == value,
            )
        }),
    )?;
    root.options(
        &mut items,
        &format!("&Warm tabs\t{}", warm(current.warm_limit)),
        [0, 1, 2, 4, 6, 10, usize::MAX].into_iter().map(|value| {
            (
                if value == 0 {
                    "&0".to_owned()
                } else {
                    warm(value)
                },
                Policy {
                    warm_limit: value,
                    ..current
                },
                current.warm_limit == value,
            )
        }),
    )?;
    root.options(
        &mut items,
        &format!("&Suspend after\t{}", interval(current.idle.as_secs())),
        [30, 60, 300, 600, 1800].into_iter().map(|value| {
            let idle = Duration::from_secs(value);
            (
                if value == 300 {
                    "&5 min".to_owned()
                } else {
                    interval(value)
                },
                Policy { idle, ..current },
                current.idle == idle,
            )
        }),
    )?;
    root.options(
        &mut items,
        &format!(
            "&Unload after\t{}",
            interval(current.unload.unwrap_or_default().as_secs())
        ),
        [0, 300, 900, 1800, 3600, 7200].into_iter().map(|value| {
            let unload = (value != 0).then(|| Duration::from_secs(value));
            (
                if value == 0 {
                    "&Off".to_owned()
                } else {
                    interval(value)
                },
                Policy { unload, ..current },
                current.unload == unload,
            )
        }),
    )?;
    root.add(MF_SEPARATOR, 0, "")?;
    let tab = &app.tabs[app.active];
    root.action(
        &mut items,
        "Keep this &tab awake\tCtrl+Shift+K",
        Choice::Tab,
        tab.protected,
    )?;
    if let Some(host) = sites::host(&tab.url) {
        // Escape mnemonic characters and limit width even for unusual hosts.
        let label = if host.chars().count() > 48 {
            let suffix: String = host.chars().skip(host.chars().count() - 47).collect();
            format!("…{suffix}")
        } else {
            host.clone()
        };
        root.action(
            &mut items,
            &format!("&Keep {} awake", label.replace('&', "&&")),
            Choice::Site(host),
            tab.site_protected,
        )?;
    }
    choose(app, &root, items, app.layout.width - 11.)
}

pub enum BookmarkChoice {
    Save,
    Remove(usize),
    Open(usize),
}

pub fn bookmarks(
    app: &App,
    current: Option<&Bookmark>,
    saved: Option<usize>,
) -> Result<Option<BookmarkChoice>> {
    let root = Menu::new()?;
    let mut items = Vec::new();
    if let Some(index) = saved {
        root.action(
            &mut items,
            "&Remove this bookmark\tCtrl+D",
            BookmarkChoice::Remove(index),
            false,
        )?;
    } else if current.is_some() {
        root.action(
            &mut items,
            "&Bookmark this page\tCtrl+D",
            BookmarkChoice::Save,
            false,
        )?;
    } else {
        root.add(MF_GRAYED, 0, "Bookmark this page\tCtrl+D")?;
    }
    root.add(MF_SEPARATOR, 0, "")?;
    if app.bookmarks.is_empty() {
        root.add(MF_GRAYED, 0, "No bookmarks yet")?;
    } else {
        root.add(MF_GRAYED, 0, "Open in a new tab")?;
        let remove = Menu::new()?;
        for (i, bookmark) in app.bookmarks.iter().enumerate() {
            let mut label = bookmark.label();
            if i < 9 {
                label = format!("&{}   {label}", i + 1);
            }
            root.action(
                &mut items,
                &label,
                BookmarkChoice::Open(i),
                saved == Some(i),
            )?;
            remove.action(&mut items, &label, BookmarkChoice::Remove(i), false)?;
        }
        root.add(MF_SEPARATOR, 0, "")?;
        root.submenu("&Delete a bookmark", remove)?;
    }
    choose(app, &root, items, app.layout.star().right)
}

fn choose<T>(app: &App, root: &Menu, mut items: Vec<T>, right: f32) -> Result<Option<T>> {
    let mut point = POINT {
        x: app.layout.px(right),
        y: app.layout.px(88.),
    };
    unsafe {
        ClientToScreen(app.hwnd, &mut point).ok()?;
        let command = TrackPopupMenu(
            root.0,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTALIGN,
            point.x,
            point.y,
            None,
            app.hwnd,
            None,
        )
        .0 as usize;
        Ok(if (1..=items.len()).contains(&command) {
            Some(items.swap_remove(command - 1))
        } else {
            None
        })
    }
}
