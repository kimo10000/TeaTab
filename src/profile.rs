//! Only normal windows enter this module's persistent stores. The first window
//! owns the restart journal. Never let a second process claim a live crash file.
use crate::{
    blocking::Config,
    bookmarks::Bookmark,
    budget::{Budget, MIB},
    lifecycle::{Mode, Policy},
    sites::Sites,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
const LIMIT: u64 = 2 * 1024 * 1024;
const HISTORY: &str = "history.toml";
const SETTINGS: &str = "settings.toml";
const SESSION: &str = "session.toml";

fn invalid() -> io::Error {
    io::Error::from(ErrorKind::InvalidData)
}

pub(crate) fn read<T: DeserializeOwned>(dir: &Path, name: &str) -> io::Result<Option<T>> {
    let file = match File::open(dir.join(name)) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut data = String::new();
    file.take(LIMIT + 1).read_to_string(&mut data)?;
    if data.len() as u64 > LIMIT || !data.ends_with("# TeaTab 1 end\n") {
        return Err(invalid());
    }
    toml::from_str(&data).map(Some).map_err(|_| invalid())
}

pub(crate) fn write<T: Serialize>(dir: &Path, name: &str, value: &T) -> io::Result<()> {
    let mut data = toml::to_string(value).map_err(|_| invalid())?;
    data.push_str("\n# TeaTab 1 end\n");
    if data.len() as u64 > LIMIT {
        return Err(io::Error::from(ErrorKind::StorageFull));
    }
    replace_bytes(dir, name, data.as_bytes())
}

pub(crate) fn replace_bytes(dir: &Path, name: &str, data: &[u8]) -> io::Result<()> {
    let tmp = dir.join(format!("{name}-{}.tmp", std::process::id()));
    let mut f = File::create_new(&tmp)?;
    let result = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    if let Err(err) = result.and_then(|_| fs::rename(&tmp, dir.join(name))) {
        let _ = fs::remove_file(tmp);
        return Err(err);
    }
    Ok(())
}

pub(crate) fn lock(dir: &Path, name: &str) -> io::Result<File> {
    fs::create_dir_all(dir)?;
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(name))?;
    f.try_lock()?;
    Ok(f)
}

const LIST_OPTIONS: &str = "filter-options.toml";

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ListOptions {
    cosmetics: bool,
    auto_update: bool,
}

pub fn filtering(dir: &Path) -> io::Result<Config> {
    let mut config = read::<Config>(dir, "blocking.toml")?.unwrap_or_default();
    let options = read::<ListOptions>(dir, LIST_OPTIONS)?.unwrap_or_default();
    config.cosmetics = options.cosmetics;
    config.auto_update = options.auto_update;
    if !config.valid() {
        return Err(invalid());
    }
    Ok(config)
}

pub fn save_filtering(dir: &Path, previous: &Config, next: &Config) -> io::Result<()> {
    if !next.valid() {
        return Err(invalid());
    }
    let _guard = lock(dir, "blocking.lock")?;
    if filtering(dir)? != *previous {
        return Err(io::Error::from(ErrorKind::ResourceBusy));
    }
    // Every menu action commits one file. Reject compound edits rather
    // than risk a partially updated pair if a filesystem operation fails.
    if previous.cosmetics != next.cosmetics || previous.auto_update != next.auto_update {
        if previous.disabled != next.disabled || previous.exceptions != next.exceptions {
            return Err(invalid());
        }
        return write(
            dir,
            LIST_OPTIONS,
            &ListOptions {
                cosmetics: next.cosmetics,
                auto_update: next.auto_update,
            },
        );
    }
    write(dir, "blocking.toml", next)
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub history: bool,
    pub restore: bool,
    pub passwords: bool,
    pub mode: Mode,
    warm: Option<usize>,
    idle: u64,
    unload: Option<u64>,
    budget: Budget,
    pub sites: Vec<String>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            history: true,
            restore: false,
            passwords: false,
            mode: Mode::Balanced,
            warm: Some(6),
            idle: 300,
            unload: Some(1800),
            budget: Budget::Automatic,
            sites: Vec::new(),
        }
    }
}

impl Preferences {
    #[cfg(windows)]
    pub fn private() -> Self {
        Self {
            history: false,
            ..Default::default()
        }
    }

