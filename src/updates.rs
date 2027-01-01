//! User-initiated stable release discovery. Only a numeric version survives
//! validation. The browser never executes a file or follows a metadata link.
use serde::Deserialize;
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

impl Version {
    fn parse(text: &str) -> Option<Self> {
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

fn validate(body: &str) -> Option<Version> {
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
        || asset.browser_download_url != format!("{RELEASES}/download/v{version}/TeaTab-Setup.exe")
    {
        return None;
    }
    Some(version)
}

#[derive(Default)]
pub struct Checker {
    pending: Option<Receiver<Option<Version>>>,
    pub latest: Option<Version>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    fn fixture() -> Value {
        json!({"tag_name":"v0.10.2","draft":false,"prerelease":false,
            "html_url":"https://github.com/kimo10000/TeaTab/releases/tag/v0.10.2",
            "assets":[{"name":"TeaTab-Setup.exe","state":"uploaded","size":5000000,
              "browser_download_url":"https://github.com/kimo10000/TeaTab/releases/download/v0.10.2/TeaTab-Setup.exe"}]})
    }
    #[test]
    fn use_numeric_order_and_never_offer_a_downgrade() {
        let v = validate(&fixture().to_string()).unwrap();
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
        assert_eq!(c.latest, Some(Version(0, 10, 2)));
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
}
