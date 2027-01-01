//! User-selected links only. Never read WebView2's own profile files.
use crate::navigation;
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    path::Path,
};
use url::Url;

const HEADER: &str = "TeaTab bookmarks 1\n";
const FOLDERS: &str = "TeaTab bookmarks 2\n";
const FILE: &str = "bookmarks.tsv";
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_ENTRIES: usize = 512;

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
    pub folder: String,
}

impl Bookmark {
    pub fn new(raw: &str, title: &str) -> Option<Self> {
        if raw.len() > 32768 || raw.chars().any(char::is_control) || !navigation::allowed(raw) {
            return None;
        }
        let url = Url::parse(raw).ok()?.to_string();
        if url.len() > 32768 {
            return None;
        }
        // Keep untrusted titles on one line. Strip bidi overrides as well as
        // the tab and newline delimiters used by the menu and the file.
        let title = title.chars()
            .filter(|c| !c.is_control() && !matches!(c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
            .take(200)
            .collect::<String>();
        Some(Self {
            url,
            folder: String::new(),
            title: title.trim().to_owned(),
        })
    }

    pub fn label(&self) -> String {
        let Ok(url) = Url::parse(&self.url) else {
            return String::new();
        };
        let origin = url.origin().ascii_serialization();
        let origin = if origin.len() > 56 {
            format!("…{}", &origin[origin.len() - 55..])
        } else {
            origin
        };
        let description = if self.title.is_empty() {
            url.path()
        } else {
            &self.title
        };
        let mut caption: String = description.chars().take(48).collect();
        if caption.len() < description.len() {
            caption.push('…');
        }
        format!("{origin}  —  {caption}").replace('&', "&&")
    }
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "Invalid bookmark data")
}

pub fn read(profile: &Path) -> io::Result<Vec<Bookmark>> {
    match read_file(&profile.join(FILE)) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        result => result,
    }
}

fn valid_folder(value: &str) -> bool {
    value.trim() == value
        && value.chars().count() <= 48
        && Bookmark::new("https://example.org/", value).is_some_and(|b| b.title == value)
}

fn read_file(path: &Path) -> io::Result<Vec<Bookmark>> {
    let file = File::open(path)?;
    let mut data = String::new();
    file.take(MAX_BYTES as u64 + 1).read_to_string(&mut data)?;
    if data.len() > MAX_BYTES || !data.ends_with('\n') {
        return Err(invalid());
    }
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    let grouped = data.starts_with(FOLDERS);
    for line in data
        .strip_prefix(if grouped { FOLDERS } else { HEADER })
        .ok_or_else(invalid)?
        .lines()
    {
        let (url, title) = line.split_once('\t').ok_or_else(invalid)?;
        let (title, folder) = if grouped {
            title.split_once('\t').ok_or_else(invalid)?
        } else {
            (title, "")
        };
        if !valid_folder(folder) {
            return Err(invalid());
        }
        let mut entry = Bookmark::new(url, title).ok_or_else(invalid)?;
        entry.folder = folder.to_owned();
        if entry.url != url
            || entry.title != title
            || entries.len() >= MAX_ENTRIES
            || !seen.insert(url)
        {
            return Err(invalid());
        }
        entries.push(entry);
    }
    Ok(entries)
}

// Decide Ctrl+D from the star the user saw. The locked update below then
// reapplies this intent to the latest file, even if a different window wrote it.
pub fn toggle(
    profile: &Path,
    item: &Bookmark,
    displayed: &[Bookmark],
) -> io::Result<(Vec<Bookmark>, bool)> {
    let saved = displayed.iter().any(|link| link.url == item.url);
    Ok((set(profile, item, !saved)?, !saved))
}

// Serialize competing writers across windows. Reread under the lock so that
// altering one link cannot undo another window's edits to unrelated links.
pub fn set(profile: &Path, item: &Bookmark, save: bool) -> io::Result<Vec<Bookmark>> {
    update(profile, |items| {
        let index = items.iter().position(|row| row.url == item.url);
        match (save, index) {
            (true, None) => items.insert(0, item.clone()),
            (false, Some(i)) => {
                items.remove(i);
            }
            _ => return Ok(false),
        }
        Ok(true)
    })
}

pub fn move_to(profile: &Path, item: &Bookmark, folder: &str) -> io::Result<Vec<Bookmark>> {
    if !valid_folder(folder) {
        return Err(invalid());
    }
    update(profile, |items| {
        let current = items.iter_mut().find(|b| *b == item).ok_or_else(invalid)?;
        current.folder = folder.to_owned();
        Ok(true)
    })
}