    pub fn load(dir: &Path) -> io::Result<Self> {
        let v = read::<Self>(dir, SETTINGS)?.unwrap_or_default();
        if v.idle == 0
            || v.unload == Some(0)
            || v.sites.len() > 512
            || v.site_rules().is_none()
            || matches!(v.budget,Budget::Fixed(n) if n==0 || n%MIB!=0)
        {
            return Err(invalid());
        }
        Ok(v)
    }

    pub fn site_rules(&self) -> Option<Sites> {
        Sites::launch(
            &self
                .sites
                .iter()
                .map(|s| format!("--protect-site={s}"))
                .collect::<Vec<_>>(),
        )
    }

    pub fn policy(&self, mode: Mode) -> Policy {
        let mut p = Policy::preset(mode);
        if mode == Mode::Custom {
            p.warm_limit = self.warm.unwrap_or(usize::MAX);
            p.idle = Duration::from_secs(self.idle);
            p.unload = self.unload.map(Duration::from_secs);
            p.budget = self.budget;
        }
        p
    }
    pub fn remember(&mut self, p: Policy) {
        self.mode = p.mode;
        if p.mode == Mode::Custom {
            self.warm = (p.warm_limit != usize::MAX).then_some(p.warm_limit);
            self.idle = p.idle.as_secs();
            self.unload = p.unload.map(|v| v.as_secs());
            self.budget = p.budget;
        }
    }

    pub fn save(&self, dir: &Path, previous: &Self) -> io::Result<()> {
        let _lock = lock(dir, "settings.lock")?;
        if Self::load(dir)? != *previous {
            return Err(io::Error::from(ErrorKind::ResourceBusy));
        }
        if self.sites.len() > 512 || self.site_rules().is_none() {
            return Err(invalid());
        }
        write(dir, SETTINGS, self)
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    visits: Vec<Bookmark>,
}

pub fn history(dir: &Path) -> io::Result<Vec<Bookmark>> {
    let items = read::<History>(dir, HISTORY)?.unwrap_or_default().visits;
    if items.len() > 256
        || items
            .iter()
            .any(|b| Bookmark::new(&b.url, &b.title).as_ref() != Some(b))
    {
        return Err(invalid());
    }
    Ok(items)
}

pub enum Visit<'a> {
    Record(Bookmark),
    Forget(&'a str),
    Clear,
}

pub fn update_history(dir: &Path, edit: Visit<'_>) -> io::Result<()> {
    let _lock = lock(dir, "history.lock")?;
    let mut visits = history(dir)?;
    match edit {
        Visit::Record(item) => {
            if !Preferences::load(dir)?.history {
                return Ok(());
            }
            if visits.first() == Some(&item) {
                return Ok(());
            }
            visits.retain(|b| b.url != item.url);
            visits.insert(0, item);
            visits.truncate(256);
            // Leave ample space for TOML escaping and record metadata.
            let mut bytes = 0;
            visits.retain(|b| {
                bytes += b.url.len() + 2 * b.title.len() + 256;
                bytes < 1_800_000
            });
        }
        Visit::Forget(url) => visits.retain(|b| b.url != url),
        Visit::Clear => visits.clear(),
    }
    write(dir, HISTORY, &History { visits })
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub clean: bool,
    pub active: usize,
    pub tabs: Vec<String>,
}

impl Snapshot {
    pub fn capture<'a>(
        urls: impl Iterator<Item = Option<&'a str>>,
        selected: usize,
        clean: bool,
    ) -> Self {
        let mut tabs = Vec::new();
        let mut active = 0;
        for (i, url) in urls.enumerate() {
            if let Some(link) = url.and_then(|s| Bookmark::new(s, "")) {
                if i <= selected {
                    active = tabs.len();
                }
                tabs.push(link.url);
            }
        }
        Self {
            clean,
            active,
            tabs,
        }
    }
    fn validate(&self) -> io::Result<()> {
        if self.tabs.len() > 512
            || self.active >= self.tabs.len().max(1)
            || self
                .tabs
                .iter()
                .any(|s| Bookmark::new(s, "").is_none_or(|b| b.url != *s))
        {
            return Err(invalid());
        }
        Ok(())
    }
}

pub struct Journal {
    dir: PathBuf,
    _owner: File,
    pub pending: Option<Snapshot>,
    last: Option<Snapshot>,
}

