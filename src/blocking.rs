//! One lazily compiled network engine per window. A request never causes
//! filter downloads, script injection or a write to the user's profile.
use crate::{navigation, sites};
use adblock::{
    Engine, FilterSet,
    lists::{ParseOptions, RuleTypes},
    request::Request,
};
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
};

const RULES: &str = include_str!("network_rules.txt");

#[derive(Clone, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub disabled: bool,
    pub exceptions: BTreeSet<String>,
}

impl Config {
    pub fn valid(&self) -> bool {
        self.exceptions.len() <= 512
            && self.exceptions.iter().all(|key| {
                !key.is_empty()
                    && !key.contains(['@', '/', '?', '#', '\\', '*'])
                    && sites::host(&format!("https://{key}/")).as_ref() == Some(key)
            })
    }
    pub fn toggle_site(&mut self, host: String) {
        if !self.exceptions.remove(&host) {
            self.exceptions.insert(host);
        }
    }
}

#[derive(Default)]
pub struct Blocker {
    settings: RefCell<Config>,
    engine: RefCell<Option<Engine>>,
    count: Cell<u64>,
}

fn compile() -> Engine {
    let mut filters = FilterSet::new(false);
    filters.add_filter_list(
        RULES.to_owned(),
        ParseOptions {
            rule_types: RuleTypes::NetworkOnly,
            ..Default::default()
        },
    );
    Engine::new_with_filter_set(filters)
}

impl Blocker {
    pub fn configure(&self, settings: Config) {
        if settings.disabled {
            self.engine.borrow_mut().take();
        }
        self.settings.replace(settings);
    }

    pub fn config(&self) -> Config {
        self.settings.borrow().clone()
    }

    pub fn enabled(&self) -> bool {
        !self.settings.borrow().disabled
    }
    pub fn total(&self) -> u64 {
        self.count.get()
    }

    // The callback must install the response before recording a block.
    pub fn respond(
        &self,
        top: &str,
        target: &str,
        kind: &str,
        method: &str,
        respond: impl FnOnce() -> bool,
    ) -> bool {
        if !self.enabled()
            || !matches!(method, "GET" | "HEAD")
            || !matches!(
                kind,
                "image" | "script" | "stylesheet" | "font" | "xmlhttprequest" | "media"
            )
            || top.len() > 32768
            || target.len() > 32768
            || !navigation::allowed(top)
            || !navigation::allowed(target)
        {
            return false;
        }
        let Some(host) = sites::host(top) else {
            return false;
        };
        if self.settings.borrow().exceptions.contains(&host) {
            return false;
        }
        let Ok(request) = Request::new(target, top, kind, method) else {
            return false;
        };
        if !request.is_third_party {
            return false;
        }
        let block = self
            .engine
            .borrow_mut()
            .get_or_insert_with(compile)
            .check_network_request(&request)
            .should_block();
        // No RefCell borrow may span the WebView2 call, which can be reentrant.
        if block && respond() {
            self.count.set(self.total().saturating_add(1));
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TOP: &str = "https://news.example.org/story";
    const AD: &str = "https://ads.doubleclick.net/banner.jpg";
    #[test]
    fn rule_engine_blocks_ad_and_tracker_hosts_but_keeps_first_party_and_lookalikes() {
        let b = Blocker::default();
        for target in [
            AD,
            "https://www.google-analytics.com/g/collect",
            "https://securepubads.g.doubleclick.net/tag",
        ] {
            assert!(b.respond(TOP, target, "image", "GET", || true), "{target}");
        }
        for target in [
            "https://doubleclick.net.example.org/safe",
            "https://doubleclick.net.evil.com/banner",
            "https://notdoubleclick.net/ad",
            "https://static.example.net/?to=doubleclick.net",
        ] {
            assert!(!b.respond(TOP, target, "image", "GET", || panic!()));
        }
        assert!(!b.respond(
            "https://www.doubleclick.net/",
            AD,
            "image",
            "GET",
            || panic!()
        ));
        assert_eq!(b.total(), 3);
    }
    #[test]
    fn resource_types_and_method_are_part_of_the_decision() {
        let b = Blocker::default();
        let script = "http://localhost:9020/pagead/js/adsbygoogle.js?client=one";
        let site = "http://127.0.0.1:9020/article";
        assert!(b.respond(site, script, "script", "GET", || true));
        assert!(!b.respond(site, script, "image", "GET", || panic!()));
        assert!(!b.respond(
            site,
            "http://127.0.0.1:9020/pagead/js/adsbygoogle.js",
            "script",
            "GET",
            || panic!()
        ));
        assert!(!b.respond(
            site,
            "http://localhost:9020/pagead/js/adsbygoogle.js.map",
            "script",
            "GET",
            || panic!()
        ));
        for kind in ["document", "subdocument", "websocket", "other"] {
            assert!(!b.respond(TOP, AD, kind, "GET", || panic!()));
        }
        for method in ["POST", "PUT", "DELETE", "OPTIONS"] {
            assert!(!b.respond(TOP, AD, "xmlhttprequest", method, || panic!()));
        }
        assert!(b.respond(TOP, AD, "xmlhttprequest", "HEAD", || true));
    }
    #[test]
    fn disabled_and_excepted_sites_do_not_load_the_engine() {
        let b = Blocker::default();
        let mut config = Config::default();
        config.toggle_site("news.example.org".into());
        b.configure(config.clone());
        assert_eq!(b.config(), config);
        assert!(!b.respond(
            "http://NEWS.example.org:8888/",
            AD,
            "image",
            "GET",
            || panic!()
        ));
        assert!(b.engine.borrow().is_none());
        assert!(b.respond("https://a.news.example.org/", AD, "image", "GET", || true));
        assert!(b.engine.borrow().is_some());
        config.disabled = true;
        b.configure(config);
        assert!(b.engine.borrow().is_none());
        assert!(!b.respond("https://b.example.org/", AD, "image", "GET", || panic!()));
        assert_eq!(b.total(), 1);
    }
    #[test]
    fn malformed_sources_and_failed_interception_never_count_as_blocked() {
        let b = Blocker::default();
        for source in [
            "",
            "about:blank",
            "file:///c:/a",
            "https://user@news.example.org/",
        ] {
            assert!(!b.respond(source, AD, "script", "GET", || panic!()));
        }
        assert!(!b.respond(TOP, "data:text/plain,hello", "image", "GET", || panic!()));
        assert!(!b.respond(TOP, AD, "image", "GET", || false));
        assert_eq!(b.total(), 0);
        assert!(b.respond(TOP, AD, "image", "GET", || {
            b.configure(Config::default());
            true
        }));
        assert_eq!(b.total(), 1);
        assert_eq!(Blocker::default().total(), 0);
    }
}
