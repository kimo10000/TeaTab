//! Keep-awake exceptions match the URL parser's canonical host across ports.
//! A domain only matches itself. No suffix, wildcard or substring matching.
use std::collections::BTreeSet;
use url::Url;

pub fn host(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let key = parsed.host_str()?.trim_end_matches('.');
    (!key.is_empty()).then(|| key.to_owned())
}

#[derive(Default)]
pub struct Sites(BTreeSet<String>);

impl Sites {
    pub fn launch(args: &[String]) -> Option<Self> {
        let mut result = Self::default();
        for value in args
            .iter()
            .filter_map(|s| s.strip_prefix("--protect-site="))
        {
            if value.contains(['/', '?', '#', '@', '\\', '*'])
                || value.chars().any(|c| c.is_control() || c.is_whitespace())
                || (value.contains(':') && !(value.starts_with('[') && value.ends_with(']')))
            {
                return None;
            }
            result.0.insert(host(&format!("https://{value}/"))?);
        }
        Some(result)
    }

    pub fn protects(&self, url: &str) -> bool {
        !self.0.is_empty() && host(url).is_some_and(|key| self.0.contains(&key))
    }

    pub fn names(&self) -> Vec<String> {
        self.0.iter().cloned().collect()
    }

    pub fn toggle(&mut self, key: String) {
        if !self.0.remove(&key) {
            self.0.insert(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_exceptions_follow_the_host_across_urls_and_ports() {
        let mut sites = Sites::launch(&[
            "--protect-site=EXAMPLE.org.".into(),
            "--protect-site=مثال.إختبار".into(),
            "--protect-site=[::1]".into(),
        ])
        .unwrap();
        assert!(sites.protects("https://example.ORG/a?foo"));
        assert!(sites.protects("http://example.org.:8181/"));
        assert!(sites.protects("https://مثال.إختبار/"));
        assert!(sites.protects("http://[::1]:8000/"));
        for url in [
            "about:blank",
            "https://example.org.other/",
            "https://other/example.org",
            "https://www.example.org/",
            "https://example.org@other/",
        ] {
            assert!(!sites.protects(url));
        }
        let key = host("https://EXAMPLE.org/").unwrap();
        sites.toggle(key.clone());
        assert!(!sites.protects("https://example.org"));
        sites.toggle(key);
        assert!(sites.protects("http://example.org"));
    }

    #[test]
    fn invalid_sites_cannot_silently_change_the_protected_host() {
        for bad in [
            "",
            ".",
            "user@host",
            "example.org/path",
            "a.b?c",
            "https://example.org",
            "host:443",
            "host#x",
            "ex ample",
            "*.test",
            "h\\ost",
            "[::1]:81",
        ] {
            assert!(
                Sites::launch(&[format!("--protect-site={bad}")]).is_none(),
                "{bad}"
            );
        }
    }
}