impl Journal {
    pub fn open(dir: &Path, restore: bool) -> io::Result<Self> {
        let owner = lock(dir, "session.lock")?;
        let last = read::<Snapshot>(dir, SESSION)?;
        if let Some(s) = &last {
            s.validate()?;
        }
        let pending = last.clone().filter(|s| restore && !s.tabs.is_empty());
        let mut result = Self {
            dir: dir.to_path_buf(),
            _owner: owner,
            pending,
            last,
        };
        if !restore {
            result.forget()?;
        }
        Ok(result)
    }

    pub fn checkpoint(&mut self, next: Snapshot) -> io::Result<()> {
        if self.pending.is_some() || self.last.as_ref() == Some(&next) {
            return Ok(());
        }
        next.validate()?;
        write(&self.dir, SESSION, &next)?;
        self.last = Some(next);
        Ok(())
    }

    pub fn forget(&mut self) -> io::Result<()> {
        if self.last.is_some() {
            fs::remove_file(self.dir.join(SESSION))?;
        }
        self.last = None;
        self.pending = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new() -> Self {
            static ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "teatab-profile-{}-{}",
                std::process::id(),
                ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn list_options_preserve_the_stable_filter_profile_in_both_directions() {
        // v0.1.0 rejects every unknown field in blocking.toml.
        #[derive(Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Stable {
            disabled: bool,
            exceptions: std::collections::BTreeSet<String>,
        }
        let d = Sandbox::new();
        let dir = &d.0;
        let stable = "blocking.toml";
        let mut old = Stable {
            disabled: false,
            exceptions: ["example.org".to_owned()].into(),
        };
        write(dir, stable, &old).unwrap();
        let before = fs::read(dir.join(stable)).unwrap();
        let original = filtering(dir).unwrap();
        let mut next = original.clone();
        next.cosmetics = true;
        save_filtering(dir, &original, &next).unwrap();
        let mut both = next.clone();
        both.auto_update = true;
        save_filtering(dir, &next, &both).unwrap();
        assert_eq!(filtering(dir).unwrap(), both);
        assert!(save_filtering(dir, &original, &next).is_err());
        assert_eq!(
            read::<Stable>(dir, stable).unwrap().unwrap().exceptions,
            old.exceptions
        );
        assert_eq!(fs::read(dir.join(stable)).unwrap(), before);
        let mut with_site = both.clone();
        with_site.toggle_site("second.org".into());
        save_filtering(dir, &both, &with_site).unwrap();
        old = read::<Stable>(dir, stable).unwrap().unwrap();
        assert_eq!(old.exceptions, with_site.exceptions);
        old.disabled = true;
        write(dir, stable, &old).unwrap();
        let reopened = filtering(dir).unwrap();
        assert!(reopened.disabled && reopened.cosmetics && reopened.auto_update);
        assert_eq!(reopened.exceptions, old.exceptions);
        let mut compound = reopened.clone();
        compound.disabled = false;
        compound.auto_update = false;
        assert!(save_filtering(dir, &reopened, &compound).is_err());
        assert_eq!(filtering(dir).unwrap(), reopened);
        fs::write(dir.join(LIST_OPTIONS), "corrupt").unwrap();
        assert!(filtering(dir).is_err());
        assert!(save_filtering(dir, &reopened, &both).is_err());
        assert_eq!(
            fs::read_to_string(dir.join(LIST_OPTIONS)).unwrap(),
            "corrupt"
        );
        assert!(read::<Stable>(dir, stable).unwrap().unwrap().disabled);
    }

    #[test]
    fn filtering_is_isolated_validated_and_uses_stale_write_protection() {
        let d = Sandbox::new();
        let previous = filtering(&d.0).unwrap();
        assert!(!previous.disabled);
        let mut next = previous.clone();
        next.toggle_site("example.org".into());
        save_filtering(&d.0, &previous, &next).unwrap();
        assert_eq!(filtering(&d.0).unwrap(), next);
        assert!(save_filtering(&d.0, &previous, &previous).is_err());
        assert!(!d.0.join(SETTINGS).exists());
        for bad in [
            "bad host",
            "user@host",
            "host/path",
            "*.example.org",
            "localhost:99",
            "UPPER.host",
            "host.",
        ] {
            let mut invalid = next.clone();
            invalid.toggle_site(bad.to_owned());
            assert!(save_filtering(&d.0, &next, &invalid).is_err(), "{bad}");
        }
        fs::write(d.0.join("blocking.toml"), "unreadable").unwrap();
        assert!(filtering(&d.0).is_err());
        assert!(save_filtering(&d.0, &next, &previous).is_err());
        assert_eq!(
            fs::read_to_string(d.0.join("blocking.toml")).unwrap(),
            "unreadable"
        );
    }

    #[test]
    fn persistent_policy_and_privacy_are_explicit_and_fail_closed() {
        let d = Sandbox::new();
        let initial = Preferences::load(&d.0).unwrap();
        assert!(!initial.passwords && !initial.restore);
        let mut next = initial.clone();
        next.restore = true;
        next.sites = Sites::launch(&["--protect-site=EXAMPLE.org".into()])
            .unwrap()
            .names();
        next.remember(Policy::launch(&[
            "--mode=performance".into(),
            "--budget-mib=512".into(),
        ]));
        next.save(&d.0, &initial).unwrap();
        let loaded = Preferences::load(&d.0).unwrap();
        assert_eq!(loaded, next);
        assert_eq!(loaded.policy(Mode::Custom).warm_limit, usize::MAX);
        assert!(
            loaded
                .site_rules()
                .unwrap()
                .protects("https://example.org/")
        );
        assert!(initial.save(&d.0, &initial).is_err());
        fs::write(d.0.join(SETTINGS), "passwords = true\n").unwrap();
        assert!(Preferences::load(&d.0).is_err());
        assert!(initial.save(&d.0, &next).is_err());
    }

    #[test]
    fn pause_remove_and_clear_history_never_touch_other_profiles() {
        let a = Sandbox::new();
        let b = Sandbox::new();
        let one = Bookmark::new("https://example.org/book", "First").unwrap();
        let two = Bookmark::new("https://example.org/other", "Second").unwrap();
        for item in [&one, &two, &one] {
            update_history(&a.0, Visit::Record(item.clone())).unwrap();
        }
        assert_eq!(history(&a.0).unwrap(), [one.clone(), two.clone()]);
        assert!(history(&b.0).unwrap().is_empty());
        update_history(&a.0, Visit::Forget(&one.url)).unwrap();
        let paused = Preferences {
            history: false,
            ..Default::default()
        };
        paused.save(&a.0, &Preferences::default()).unwrap();
        update_history(&a.0, Visit::Record(one)).unwrap();
        assert_eq!(history(&a.0).unwrap(), [two]);
        update_history(&a.0, Visit::Clear).unwrap();
        assert!(history(&a.0).unwrap().is_empty());
    }

    #[test]
    fn restart_keeps_order_skips_unsafe_links_and_protects_crash_record() {
        let a = Sandbox::new();
        let mut journal = Journal::open(&a.0, false).unwrap();
        assert!(Journal::open(&a.0, true).is_err());
        let urls = [
            Some("https://first.test"),
            None,
            Some("file:///x"),
            Some("https://b.test"),
            Some("https://a@b.test"),
        ];
        let mut record = Snapshot::capture(urls.into_iter(), 3, false);
        assert_eq!(record.tabs, ["https://first.test/", "https://b.test/"]);
        assert_eq!(record.active, 1);
        journal.checkpoint(record.clone()).unwrap();
        drop(journal);
        let mut recovery = Journal::open(&a.0, true).unwrap();
        assert_eq!(recovery.pending, Some(record.clone()));
        recovery
            .checkpoint(Snapshot::capture(std::iter::empty(), 0, true))
            .unwrap();
        drop(recovery);
        let mut recovery = Journal::open(&a.0, true).unwrap();
        assert_eq!(recovery.pending.take(), Some(record.clone()));
        record.clean = true;
        recovery.checkpoint(record.clone()).unwrap();
        drop(recovery);
        let mut recovered = Journal::open(&a.0, true).unwrap();
        assert_eq!(recovered.pending.take(), Some(record));
        recovered.forget().unwrap();
        assert!(!a.0.join(SESSION).exists());
    }

    #[test]
    fn malformed_snapshots_are_never_replayed_or_overwritten() {
        let d = Sandbox::new();
        for (tabs, active) in [
            (vec!["javascript:alert(0)".into()], 0),
            (vec!["https://ok.test/".into()], 4),
        ] {
            let bad = Snapshot {
                tabs,
                active,
                clean: true,
            };
            write(&d.0, SESSION, &bad).unwrap();
            assert!(Journal::open(&d.0, true).is_err());
            assert_eq!(read::<Snapshot>(&d.0, SESSION).unwrap(), Some(bad));
        }
        fs::write(d.0.join(SESSION), "tabs = []\n").unwrap();
        assert!(Journal::open(&d.0, true).is_err());
    }
}
