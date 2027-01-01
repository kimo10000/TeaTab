//! A host memory exception is never a permission. Grants belong to a single
//! window and a complete origin. Never infer one from a page title or prefix.
use std::{cell::RefCell, collections::BTreeSet};
use url::{Host, Url};

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Permission {
    Camera,
    Microphone,
    Location,
    Notifications,
    Clipboard,
}
#[derive(Default)]
pub struct Grants(RefCell<BTreeSet<(String, Permission)>>);

pub fn origin(raw: &str) -> Option<String> {
    if !crate::navigation::allowed(raw) {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    let local = match url.host()? {
        Host::Domain(name) => name == "localhost",
        Host::Ipv4(ip) => ip.is_loopback(),
        Host::Ipv6(ip) => ip.is_loopback(),
    };
    (url.scheme() == "https" || local).then(|| url.origin().ascii_serialization())
}

impl Grants {
    pub fn allowed(&self, top: &str, request: &str, kind: Permission) -> bool {
        let Some(key) = origin(request) else {
            return false;
        };
        if origin(top).as_ref() != Some(&key) {
            return false;
        }
        self.0.borrow().contains(&(key, kind))
    }
    pub fn toggle(&self, key: String, kind: Permission) {
        let entry = (key, kind);
        let mut list = self.0.borrow_mut();
        if !list.remove(&entry) {
            list.insert(entry);
        }
    }
    pub fn reset(&self) {
        self.0.borrow_mut().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::{Permission::*, *};
    #[test]
    fn grants_require_the_exact_top_level_origin_and_type() {
        let g = Grants::default();
        let a = "https://example.org";
        assert!(!g.allowed(a, a, Camera));
        g.toggle(a.into(), Camera);
        assert!(g.allowed(a, "https://EXAMPLE.org:443/path", Camera));
        assert!(!g.allowed("https://elsewhere.test", a, Camera));
        assert!(!g.allowed(a, "https://example.org:444", Camera));
        assert!(!g.allowed(a, "https://example.org.phishing.test", Camera));
        for p in [Microphone, Location, Notifications, Clipboard] {
            assert!(!g.allowed(a, a, p));
        }
        assert!(origin("http://localhost.evil/").is_none());
        assert!(origin("http://127.0.0.1:1234").is_some());
        assert!(origin("https://user@example.org").is_none());
        g.reset();
        assert!(!g.allowed(a, a, Camera));
    }
}
