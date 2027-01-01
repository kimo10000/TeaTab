use url::Url;

/// Never turn a blocked URI, a pasted credential, or a local path into a search.
pub fn allowed(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| {
        matches!(u.scheme(), "https" | "http")
            && u.host().is_some()
            && u.username().is_empty()
            && u.password().is_none()
    })
}

pub fn resolve(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() || s.contains(['\\', '\0', '\r', '\n']) || s.starts_with('/') {
        return None;
    }
    if allowed(s) {
        return Some(Url::parse(s).ok()?.into());
    }
    let host = s.split(['/', '?', '#']).next()?;
    if host.contains('@') || s.contains("://") {
        return None;
    }
    if !host.contains(char::is_whitespace)
        && (host.split(':').next()?.eq_ignore_ascii_case("localhost")
            || host.contains('.')
            || host.starts_with('['))
    {
        let mut candidate = Url::parse(&format!("https://{s}")).ok()?;
        let local = match candidate.host()? {
            url::Host::Domain(name) => name == "localhost",
            url::Host::Ipv4(ip) => ip.is_loopback(),
            url::Host::Ipv6(ip) => ip.is_loopback(),
        };
        if local {
            // Reparse so that an explicit :443 on localhost is retained.
            candidate = Url::parse(&format!("http://{s}")).ok()?;
        }
        return allowed(candidate.as_str()).then(|| candidate.into());
    }
    if host.contains(':') || Url::parse(s).is_ok() {
        return None;
    }
    let mut search = Url::parse("https://www.google.com/search").ok()?;
    search.query_pairs_mut().append_pair("q", s);
    Some(search.into())
}

// WebView2 also reports subframes as DOCUMENT. Only the first document
// request after a top-level NavigationStarting can establish its method.
#[derive(Default)]
pub struct Document {
    waiting: std::cell::Cell<bool>,
    initial_done: std::cell::Cell<bool>,
    pending_get: std::cell::RefCell<Option<String>>,
}
impl Document {
    pub fn start(&self) {
        if self.waiting.replace(true) || self.pending_get.borrow().is_some() {
            self.complete();
        }
        self.pending_get.borrow_mut().take();
    }
    pub fn observe(&self, method: &str, address: &str) {
        if self.waiting.replace(false) && method == "GET" && address.len() <= 32768 {
            *self.pending_get.borrow_mut() =
                Some(address.split('#').next().unwrap_or_default().to_owned());
        } else {
            self.complete();
        }
    }
    // Early subresources can precede a fresh controller's first Source update.
    // Never reuse a previous page, subframe or redirect for a filter decision.
    pub fn initial_source(&self) -> Option<String> {
        if self.initial_done.get() {
            return None;
        }
        self.pending_get.borrow().clone()
    }
    pub fn complete(&self) {
        self.initial_done.set(true);
    }
    pub fn matches(&self, url: &str) -> bool {
        self.pending_get.borrow().as_deref() == Some(url.split('#').next().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn initial_subrequests_can_use_only_the_first_pending_document_get() {
        let doc = Document::default();
        let top = "http://127.0.0.1:9020/filter";
        doc.start();
        assert!(doc.initial_source().is_none());
        doc.observe("GET", top);
        assert_eq!(doc.initial_source().as_deref(), Some(top));
        doc.observe("GET", "https://frame.example/");
        assert!(doc.initial_source().is_none());
        assert!(doc.matches(top));
        let doc = Document::default();
        doc.start();
        doc.observe("GET", top);
        doc.complete();
        assert!(doc.initial_source().is_none());
        assert!(doc.matches(top));
        doc.start();
        doc.observe("GET", "https://next.example/");
        assert!(doc.initial_source().is_none());
        let doc = Document::default();
        doc.start();
        doc.observe("POST", top);
        assert!(doc.initial_source().is_none());
    }

    #[test]
    fn subframes_never_replace_top_level_request_evidence() {
        let doc = Document::default();
        let top = "https://a.test/";
        doc.start();
        doc.observe("GET", top);
        doc.observe("GET", "https://frame.test/");
        assert!(doc.matches("https://a.test/#fragment"));
        doc.start();
        doc.observe("POST", top);
        doc.observe("GET", top);
        assert!(!doc.matches(top));
        doc.start();
        assert!(!doc.matches(top));
    }

    #[test]
    fn normalizes_addresses() {
        for (s, expected) in [
            (" example.org/a b ", "https://example.org/a%20b"),
            ("HTTPS://Example.org", "https://example.org/"),
            ("localhost:8000/a", "http://localhost:8000/a"),
            ("[::1]:8000", "http://[::1]:8000/"),
            ("example.org:443", "https://example.org/"),
        ] {
            assert_eq!(resolve(s).as_deref(), Some(expected));
        }
    }

    #[test]
    fn loopback_defaults_never_apply_to_external_names() {
        for name in ["127.example.com", "localhost.example", "127.0.0.1.example"] {
            assert_eq!(resolve(name).unwrap(), format!("https://{name}/"));
        }
        assert_eq!(
            resolve("localhost:443").as_deref(),
            Some("http://localhost:443/")
        );
    }

    #[test]
    fn encodes_search_without_interpreting_parameters() {
        let u = Url::parse(&resolve("rust & شاي?").unwrap()).unwrap();
        assert_eq!(
            u.query_pairs().collect::<Vec<_>>(),
            vec![("q".into(), "rust & شاي?".into())]
        );
    }

    #[test]
    fn blocks_non_web_targets_and_credentials() {
        for s in [
            "",
            "file:///C:/a",
            "file://server/share",
            "https://user@a.test",
            "edge://flags",
            "javascript:alert(1)",
            "data:text/html,hi",
            "https://user:pwd@a.test",
            "person@example.com",
            "mailto:user@example.com",
            "C:\\test",
            "//server/share",
            "http://",
            "x\ny",
            "about:blank",
            "custom:foo",
        ] {
            assert_eq!(resolve(s), None, "{s}");
            assert!(!allowed(s));
        }
    }
}