pub fn import(profile: &Path, from: &Path) -> io::Result<Vec<Bookmark>> {
    let incoming = read_file(from)?;
    update(profile, |items| {
        let before = items.len();
        for entry in incoming {
            if !items.iter().any(|b| b.url == entry.url) {
                items.push(entry);
            }
        }
        Ok(items.len() != before)
    })
}

pub fn export(profile: &Path, to: &Path) -> io::Result<()> {
    let data = encode(&read(profile)?)?;
    let mut file = File::create_new(to)?;
    if let Err(error) = file
        .write_all(data.as_bytes())
        .and_then(|_| file.sync_all())
    {
        drop(file);
        let _ = fs::remove_file(to);
        return Err(error);
    }
    Ok(())
}

fn update(
    profile: &Path,
    change: impl FnOnce(&mut Vec<Bookmark>) -> io::Result<bool>,
) -> io::Result<Vec<Bookmark>> {
    fs::create_dir_all(profile)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(profile.join("bookmarks.lock"))?;
    lock.try_lock()?;
    let mut items = read(profile)?;
    if !change(&mut items)? {
        return Ok(items);
    }
    let data = encode(&items)?;
    // Stage in the same directory and preserve the original on any error.
    let temp = profile.join(format!("bookmarks-{}.tmp", std::process::id()));
    let mut file = File::create_new(&temp)?;
    let written = file
        .write_all(data.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = written.and_then(|()| fs::rename(&temp, profile.join(FILE))) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    Ok(items)
}

fn encode(items: &[Bookmark]) -> io::Result<String> {
    let grouped = items.iter().any(|b| !b.folder.is_empty());
    let mut data = String::from(if grouped { FOLDERS } else { HEADER });
    for entry in items {
        data.push_str(&entry.url);
        data.push('\t');
        data.push_str(&entry.title);
        if grouped {
            data.push('\t');
            data.push_str(&entry.folder);
        }
        data.push('\n');
    }
    if items.len() > MAX_ENTRIES || data.len() > MAX_BYTES {
        return Err(io::Error::new(
            ErrorKind::StorageFull,
            "Bookmark collection full",
        ));
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Profile(PathBuf);

    impl Profile {
        fn new() -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "teatab-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Profile {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn save_reopen_and_remove_only_the_selected_link() {
        let a = Profile::new();
        let b = Profile::new();
        let first =
            Bookmark::new("HTTPS://EXAMPLE.org:443/article?q=a&x=1#part", "درس أول").unwrap();
        let other = Bookmark::new("https://second.example/", "Second").unwrap();
        assert_eq!(first.url, "https://example.org/article?q=a&x=1#part");
        assert!(read(&a.0).unwrap().is_empty());
        assert!(!a.0.join(FILE).exists());
        set(&a.0, &first, true).unwrap();
        set(&a.0, &other, true).unwrap();
        set(&a.0, &first, true).unwrap();
        assert_eq!(read(&a.0).unwrap(), [other.clone(), first.clone()]);
        assert!(read(&b.0).unwrap().is_empty());
        set(&a.0, &first, false).unwrap();
        assert_eq!(read(&a.0).unwrap(), std::slice::from_ref(&other));
        set(&a.0, &other, false).unwrap();
        assert!(read(&a.0).unwrap().is_empty());
    }

    #[test]
    fn stale_star_never_reverses_another_windows_edit() {
        let profile = Profile::new();
        let item = Bookmark::new("https://example.org/book", "Book").unwrap();
        let empty = read(&profile.0).unwrap();
        let saved = set(&profile.0, &item, true).unwrap();
        assert_eq!(
            toggle(&profile.0, &item, &empty).unwrap(),
            (saved.clone(), true)
        );
        set(&profile.0, &item, false).unwrap();
        assert_eq!(toggle(&profile.0, &item, &saved).unwrap(), (empty, false));
        let (updated, created) = toggle(&profile.0, &item, &[]).unwrap();
        assert!(created);
        assert_eq!(
            toggle(&profile.0, &item, &updated).unwrap(),
            (Vec::new(), false)
        );
    }

    #[test]
    fn bookmark_storage_rejects_unsafe_and_partial_records() {
        let profile = Profile::new();
        let safe = Bookmark::new("https://example.org", "Safe").unwrap();
        for url in [
            "javascript:alert(1)",
            "data:text/html,x",
            "file:///a",
            "https://user@a/",
            "https://a/\ny",
            "about:blank",
        ] {
            assert!(Bookmark::new(url, "x").is_none());
        }
        for raw in [
            "",
            "Next format\n",
            "TeaTab bookmarks 1\nhttps://example.org/\tcut",
            "TeaTab bookmarks 1\nfile:///a\tbad\n",
            "TeaTab bookmarks 1\nhttps://a/\tx\nhttps://a/\ty\n",
            "TeaTab bookmarks 1\nhttps://a/\tx\ty\n",
        ] {
            fs::write(profile.0.join(FILE), raw).unwrap();
            assert!(read(&profile.0).is_err());
            assert!(set(&profile.0, &safe, true).is_err());
            assert_eq!(fs::read_to_string(profile.0.join(FILE)).unwrap(), raw);
        }
        fs::write(profile.0.join(FILE), vec![b'x'; MAX_BYTES + 1]).unwrap();
        assert!(read(&profile.0).is_err());
    }

    #[test]
    fn menu_keeps_host_visible_and_escapes_title_mnemonics() {
        let entry =
            Bookmark::new("https://example.org/path?key=abc", "A&b\tCtrl+D\n\u{202e}x").unwrap();
        assert_eq!(entry.label(), "https://example.org  —  A&&bCtrl+Dx");
        assert_eq!(
            Bookmark::new("http://localhost:9000/page", "")
                .unwrap()
                .label(),
            "http://localhost:9000  —  /page"
        );
    }

    #[test]
    fn another_writer_cannot_be_overwritten_while_it_holds_the_lock() {
        let profile = Profile::new();
        let page = Bookmark::new("https://example.org/article", "Title").unwrap();
        set(&profile.0, &page, true).unwrap();
        let writer = OpenOptions::new()
            .read(true)
            .write(true)
            .open(profile.0.join("bookmarks.lock"))
            .unwrap();
        writer.try_lock().unwrap();
        assert!(set(&profile.0, &page, false).is_err());
        assert_eq!(read(&profile.0).unwrap(), std::slice::from_ref(&page));
        drop(writer);
        assert!(set(&profile.0, &page, false).unwrap().is_empty());
    }

    #[test]
    fn full_collections_can_still_be_edited_without_dropping_links() {
        let profile = Profile::new();
        let mut data = String::from(HEADER);
        for n in 0..MAX_ENTRIES {
            data.push_str(&format!("https://example.org/{n}\tTitle {n}\n"));
        }
        fs::write(profile.0.join(FILE), &data).unwrap();
        let page = Bookmark::new("https://example.org/article", "Title").unwrap();
        assert!(set(&profile.0, &page, true).is_err());
        assert_eq!(fs::read_to_string(profile.0.join(FILE)).unwrap(), data);
        let first = read(&profile.0).unwrap().remove(0);
        assert_eq!(
            set(&profile.0, &first, false).unwrap().len(),
            MAX_ENTRIES - 1
        );
        assert_eq!(set(&profile.0, &page, true).unwrap().len(), MAX_ENTRIES);
    }

    #[test]
    fn failed_write_does_not_damage_other_bookmarks() {
        let profile = Profile::new();
        let entry = Bookmark::new("https://example.org/", "Keep").unwrap();
        set(&profile.0, &entry, true).unwrap();
        let temp = profile
            .0
            .join(format!("bookmarks-{}.tmp", std::process::id()));
        fs::write(&temp, b"existing").unwrap();
        assert!(set(&profile.0, &entry, false).is_err());
        assert_eq!(read(&profile.0).unwrap(), [entry]);
        assert_eq!(fs::read(&temp).unwrap(), b"existing");
    }

    #[test]
    fn portable_folders_merge_by_url_and_never_overwrite_files() {
        let a = Profile::new();
        let b = Profile::new();
        let page = Bookmark::new("https://example.org/", "Book").unwrap();
        set(&a.0, &page, true).unwrap();
        let grouped = move_to(&a.0, &page, "Read & study").unwrap();
        assert!(move_to(&a.0, &page, "stale").is_err());
        assert!(move_to(&a.0, &grouped[0], "bad\tname").is_err());
        let file = a.0.join("backup.tsv");
        export(&a.0, &file).unwrap();
        assert!(export(&a.0, &file).is_err());
        assert_eq!(import(&b.0, &file).unwrap(), grouped);
        assert_eq!(import(&b.0, &file).unwrap().len(), 1);
        move_to(&b.0, &grouped[0], "").unwrap();
        assert_eq!(read(&b.0).unwrap(), [page]);
        fs::write(&file, "TeaTab bookmarks 2\nfile:///a\tB\tC\n").unwrap();
        assert!(import(&b.0, &file).is_err());
        assert_eq!(read(&b.0).unwrap().len(), 1);
    }
}
