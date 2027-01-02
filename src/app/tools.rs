//! Host commands run on the window thread, outside WebView2 callbacks.
use super::*;
use crate::{
    downloads,
    menu::Tool,
    permissions,
    profile::{self, Snapshot, Visit},
};

pub(super) struct PrivateDirectory(pub std::path::PathBuf);
impl PrivateDirectory {
    pub(super) fn create() -> Result<Self> {
        let path =
            std::env::temp_dir().join(format!("TeaTab-private-{:?}", unsafe { CoCreateGuid()? }));
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }
}
impl Drop for PrivateDirectory {
    fn drop(&mut self) {
        let removed = crate::private_dir::remove(&self.0);
        trace_state(
            0,
            if removed {
                "private cleanup complete"
            } else {
                "private cleanup pending"
            },
        );
    }
}

impl App {
    pub fn pending(&self) -> Option<&Snapshot> {
        self.journal.as_ref()?.pending.as_ref()
    }
    pub fn filter_host(&self) -> Option<String> {
        crate::sites::host(&self.current_bookmark()?.url)
    }
    fn set_filter(&mut self, site: Option<String>) -> Result<()> {
        let current = self.blocker.config();
        let mut next = current.clone();
        let state = if let Some(host) = site {
            if host.len() > menu::INLINE_FILTER_HOST {
                let action = if current.exceptions.contains(&host) {
                    "Remove the filter exception for this host?"
                } else {
                    "Allow ads and trackers on this host?"
                };
                if !self.confirm(&format!("{action}\n\n{host}")) {
                    return Ok(());
                }
            }
            if self.filter_host().as_ref() != Some(&host) {
                return Ok(());
            }
            next.toggle_site(host);
            "filter exception changed"
        } else {
            next.disabled = !current.disabled;
            if next.disabled {
                "filtering disabled"
            } else {
                "filtering enabled"
            }
        };
        if !next.valid() {
            self.notify(
                "Could not save this site. TeaTab supports up to 512 exact host exceptions.",
            );
            return Ok(());
        }
        if !self.private {
            profile::save_filtering(&self.dir, &current, &next)?;
        }
        let resume = current.disabled && !next.disabled;
        self.blocker.configure(next);
        if !self.private && resume {
            self.lists.restore(&self.dir);
        }
        trace_state(0, state);
        Ok(())
    }
    pub fn page_origin(&self) -> Option<String> {
        permissions::origin(&self.current_bookmark()?.url)
    }
    pub(super) fn notify(&self, message: &str) {
        if std::env::var_os("TEATAB_DIAGNOSTICS").is_some() {
            trace_state(0, "profile operation unavailable");
        } else {
            unsafe {
                MessageBoxW(
                    Some(self.hwnd),
                    &HSTRING::from(message),
                    w!("TeaTab"),
                    MB_ICONWARNING,
                );
            }
        }
    }
    fn confirm(&self, message: &str) -> bool {
        unsafe {
            MessageBoxW(
                Some(self.hwnd),
                &HSTRING::from(message),
                w!("TeaTab"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            ) == IDYES
        }
    }
    pub(super) fn can_exit(&self) -> bool {
        !self.transfers.iter().any(downloads::ongoing)
            || self
                .confirm("Downloads are still in progress. Close this window and interrupt them?")
    }
    pub(super) fn remember_visit(&mut self, index: usize) {
        if self.private {
            return;
        }
        let t = &mut self.tabs[index];
        let Some(page) = &t.page else { return };
        if !page.verified_get(&t.url) {
            t.session_url = None;
            return;
        }
        let Some(item) = Bookmark::new(&t.url, &t.title) else {
            t.session_url = None;
            return;
        };
        t.session_url = Some(item.url.clone());
        if profile::update_history(&self.dir, Visit::Record(item)).is_err() && !self.history_warning
        {
            self.history_warning = true;
            self.notify("TeaTab could not update history. The existing file has been preserved.");
        }
    }
    pub(super) fn save_session(&mut self, clean: bool) -> bool {
        if !self.prefs.restore || self.private {
            return true;
        }
        let Some(j) = self.journal.as_mut() else {
            return false;
        };
        if j.pending.is_some() {
            return true;
        }
        let snapshot = Snapshot::capture(
            self.tabs.iter().map(|tab| tab.session_url.as_deref()),
            self.active,
            clean,
        );
        let saved = j.checkpoint(snapshot).is_ok();
        if !saved && !self.session_warning {
            self.session_warning = true;
            self.notify(
                "The session could not be saved. The previous snapshot has been preserved.",
            );
        }
        saved
    }
    pub(super) fn restore_tabs(&mut self) -> Result<()> {
        let Some(j) = &mut self.journal else {
            return Ok(());
        };
        let Some(mut snapshot) = j.pending.take() else {
            return Ok(());
        };
        // Mark the record dirty before any site can cause another crash.
        snapshot.clean = false;
        if let Err(e) = j.checkpoint(snapshot.clone()) {
            j.pending = Some(snapshot);
            return Err(e.into());
        }
        if self.tabs.len() == 1 && self.tabs[0].url.is_empty() && self.tabs[0].page.is_none() {
            self.tabs.clear();
        }
        let offset = self.tabs.len();
        for url in snapshot.tabs {
            self.defer(url);
        }
        self.select(offset + snapshot.active)?;
        trace_state(0, "session reopened");
        Ok(())
    }

    pub(super) fn persist(&mut self, next: Preferences) -> Result<()> {
        if !self.private {
            next.save(&self.dir, &self.prefs)?;
            trace_state(0, "settings saved");
        }
        self.prefs = next;
        Ok(())
    }

    fn apply_passwords(&self, enabled: bool) -> Result<()> {
        // The setting is shared by every controller in this profile.
        {
            let page = self
                .tabs
                .iter()
                .find_map(|t| t.page.as_ref())
                .ok_or(Error::from(E_FAIL))?;
            page.passwords(enabled)?;
            trace_state(
                0,
                if enabled {
                    "password prompts enabled"
                } else {
                    "password prompts disabled"
                },
            );
        }
        Ok(())
    }

    pub(super) fn check_update(&mut self, automatic: bool) {
        if !self.install.busy()
            && !self.install.staged()
            && self
                .updates
                .begin(self.private, crate::https::latest_release)
        {
            self.install.automatic_check = automatic;
            trace_state(0, "update check started");
        }
    }

    fn offer_install(&mut self, offer: crate::updates::Offer, automatic: bool) {
        if !self.install.available || !offer.installable() {
            return;
        }
        if automatic {
            if !self.install.policy.automatic { return; }
        } else if !self.confirm(&format!(
            "Installed   {}\nLatest stable   {}\n\nDownload this update and install it when you close TeaTab? You can cancel in TeaTab updates before closing.",
            crate::updates::INSTALLED,offer.version)) {return;}
        self.install.start(offer, automatic, &self.dir);
        trace_state(0, "update download started");
    }

    pub(super) fn report_update(&mut self) -> Result<()> {
        if self.install.poll() {
            if self.install.failed {
                trace_state(0, "update verification failed");
                if !self.install.automatic_check {
                    self.notify("TeaTab could not download or verify the signed update. Your installation is unchanged.");
                }
            } else {
                trace_state(0, "update ready");
            }
        }
        if !self.updates.poll() {
            return Ok(());
        }
        let automatic = self.install.automatic_check;
        let Some(offer) = self.updates.latest else {
            trace_state(0, "update check failed");
            if automatic {
                return Ok(());
            }
            unsafe {
                MessageBoxW(
                    Some(self.hwnd),
                    w!("TeaTab could not verify the latest release on GitHub. Try again later."),
                    w!("TeaTab updates"),
                    MB_ICONWARNING,
                );
            }
            return Ok(());
        };
        trace_state(0, "update check complete");
        if automatic || (self.install.available && offer.installable()) {
            self.offer_install(offer, automatic);
            return Ok(());
        }
        let version = offer.version;
        let open = unsafe {
            MessageBoxW(
                Some(self.hwnd),
                &HSTRING::from(version.message()),
                w!("TeaTab updates"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION,
            ) == IDYES
        };
        if open {
            self.new_tab(Some(version.page()))?;
        }
        Ok(())
    }
    pub(super) fn tools(&mut self, cmd: Action) -> Result<()> {
        let mut choice = match cmd {
            Action::Private => Some(Tool::Private),
            Action::History => Some(Tool::History),
            Action::Downloads => Some(Tool::Downloads),
            Action::Settings => Some(Tool::Settings),
            Action::Recover => Some(Tool::Recover),
            _ => menu::tools(self)?,
        };
        while let Some(command) = choice.take() {
            self.dirty = true;
            let mut next = self.prefs.clone();
            match command {
                Tool::Private => {
                    std::process::Command::new(std::env::current_exe()?)
                        .arg("--private")
                        .spawn()?;
                }
                Tool::ToggleFiltering => self.set_filter(None)?,
                Tool::FilterException(host) => self.set_filter(Some(host))?,
                Tool::Downloads => choice = menu::downloads(self)?,
                Tool::BrowserDownloads => {
                    if let Some(page) = &self.tabs[self.active].page {
                        page.download_dialog()?;
                        trace_state(0, "download dialog opened");
                    }
                }
                Tool::Transfer(i, how) => {
                    downloads::apply(&self.transfers[i], how)?;
                    trace_state(
                        0,
                        match how {
                            downloads::Command::Pause => "download pause requested",
                            downloads::Command::Resume => "download resume requested",
                            downloads::Command::Cancel => "download cancellation requested",
                        },
                    );
                }
                Tool::ClearDownloads => {
                    self.transfers.retain(downloads::ongoing);
                    trace_state(0, "finished downloads cleared");
                }
                Tool::Memory => self.options()?,
                Tool::TaskManager => self.open_monitor()?,
                Tool::Grant(key, kind) => {
                    if self.page_origin().as_ref() == Some(&key) {
                        self.grants.toggle(key, kind);
                        trace_state(0, "permission changed");
                    }
                }
                Tool::ResetGrants => {
                    self.grants.reset();
                    trace_state(0, "permissions reset");
                }
                _ if self.private => return Ok(()),
                Tool::CheckUpdates => self.check_update(false),
                Tool::AutoInstall => {
                    if self.install.policy.automatic || self.confirm("Check GitHub at startup up to once a day and install verified updates when TeaTab closes? A check will run now.") {
                        if self.install.toggle(&self.dir).is_err() {
                            self.notify("Could not change the update setting. Another window may have changed it.");
                        } else if self.install.policy.automatic {
                            self.check_update(true);
                        }
                    }
                }
                Tool::InstallUpdate => {
                    if let Some(offer)=self.updates.latest {
                        self.install.automatic_check=false;
                        self.offer_install(offer,false);
                    }
                }
                Tool::CancelUpdate => {
                    self.install.cancel();
                    trace_state(0,"update cancelled");
                }
                Tool::ReleasePage => {
                    if let Some(v) = self.updates.latest {
                        self.new_tab(Some(v.version.page()))?;
                    }
                }
                Tool::Subscription(source) => {
                    let edit = if self.lists.status.has(source) {
                        crate::lists::Edit::Remove(source)
                    } else {
                        crate::lists::Edit::Subscribe(source)
                    };
                    self.lists.start(&self.dir, edit)?;
                }
                Tool::RecoverList => {
                    let reset =
                        "Back up the damaged list file and reset subscriptions and imported rules?";
                    if self.lists.unreadable && self.confirm(reset) {
                        self.lists.start(&self.dir, crate::lists::Edit::Recover)?;
                    }
                }
                Tool::ImportList => {
                    if let Some(path) = dialogs::filters(self.hwnd)? {
                        self.lists
                            .start(&self.dir, crate::lists::Edit::Import(path))?;
                    }
                }
                Tool::RefreshLists => self.lists.start(&self.dir, crate::lists::Edit::Refresh)?,
                Tool::AutomaticLists | Tool::Cosmetics => {
                    let current = self.blocker.config();
                    let mut next = current.clone();
                    let event = if matches!(command, Tool::Cosmetics) {
                        next.cosmetics = !next.cosmetics;
                        "cosmetic setting changed"
                    } else {
                        next.auto_update = !next.auto_update;
                        "automatic updates changed"
                    };
                    profile::save_filtering(&self.dir, &current, &next)?;
                    self.blocker.configure(next);
                    trace_state(0, event);
                }
                Tool::History => {
                    self.prefs = Preferences::load(&self.dir)?;
                    choice = menu::history(self, &profile::history(&self.dir)?)?;
                }
                Tool::Settings => {
                    self.prefs = Preferences::load(&self.dir)?;
                    choice = menu::settings(self)?;
                }
                Tool::Bookmarks => self.bookmark_action(false)?,
                Tool::Visit(url) => self.new_tab(Some(url))?,
                Tool::DeleteVisit(url) => {
                    profile::update_history(&self.dir, Visit::Forget(&url))?;
                    trace_state(0, "history entry removed");
                }
                Tool::ClearList => {
                    let question =
                        "Clear TeaTab history? WebView2 data, bookmarks and sessions are separate.";
                    if self.confirm(question) {
                        profile::update_history(&self.dir, Visit::Clear)?;
                        trace_state(0, "history cleared");
                    }
                }
                Tool::ToggleHistory => {
                    next.history = !next.history;
                    self.persist(next)?;
                }
                Tool::RestoreSetting => {
                    next.restore = !next.restore;
                    self.persist(next)?;
                    if !self.prefs.restore
                        && let Some(j) = &mut self.journal
                        && j.forget().is_err()
                    {
                        self.notify(
                            "Session saving is off. The previous file could not be removed.",
                        );
                    }
                }
                Tool::Passwords => {
                    next.passwords = !next.passwords;
                    self.apply_passwords(next.passwords)?;
                    if let Err(e) = self.persist(next) {
                        let _ = self.apply_passwords(
                            Preferences::load(&self.dir).is_ok_and(|p| p.passwords),
                        );
                        return Err(e);
                    }
                }
                Tool::ClearPasswords | Tool::ClearRuntime => {
                    let passwords = matches!(command, Tool::ClearPasswords);
                    let question = if passwords {
                        "Delete all saved passwords from this TeaTab profile?"
                    } else {
                        "Clear WebView2 history? TeaTab keeps a separate list."
                    };
                    if self.confirm(question)
                        && let Some(p) = self.tabs.iter().find_map(|t| t.page.as_ref())
                    {
                        p.clear(self.hwnd, passwords)?;
                    }
                }
                Tool::Recover => self.restore_tabs()?,
                Tool::Discard => {
                    let q = "Discard the saved session and keep the open tabs?";
                    if self.confirm(q)
                        && let Some(j) = &mut self.journal
                    {
                        j.forget()?;
                    }
                }
            }
        }
        Ok(())
    }
}
