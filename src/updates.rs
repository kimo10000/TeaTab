//! Discard every server-supplied link. Only a canonical version, size and
//! optional SHA-256 survive. Download and publisher checks live in installer.
use serde::{Deserialize, Serialize};
use std::{
    cmp::Ordering,
    fmt, io,
    sync::mpsc::{self, Receiver, TryRecvError},
};

pub const INSTALLED: &str = env!("CARGO_PKG_VERSION");
pub const MAX_METADATA: usize = 256 * 1024;
const RELEASES: &str = "https://github.com/kimo10000/TeaTab/releases";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    html_url: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
    browser_download_url: String,
    digest: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let mut fields = text.split('.');
        let v = Version(
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
        );
        (v.to_string() == text).then_some(v)
    }
    pub fn page(self) -> String {
        format!("{RELEASES}/tag/v{self}")
    }
    fn compare(self, current: &str) -> Option<Ordering> {
        let local = Self::parse(current.strip_suffix("-dev").unwrap_or(current))?;
        Some(match self.cmp(&local) {
            Ordering::Equal if current.ends_with("-dev") => Ordering::Greater,
            order => order,
        })
    }
    pub fn newer(self) -> bool {
        self.compare(INSTALLED) == Some(Ordering::Greater)
    }
    pub fn message(self) -> String {
        let summary = match self.compare(INSTALLED) {
            Some(Ordering::Greater) => "An update is available.",
            Some(Ordering::Equal) => "TeaTab is up to date.",
            Some(Ordering::Less) => "Your build is newer than the latest stable release.",
            None => "Could not compare versions.",
        };
        format!(
            "{summary}\n\nInstalled   {INSTALLED}\nLatest stable   {self}\n\nOpen the release notes and Windows installer page on GitHub?"
        )
    }
}

pub fn resource_matches(text: &[u16], expected: &str) -> bool {
    // Inno writes fixed-width UTF-16 resources. Accept only its trailing
    // ASCII space padding followed by exactly one terminal NUL.
    let Some(body) = text.strip_suffix(&[0]) else {
        return false;
    };
    let end = body.iter().rposition(|&c| c != 0x20).map_or(0, |i| i + 1);
    body[..end].iter().copied().eq(expected.encode_utf16())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    pub version: Version,
    pub size: u64,
    pub digest: Option<[u8; 32]>,
}

impl Offer {
    pub fn installable(self) -> bool {
        self.version.newer() && self.digest.is_some()
    }

    pub fn matches(self, bytes: u64, sha256: [u8; 32]) -> bool {
        self.installable() && bytes == self.size && Some(sha256) == self.digest
    }

    pub fn asset(self) -> String {
        format!(
            "https://github.com/kimo10000/TeaTab/releases/download/v{}/TeaTab-Setup.exe",
            self.version
        )
    }
}

fn sha256(value: &str) -> Option<[u8; 32]> {
    let hex = value.strip_prefix("sha256:")?;
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    let mut bytes = [0; 32];
    for (i, out) in bytes.iter_mut().enumerate() {
        *out = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    hex.bytes().all(|b| b.is_ascii_hexdigit()).then_some(bytes)
}

// Follow one GitHub asset redirect only. Never reuse this for metadata or lists.
pub fn redirect(location: &str) -> Option<&str> {
    let path = location.strip_prefix("https://release-assets.githubusercontent.com")?;
    (path.starts_with("/github-production-release-asset/")
        && path.len() <= 8192
        && path.bytes().all(|b| b.is_ascii_graphic())
        && !path.contains(['#', '\\']))
    .then_some(path)
}

fn validate(body: &str) -> Option<Offer> {
    if body.len() > MAX_METADATA {
        return None;
    }
    let r: Release = serde_json::from_str(body).ok()?;
    let version = Version::parse(r.tag_name.strip_prefix('v')?)?;
    let [asset] = r.assets.as_slice() else {
        return None;
    };
    if r.draft
        || r.prerelease
        || r.html_url != version.page()
        || asset.name != "TeaTab-Setup.exe"
        || asset.state != "uploaded"
        || !(1..=256 * 1024 * 1024).contains(&asset.size)
    {
        return None;
    }
    let offer = Offer {
        version,
        size: asset.size,
        digest: asset.digest.as_deref().and_then(sha256),
    };
    if asset.browser_download_url != offer.asset() {
        return None;
    }
    Some(offer)
}

#[derive(Default)]
pub struct Checker {
    pending: Option<Receiver<Option<Offer>>>,
    pub latest: Option<Offer>,
    pub failed: bool,
}

impl Checker {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn begin(
        &mut self,
        private: bool,
        fetch: impl FnOnce() -> io::Result<String> + Send + 'static,
    ) -> bool {
        if private || self.busy() {
            return false;
        }
        let (tx, rx) = mpsc::channel();
        self.latest = None;
        self.failed = false;
        let started = std::thread::Builder::new()
            .name("TeaTab update check".into())
            .spawn(move || {
                let result = fetch().ok().and_then(|body| validate(&body));
                let _ = tx.send(result);
            });
        // If creating the thread fails its sender is dropped. poll() handles
        // this just like any other unavailable result.
        drop(started);
        self.pending = Some(rx);
        true
    }
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        self.latest = match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => None,
            Ok(result) => result,
        };
        self.pending = None;
        self.failed = self.latest.is_none();
        true
    }
}

