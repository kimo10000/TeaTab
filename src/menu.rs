//! This popup is owned by the host. Only IDs returned by TrackPopupMenu
//! are accepted, never WM_COMMAND data supplied to the browser window.
use crate::{
    app::App,
    bookmarks::Bookmark,
    budget::{Budget, MIB},
    downloads,
    lifecycle::{Mode, Policy},
    permissions::Permission,
    sites,
};
use std::time::Duration;
use windows::{
    Win32::{Foundation::POINT, Graphics::Gdi::ClientToScreen, UI::WindowsAndMessaging::*},
    core::{HSTRING, Result},
};

pub enum Choice {
    Compare,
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
    if !app.private {
        root.add(MF_SEPARATOR, 0, "")?;
        root.action(
            &mut items,
            "Compare &next-tab retention",
            Choice::Compare,
            app.trial.is_some(),
        )?;
        if let Some(t) = &app.trial {
            root.add(
                MF_GRAYED,
                0,
                &format!("Two warm tabs · {} switches", t.switches),
            )?;
            root.add(
                MF_GRAYED,
                0,
                &format!(
                    "Hits · LRU {} · Prediction {}",
                    t.lru_hits, t.predicted_hits
                ),
            )?;
            root.add(MF_GRAYED, 0, "Simulation only · Turn off to erase")?;
        }
    }
    choose(app, &root, items, app.layout.width - 11.)
}

