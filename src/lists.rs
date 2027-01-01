//! The snapshot contains the list text, never a filename, executable rules or
//! a browser history. Prepare every replacement before committing it.
use crate::{
    blocking::{self, Rules},
    profile,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, ErrorKind, Read},
    path::{Path, PathBuf},
    time::Duration,
};

pub const CACHE: &str = "filter-lists.json";
pub const MAX_DOWNLOAD: usize = 8 * 1024 * 1024;
const MAX_LOCAL: usize = 2 * 1024 * 1024;
const MAX_SNAPSHOT: usize = 32 * 1024 * 1024;
const REFRESH: u64 = Duration::from_secs(4 * 86400).as_secs();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    EasyList,
    EasyPrivacy,
    Custom,
}
pub const ONLINE: [Source; 2] = [Source::EasyList, Source::EasyPrivacy];
impl Source {
    fn title(self) -> &'static str {
        match self {
            Self::EasyList => "! Title: EasyList",
            Self::EasyPrivacy => "! Title: EasyPrivacy",
            Self::Custom => "",
        }
    }
}
#[derive(Debug)]
pub enum Edit {
    Load,
    Recover,
    Subscribe(Source),
    Remove(Source),
    Import(PathBuf),
    Refresh,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    revision: u64,
    updated: [u64; 2],
    text: [String; 3],
}

#[derive(Clone, Copy, Default)]
pub struct Status {
    pub revision: u64,
    selected: [bool; 3],
    updated: [u64; 2],
}

impl Status {
    pub fn has(self, source: Source) -> bool {
        self.selected[source as usize]
    }
    pub fn online(self) -> bool {
        ONLINE.into_iter().any(|s| self.has(s))
    }
    pub fn due(self, now: u64) -> bool {
        ONLINE
            .into_iter()
            .any(|s| self.has(s) && now.saturating_sub(self.updated[s as usize]) >= REFRESH)
    }
}
pub struct Loaded {
    pub status: Status,
    pub rules: Option<Rules>,
}

fn invalid() -> io::Error {
    ErrorKind::InvalidData.into()
}
fn read(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let f = File::open(path)?;
    if !f.metadata()?.is_file() {
        return Err(invalid());
    }
    f.take((limit + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(invalid());
    }
    Ok(bytes)
}

fn validate(source: Source, text: &str) -> io::Result<()> {
    let limit = if source == Source::Custom {
        MAX_LOCAL
    } else {
        MAX_DOWNLOAD
    };
    if text.len() > limit
        || text.trim().is_empty()
        || text.contains('\0')
        || text.trim_start().starts_with('<')
    {
        return Err(invalid());
    }
    if source == Source::Custom {
        if text.lines().any(|line| line.len() > 8192)
            || !text
                .lines()
                .any(|line| adblock::lists::parse_filter(line, false, Default::default()).is_ok())
        {
            return Err(invalid());
        }
    } else if !text.starts_with("[Adblock Plus ")
        || !text
            .lines()
            .take(12)
            .any(|line| line.trim() == source.title())
        || !text.lines().take(12).any(|line| {
            line.strip_prefix("! Version: ")
                .is_some_and(|v| v.trim().parse::<u64>().is_ok())
        })
        || text
            .lines()
            .filter(|line| adblock::lists::parse_filter(line, false, Default::default()).is_ok())
            .take(5000)
            .count()
            < 5000
    {
        return Err(invalid());
    }
    Ok(())
}

fn load(dir: &Path) -> io::Result<Snapshot> {
    let bytes = match read(&dir.join(CACHE), MAX_SNAPSHOT) {
        Ok(data) => data,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Snapshot::default()),
        Err(e) => return Err(e),
    };
    let data: Snapshot = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    for source in [Source::EasyList, Source::EasyPrivacy, Source::Custom] {
        let text = &data.text[source as usize];
        if !text.is_empty() {
            validate(source, text)?;
        }
    }
    Ok(data)
}