// Check between reads so a cancellation cannot write another received chunk.
pub struct Transfer<'a, T>(pub T, pub &'a std::sync::atomic::AtomicBool);
impl<T: io::Write> io::Write for Transfer<'_, T> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.1.load(std::sync::atomic::Ordering::Acquire) {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        self.0.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

const SETTINGS: &str = "app-updates.toml";
#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub automatic: bool,
    last_attempt: u64,
}

impl Policy {
    pub fn read(dir: &std::path::Path) -> io::Result<Self> {
        Ok(crate::profile::read(dir, SETTINGS)?.unwrap_or_default())
    }

    // Never replace an unreadable file or another window's preference.
    pub fn change(&mut self, dir: &std::path::Path, automatic: bool, now: u64) -> io::Result<()> {
        let _lock = crate::profile::lock(dir, "app-updates.lock")?;
        if *self != Self::read(dir)? {
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        let next = Self {
            automatic,
            last_attempt: now,
        };
        crate::profile::write(dir, SETTINGS, &next)?;
        *self = next;
        Ok(())
    }

    pub fn allowed(dir: &std::path::Path) -> bool {
        Self::read(dir).is_ok_and(|p| p.automatic)
    }

    pub fn due(&self, now: u64) -> bool {
        self.automatic && now.saturating_sub(self.last_attempt) >= 86400
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    #[test]
    fn cancelling_an_active_transfer_rejects_the_next_chunk() {
        use std::io::Write;
        let cancelled = std::sync::atomic::AtomicBool::new(false);
        let mut sink = Transfer(Vec::new(), &cancelled);
        sink.write_all(b"first").unwrap();
        cancelled.store(true, std::sync::atomic::Ordering::Release);
        assert_eq!(
            sink.write_all(b"second").unwrap_err().kind(),
            io::ErrorKind::ConnectionAborted
        );
        assert_eq!(sink.0, b"first");
    }

    #[test]
    fn inno_version_fields_use_fixed_width_space_padding() {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
        for expected in ["0.3.0", "TeaTab-Setup.exe"] {
            assert!(resource_matches(&wide(expected), expected));
            assert!(resource_matches(&wide(&format!("{expected:50}")), expected));
            for bad in [
                format!(" {expected}"),
                format!("{expected}x"),
                format!("{expected}\t"),
                format!("{expected}\0x"),
                format!("{expected}  x"),
            ] {
                assert!(!resource_matches(&wide(&bad), expected));
            }
            assert!(!resource_matches(
                &expected.encode_utf16().collect::<Vec<_>>(),
                expected
            ));
        }
    }
    fn fixture() -> Value {
        json!({"tag_name":"v0.10.2","draft":false,"prerelease":false,
            "html_url":"https://github.com/kimo10000/TeaTab/releases/tag/v0.10.2",
            "assets":[{"name":"TeaTab-Setup.exe","state":"uploaded","size":5000000,
              "browser_download_url":"https://github.com/kimo10000/TeaTab/releases/download/v0.10.2/TeaTab-Setup.exe"}]})
    }
    #[test]
    fn use_numeric_order_and_never_offer_a_downgrade() {
        let v = validate(&fixture().to_string()).unwrap().version;
        assert_eq!(v.compare("0.9.12"), Some(Ordering::Greater));
        assert_eq!(v.compare("0.10.2"), Some(Ordering::Equal));
        assert_eq!(v.compare("0.10.2-dev"), Some(Ordering::Greater));
        assert_eq!(v.compare("0.11.0-dev"), Some(Ordering::Less));
        assert_eq!(v.compare("1.0.0"), Some(Ordering::Less));
        assert!(v.compare(INSTALLED).is_some());
        assert!(v.message().contains(INSTALLED));
        for bad in [
            "+1.0.0",
            "1.01.0",
            "1.2",
            "1.0.1.0",
            "1.2.3-beta",
            "4294967296.0.0",
            "1.0.0/other",
        ] {
            assert!(Version::parse(bad).is_none());
        }
    }
    #[test]
    fn reject_ambiguous_foreign_or_incomplete_releases() {
        for (field, value) in [
            ("/draft", json!(true)),
            ("/prerelease", json!(true)),
            ("/tag_name", json!("0.10.2")),
            ("/html_url", json!("https://example.org")),
            ("/assets/0/size", json!(0)),
            ("/assets/0/size", json!(268435457)),
            ("/assets/0/name", json!("random.exe")),
            ("/assets/0/state", json!("new")),
            (
                "/assets/0/browser_download_url",
                json!(
                    "https://github.com/kimo10000/TeaTab/releases/download/v0.9.0/TeaTab-Setup.exe"
                ),
            ),
            ("/assets", json!([])),
            (
                "/assets",
                json!([fixture()["assets"][0], fixture()["assets"][0]]),
            ),
        ] {
            let mut data = fixture();
            *data.pointer_mut(field).unwrap() = value;
            assert_eq!(validate(&data.to_string()), None, "{field}");
        }
        assert_eq!(
            validate(&(fixture().to_string() + &" ".repeat(MAX_METADATA))),
            None
        );
        assert_eq!(validate("{"), None);
    }
    fn finish(c: &mut Checker) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(4);
        while !c.poll() {
            assert!(std::time::Instant::now() < until);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(!c.poll() && !c.busy());
    }
    #[test]
    fn manual_checks_are_single_flight_and_handle_failed_retries() {
        let mut c = Checker::default();
        assert!(!c.begin(true, || panic!("private lookup")));
        assert!(!c.busy());
        assert!(c.begin(false, || Ok(fixture().to_string())));
        assert!(!c.begin(false, || panic!("duplicate lookup")));
        finish(&mut c);
        assert_eq!(c.latest.unwrap().version, Version(0, 10, 2));
        for err in [
            io::ErrorKind::TimedOut,
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::UnexpectedEof,
        ] {
            assert!(c.begin(false, move || Err(err.into())));
            finish(&mut c);
            assert!(c.failed && c.latest.is_none());
        }
        assert!(c.begin(false, || Ok("incomplete".into())));
        finish(&mut c);
        assert!(c.failed && c.latest.is_none());
        assert!(c.begin(false, || Ok(fixture().to_string())));
        finish(&mut c);
        assert!(!c.failed && c.latest.is_some());
    }

    #[test]
    fn a_download_requires_a_newer_release_and_the_exact_size_and_digest() {
        let mut data = fixture();
        let offer = validate(&data.to_string()).unwrap();
        assert!(!offer.installable());
        assert!(offer.asset().ends_with("/v0.10.2/TeaTab-Setup.exe"));
        for bad in [
            "",
            "sha256:",
            "sha512:00",
            &format!("sha256:{}", "zz".repeat(32)),
            &format!("sha256:{}", "+0".repeat(32)),
        ] {
            data["assets"][0]["digest"] = json!(bad);
            assert!(!validate(&data.to_string()).unwrap().installable());
        }
        data["assets"][0]["digest"] = json!(format!("sha256:{}", "ab".repeat(32)));
        let mut offer = validate(&data.to_string()).unwrap();
        assert!(offer.matches(5000000, [0xab; 32]));
        assert!(!offer.matches(5000001, [0xab; 32]));
        assert!(!offer.matches(5000000, [0xac; 32]));
        offer.version = Version(0, 0, 1);
        assert!(!offer.matches(5000000, [0xab; 32]));
    }
    #[test]
    fn redirects_have_one_exact_origin_and_asset_path() {
        let host = "https://release-assets.githubusercontent.com";
        let path = "/github-production-release-asset/123/abc?sig=%2F";
        assert_eq!(redirect(&format!("{host}{path}")), Some(path));
        for bad in [
            format!("{host}.example.org{path}"),
            format!("{host}@evil.invalid{path}"),
            format!("{host}/other"),
            format!("{host}{path}#frag"),
            format!("{host}{path}\\path"),
            format!("{host}{path}\n"),
            format!("{host}{path}{}", "0".repeat(8200)),
            format!("http://release-assets.githubusercontent.com{path}"),
        ] {
            assert!(redirect(&bad).is_none());
        }
    }
    #[test]
    fn scheduling_requires_consent_and_rejects_stale_writes() {
        let dir = std::env::temp_dir().join(format!(
            "teatab-settings-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut a = Policy::read(&dir).unwrap();
        let mut b = a.clone();
        assert!(!a.due(200000));
        a.change(&dir, true, 100000).unwrap();
        assert!(!a.due(99999) && !a.due(186399) && a.due(186400));
        assert!(b.change(&dir, true, 200000).is_err());
        assert_eq!(a, Policy::read(&dir).unwrap());
        assert!(Policy::allowed(&dir));
        a.change(&dir, false, 186400).unwrap();
        assert!(!a.due(u64::MAX));
        assert!(!Policy::allowed(&dir));
        std::fs::write(dir.join(SETTINGS), "broken").unwrap();
        assert!(a.change(&dir, true, 333333).is_err());
        assert_eq!(
            std::fs::read_to_string(dir.join(SETTINGS)).unwrap(),
            "broken"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