pub enum BookmarkChoice {
    Save,
    Remove(usize),
    Open(usize),
    Move(Option<String>),
    Import,
    Export,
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
        let mut folders = std::collections::BTreeMap::new();
        for (i, bookmark) in app.bookmarks.iter().enumerate() {
            let mut label = bookmark.label();
            if i < 9 {
                label = format!("&{}   {label}", i + 1);
            }
            if !bookmark.folder.is_empty() && !folders.contains_key(&bookmark.folder) {
                folders.insert(&bookmark.folder, Menu::new()?);
            }
            let list = folders.get(&bookmark.folder).unwrap_or(&root);
            list.action(
                &mut items,
                &label,
                BookmarkChoice::Open(i),
                saved == Some(i),
            )?;
            remove.action(&mut items, &label, BookmarkChoice::Remove(i), false)?;
        }
        let destinations = Menu::new()?;
        destinations.action(
            &mut items,
            "&New folder…",
            BookmarkChoice::Move(None),
            false,
        )?;
        destinations.action(
            &mut items,
            "&Unfiled",
            BookmarkChoice::Move(Some(String::new())),
            false,
        )?;
        for (name, links) in folders {
            let label = name.replace('&', "&&");
            root.submenu(&label, links)?;
            destinations.action(
                &mut items,
                &label,
                BookmarkChoice::Move(Some(name.clone())),
                saved.is_some_and(|i| app.bookmarks[i].folder == *name),
            )?;
        }
        if saved.is_some() {
            root.submenu("&Move this bookmark", destinations)?;
        }
        root.add(MF_SEPARATOR, 0, "")?;
        root.submenu("&Delete a bookmark", remove)?;
    }
    root.add(MF_SEPARATOR, 0, "")?;
    root.action(
        &mut items,
        "&Import TeaTab bookmarks…",
        BookmarkChoice::Import,
        false,
    )?;
    if !app.bookmarks.is_empty() {
        root.action(
            &mut items,
            "&Export TeaTab bookmarks…",
            BookmarkChoice::Export,
            false,
        )?;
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

pub const INLINE_FILTER_HOST: usize = 80;

pub enum Tool {
    Subscription(crate::lists::Source),
    CheckUpdates,
    InstallUpdate,
    CancelUpdate,
    AutoInstall,
    ReleasePage,
    ImportList,
    RecoverList,
    RefreshLists,
    AutomaticLists,
    Cosmetics,
    ToggleFiltering,
    FilterException(String),
    Private,
    History,
    Downloads,
    Bookmarks,
    Memory,
    TaskManager,
    Settings,
    ToggleHistory,
    RestoreSetting,
    Passwords,
    ClearPasswords,
    ClearRuntime,
    Recover,
    Discard,
    Grant(String, Permission),
    ResetGrants,
    Visit(String),
    DeleteVisit(String),
    ClearList,
    Transfer(usize, downloads::Command),
    BrowserDownloads,
    ClearDownloads,
}

pub fn tools(app: &App) -> Result<Option<Tool>> {
    let root = Menu::new()?;
    let mut items = Vec::new();
    root.add(
        MF_GRAYED,
        0,
        if app.private {
            "TeaTab   ·   Private window"
        } else {
            "TeaTab"
        },
    )?;
    root.action(
        &mut items,
        "New &private window\tCtrl+Shift+N",
        Tool::Private,
        false,
    )?;
    if !app.private {
        root.action(
            &mut items,
            "&Bookmarks\tCtrl+Shift+O",
            Tool::Bookmarks,
            false,
        )?;
        root.action(&mut items, "&History\tCtrl+H", Tool::History, false)?;
    }
    root.action(&mut items, "&Downloads\tCtrl+J", Tool::Downloads, false)?;
    root.add(MF_SEPARATOR, 0, "")?;
    let shield = Menu::new()?;
    let config = app.blocker.config();
    shield.add(
        MF_GRAYED,
        0,
        &format!("{} blocked in this window", app.blocker.total()),
    )?;
    if app.tabs[app.active]
        .page
        .as_ref()
        .is_some_and(|p| !p.filtering)
    {
        shield.add(MF_GRAYED, 0, "Filtering unavailable in this tab")?;
    }
    shield.action(
        &mut items,
        "&Block ads and trackers",
        Tool::ToggleFiltering,
        !config.disabled,
    )?;
    if let Some(host) = app.filter_host() {
        let label = if host.len() > INLINE_FILTER_HOST {
            "&Allow on this site…".to_string()
        } else {
            format!("&Allow on {}", host.replace('&', "&&"))
        };
        shield.action(
            &mut items,
            &label,
            Tool::FilterException(host.clone()),
            config.exceptions.contains(&host),
        )?;
    }
    if !app.private {
        use crate::lists::Source;
        let service = &app.lists;
        let active = service.status;
        if service.busy() {
            shield.add(
                MF_GRAYED,
                0,
                "Loading lists… Wait before reloading the page",
            )?;
        } else if !config.disabled && service.unreadable {
            shield.add(
                MF_GRAYED,
                0,
                "Saved lists unavailable · starter rules active",
            )?;
            shield.action(
                &mut items,
                "Back up and reset &lists…",
                Tool::RecoverList,
                false,
            )?;
        } else if !config.disabled {
            let lists = Menu::new()?;
            if service.failed {
                lists.add(MF_GRAYED, 0, "List operation failed · previous rules kept")?;
            }
            lists.add(MF_GRAYED, 0, "Download from easylist.to")?;
            for (source, label) in [
                (Source::EasyList, "&EasyList"),
                (Source::EasyPrivacy, "Easy&Privacy"),
            ] {
                lists.action(
                    &mut items,
                    label,
                    Tool::Subscription(source),
                    active.has(source),
                )?;
            }
            if active.online() {
                lists.action(
                    &mut items,
                    "Update every fo&ur days",
                    Tool::AutomaticLists,
                    config.auto_update,
                )?;
                lists.action(&mut items, "Update &now", Tool::RefreshLists, false)?;
            }
            lists.add(MF_SEPARATOR, 0, "")?;
            lists.action(
                &mut items,
                if active.has(Source::Custom) {
                    "Replace &imported list…"
                } else {
                    "&Import local list…"
                },
                Tool::ImportList,
                false,
            )?;
            if active.has(Source::Custom) {
                lists.action(
                    &mut items,
                    "&Remove imported list",
                    Tool::Subscription(Source::Custom),
                    false,
                )?;
            }
            shield.submenu("Filter &lists", lists)?;
            shield.action(
                &mut items,
                "&Hide matching elements",
                Tool::Cosmetics,
                config.cosmetics,
            )?;
        }
    }
    shield.add(MF_GRAYED, 0, "Reload to apply changes to this page")?;
    root.submenu("Ad &filtering", shield)?;
    let grants = Menu::new()?;
    if let Some(key) = app.page_origin().filter(|k| k.len() <= 92) {
        grants.add(MF_GRAYED, 0, &key.replace('&', "&&"))?;
        grants.add(MF_GRAYED, 0, "Allow in this window")?;
        for (label, kind) in [
            ("&Camera", Permission::Camera),
            ("&Microphone", Permission::Microphone),
            ("&Location", Permission::Location),
            ("&Notifications", Permission::Notifications),
            ("&Read clipboard", Permission::Clipboard),
        ] {
            grants.action(
                &mut items,
                label,
                Tool::Grant(key.clone(), kind),
                app.grants.allowed(&key, &key, kind),
            )?;
        }
    } else {
        grants.add(MF_GRAYED, 0, "Open a secure page first")?;
    }
    grants.add(MF_SEPARATOR, 0, "")?;
    grants.action(
        &mut items,
        "Re&voke all in this window",
        Tool::ResetGrants,
        false,
    )?;
    root.submenu("Site &access", grants)?;
    root.action(
        &mut items,
        "&Task manager\tShift+Esc",
        Tool::TaskManager,
        false,
    )?;
    root.action(
        &mut items,
        "&Memory and performance\tCtrl+Shift+M",
        Tool::Memory,
        false,
    )?;
    if !app.private {
        root.action(&mut items, "&Settings\tCtrl+,", Tool::Settings, false)?;
        let updates = Menu::new()?;
        updates.add(
            MF_GRAYED,
            0,
            &format!("Installed   {}", crate::updates::INSTALLED),
        )?;
        if app.install.available {
            updates.action(
                &mut items,
                "&Automatically update on exit",
                Tool::AutoInstall,
                app.install.policy.automatic,
            )?;
        }
        if app.install.busy() || app.install.staged() {
            updates.add(
                MF_GRAYED,
                0,
                if app.install.staged() {
                    "Verified · installs on exit"
                } else {
                    "Downloading and verifying…"
                },
            )?;
            updates.action(
                &mut items,
                "Cancel &pending update",
                Tool::CancelUpdate,
                false,
            )?;
        } else if app.updates.busy() {
            updates.add(MF_GRAYED, 0, "Checking GitHub…")?;
        } else {
            if app.install.failed {
                updates.add(MF_GRAYED, 0, "Update incomplete · check again")?;
            }
            if let Some(offer) = app.updates.latest {
                updates.add(MF_GRAYED, 0, &format!("Latest stable   {}", offer.version))?;
                if app.install.available && offer.installable() {
                    updates.action(&mut items, "&Install on exit…", Tool::InstallUpdate, false)?;
                }
                updates.action(
                    &mut items,
                    "View &release on GitHub",
                    Tool::ReleasePage,
                    false,
                )?;
            } else if app.updates.failed {
                updates.add(MF_GRAYED, 0, "Latest release unavailable")?;
            }
            updates.action(&mut items, "&Check for updates…", Tool::CheckUpdates, false)?;
        }
        root.submenu("TeaTab &updates", updates)?;
        recovery(app, &root, &mut items)?;
    }
    choose(app, &root, items, app.layout.width - 6.)
}

fn recovery(app: &App, root: &Menu, items: &mut Vec<Tool>) -> Result<()> {
    if let Some(saved) = app.pending() {
        root.add(MF_SEPARATOR, 0, "")?;
        let label = if saved.clean {
            "&Reopen saved session"
        } else {
            "&Recover after crash"
        };
        root.action(
            items,
            &format!("{label}   ·   {} tabs", saved.tabs.len()),
            Tool::Recover,
            false,
        )?;
        root.action(items, "Dis&card saved session…", Tool::Discard, false)?;
    }
    Ok(())
}

pub fn settings(app: &App) -> Result<Option<Tool>> {
    let root = Menu::new()?;
    let mut items = Vec::new();
    let prefs = &app.prefs;
    root.add(MF_GRAYED, 0, "Settings   ·   This profile")?;
    root.action(
        &mut items,
        "Save browsing &history",
        Tool::ToggleHistory,
        prefs.history,
    )?;
    if app.journal.is_some() {
        root.action(
            &mut items,
            "&Restore tabs on startup",
            Tool::RestoreSetting,
            prefs.restore,
        )?;
    } else {
        root.add(MF_GRAYED, 0, "Recovery unavailable in this window")?;
    }
    if app.tabs.iter().any(|t| t.page.is_some()) {
        root.action(
            &mut items,
            "Offer to save &passwords",
            Tool::Passwords,
            prefs.passwords,
        )?;
    }
    root.action(&mut items, "&Memory and performance", Tool::Memory, false)?;
    root.add(MF_SEPARATOR, 0, "")?;
    if app.tabs.iter().any(|t| t.page.is_some()) {
        root.action(
            &mut items,
            "Clear WebView2 browsing &data (history only)…",
            Tool::ClearRuntime,
            false,
        )?;
        root.action(
            &mut items,
            "D&elete saved passwords…",
            Tool::ClearPasswords,
            false,
        )?;
    } else {
        root.add(MF_GRAYED, 0, "Open a page to manage WebView2 data")?;
    }
    choose(app, &root, items, app.layout.width - 6.)
}

pub fn history(app: &App, visits: &[Bookmark]) -> Result<Option<Tool>> {
    let root = Menu::new()?;
    let mut items = Vec::new();
    root.add(
        MF_GRAYED,
        0,
        if app.prefs.history {
            "History   ·   Most recent first"
        } else {
            "History   ·   Recording paused"
        },
    )?;
    root.action(
        &mut items,
        "&Save browsing history",
        Tool::ToggleHistory,
        app.prefs.history,
    )?;
    if visits.is_empty() {
        root.add(MF_GRAYED, 0, "No recent pages")?;
    } else {
        let remove = Menu::new()?;
        for (i, link) in visits.iter().enumerate() {
            let label = if i < 9 {
                format!("&{}   {}", i + 1, link.label())
            } else {
                link.label()
            };
            remove.action(
                &mut items,
                &label,
                Tool::DeleteVisit(link.url.clone()),
                false,
            )?;
        }
        root.submenu("&Delete an entry", remove)?;
        root.action(&mut items, "&Clear TeaTab history…", Tool::ClearList, false)?;
        root.add(MF_SEPARATOR, 0, "")?;
        for (i, link) in visits.iter().enumerate() {
            let label = if i < 9 {
                format!("&{}   {}", i + 1, link.label())
            } else {
                link.label()
            };
            root.action(&mut items, &label, Tool::Visit(link.url.clone()), false)?;
        }
    }
    choose(app, &root, items, app.layout.width - 6.)
}

pub fn downloads(app: &App) -> Result<Option<Tool>> {
    let root = Menu::new()?;
    let mut items = Vec::new();
    root.add(MF_GRAYED, 0, "Downloads   ·   This window")?;
    if app.tabs[app.active].page.is_some() {
        root.action(
            &mut items,
            "Open &browser downloads",
            Tool::BrowserDownloads,
            false,
        )?;
    }
    if app.transfers.is_empty() {
        root.add(MF_GRAYED, 0, "No transfers yet")?;
    } else {
        let mut ordinal = 0;
        for (i, op) in app.transfers.iter().enumerate().rev() {
            let Ok(info) = downloads::status(op) else {
                root.add(MF_GRAYED, 0, "Transfer unavailable")?;
                continue;
            };
            if info.active || info.resumable {
                let task = Menu::new()?;
                let (label, cmd) = if info.active {
                    ("&Pause", downloads::Command::Pause)
                } else {
                    ("&Resume", downloads::Command::Resume)
                };
                task.action(&mut items, label, Tool::Transfer(i, cmd), false)?;
                task.action(
                    &mut items,
                    "&Cancel",
                    Tool::Transfer(i, downloads::Command::Cancel),
                    false,
                )?;
                ordinal += 1;
                let caption = if ordinal <= 9 {
                    format!("&{ordinal}   {}", info.caption)
                } else {
                    info.caption
                };
                root.submenu(&caption, task)?;
            } else {
                root.add(MF_GRAYED, 0, &info.caption)?;
            }
        }
        root.action(
            &mut items,
            "&Clear finished items",
            Tool::ClearDownloads,
            false,
        )?;
    }
    choose(app, &root, items, app.layout.width - 6.)
}