// Network access, parsing and compilation run away from the UI. A locked
// revision check prevents an older download from undoing another window's edit.
pub fn prepare(
    dir: &Path,
    expected: u64,
    edit: Edit,
    now: u64,
    mut fetch: impl FnMut(Source) -> io::Result<String>,
) -> io::Result<Loaded> {
    if matches!(edit, Edit::Recover) {
        let _guard = profile::lock(dir, "filter-lists.lock")?;
        if !load(dir).is_err_and(|e| e.kind() == ErrorKind::InvalidData) {
            return Err(invalid());
        }
        // Never overwrite an existing backup or move a newly repaired file.
        std::fs::hard_link(dir.join(CACHE), dir.join(format!("filter-lists-{now}.bak")))?;
        std::fs::remove_file(dir.join(CACHE))?;
        return Ok(Loaded {
            status: Status::default(),
            rules: None,
        });
    }
    let mut data = load(dir)?;
    let changed = !matches!(edit, Edit::Load);
    if changed && expected != data.revision {
        return Err(ErrorKind::ResourceBusy.into());
    }
    let enabled = data.text.each_ref().map(|text| !text.is_empty());
    let mut update = |source: Source| -> io::Result<()> {
        if source == Source::Custom {
            return Err(invalid());
        }
        let text = fetch(source)?;
        validate(source, &text)?;
        data.text[source as usize] = text;
        data.updated[source as usize] = now;
        Ok(())
    };
    match edit {
        Edit::Load => {}
        Edit::Recover => unreachable!(),
        Edit::Subscribe(source) => update(source)?,
        Edit::Refresh => {
            for source in ONLINE {
                if enabled[source as usize] {
                    update(source)?;
                }
            }
        }
        Edit::Import(path) => {
            let bytes = read(&path, MAX_LOCAL)?;
            let text = String::from_utf8(bytes).map_err(|_| invalid())?;
            let text = text.trim_start_matches('\u{feff}');
            validate(Source::Custom, text)?;
            data.text[Source::Custom as usize] = text.to_string();
        }
        Edit::Remove(source) => {
            data.text[source as usize].clear();
            if source != Source::Custom {
                data.updated[source as usize] = 0;
            }
        }
    }
    let selected = data.text.each_ref().map(|s| !s.is_empty());
    let encoded = if changed {
        data.revision = data.revision.checked_add(1).ok_or_else(invalid)?;
        let encoded = serde_json::to_vec(&data).map_err(|_| invalid())?;
        if encoded.len() > MAX_SNAPSHOT {
            return Err(invalid());
        }
        Some(encoded)
    } else {
        None
    };
    let status = Status {
        selected,
        updated: data.updated,
        revision: data.revision,
    };
    let rules = selected
        .contains(&true)
        .then(|| blocking::compile(data.text));
    if let Some(encoded) = encoded {
        let _guard = profile::lock(dir, "filter-lists.lock")?;
        if load(dir)?.revision != expected {
            return Err(ErrorKind::ResourceBusy.into());
        }
        profile::replace_bytes(dir, CACHE, &encoded)?;
    }
    Ok(Loaded { status, rules })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocking::Blocker;
    use std::fs;

    fn isolated(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "teatab-lists-{name}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        p
    }
    fn offline(_: Source) -> io::Result<String> {
        panic!("unexpected network request")
    }
    fn example(source: Source) -> io::Result<String> {
        Ok(format!(
            "[Adblock Plus 2.0]\n! Version: 202701011200\n{}\n{}",
            source.title(),
            "||test.invalid^$third-party\n".repeat(5000)
        ))
    }

    #[test]
    fn recovery_preserves_bad_data_and_refuses_to_move_working_lists() {
        let dir = isolated("recover");
        fs::write(dir.join(CACHE), b"broken").unwrap();
        assert!(prepare(&dir, 0, Edit::Load, 25, offline).is_err());
        prepare(&dir, 0, Edit::Recover, 26, offline).unwrap();
        assert_eq!(
            fs::read(dir.join("filter-lists-26.bak")).unwrap(),
            b"broken"
        );
        fs::write(
            dir.join(CACHE),
            serde_json::to_vec(&Snapshot::default()).unwrap(),
        )
        .unwrap();
        assert!(prepare(&dir, 0, Edit::Recover, 27, offline).is_err());
        assert!(dir.join(CACHE).exists());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_long_comment_file_cannot_replace_a_subscription() {
        let comments = example(Source::EasyList)
            .unwrap()
            .replace("||test.invalid^$third-party", "! no rules");
        assert!(validate(Source::EasyList, &comments).is_err());
    }
    #[test]
    fn custom_rules_are_copied_and_stale_updates_never_overwrite_them() {
        let dir = isolated("custom");
        let input = dir.join("local.txt");
        fs::write(&input, "||ad.example.net^$script,third-party\n").unwrap();
        let loaded = prepare(&dir, 0, Edit::Import(input.clone()), 42, offline).unwrap();
        assert!(loaded.status.has(Source::Custom));
        assert!(!loaded.status.online());
        let b = Blocker::default();
        b.install(loaded.rules);
        assert!(b.respond(
            "https://example.org",
            "https://ad.example.net/example.js",
            "script",
            "GET",
            || true
        ));
        fs::write(&input, "<html>opaque error</html>").unwrap();
        assert!(prepare(&dir, 1, Edit::Import(input.clone()), 43, offline).is_err());
        assert!(prepare(&dir, 0, Edit::Remove(Source::Custom), 44, offline).is_err());
        let restart = prepare(&dir, 0, Edit::Load, 45, offline).unwrap();
        assert_eq!(restart.status.revision, 1);
        assert!(restart.rules.is_some());
        assert!(
            prepare(&dir, 1, Edit::Remove(Source::Custom), 46, offline)
                .unwrap()
                .rules
                .is_none()
        );
        assert!(input.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_downloads_and_partial_lists_preserve_both_subscriptions() {
        let dir = isolated("online");
        let first = prepare(&dir, 0, Edit::Subscribe(Source::EasyList), 10, example).unwrap();
        assert!(first.status.online());
        assert!(!first.status.due(9 + REFRESH));
        assert!(first.status.due(10 + REFRESH));
        prepare(&dir, 1, Edit::Subscribe(Source::EasyPrivacy), 12, example).unwrap();
        let before = fs::read(dir.join(CACHE)).unwrap();
        for kind in [
            ErrorKind::TimedOut,
            ErrorKind::ConnectionReset,
            ErrorKind::UnexpectedEof,
        ] {
            let result = prepare(&dir, 2, Edit::Refresh, 99, |source| {
                if source == Source::EasyPrivacy {
                    Err(kind.into())
                } else {
                    example(source)
                }
            });
            assert!(result.is_err());
            assert_eq!(fs::read(dir.join(CACHE)).unwrap(), before);
        }
        for body in [
            "! Title: EasyList\n",
            "<html>error</html>",
            "[Adblock Plus 2.0]\n! Title: EasyList\n||cut",
        ] {
            assert!(prepare(&dir, 2, Edit::Refresh, 99, |_| Ok(body.into())).is_err());
        }
        assert!(prepare(&dir, 2, Edit::Refresh, 99, |_| example(Source::EasyList)).is_err());
        assert_eq!(fs::read(dir.join(CACHE)).unwrap(), before);
        assert_eq!(
            prepare(&dir, 2, Edit::Refresh, 99, example)
                .unwrap()
                .status
                .revision,
            3
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
