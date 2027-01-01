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
    // Keep blocking.toml readable by the strict v0.1.0 parser. These
    // preferences live in a separate file under the same profile lock.
    #[serde(skip)]
    pub cosmetics: bool,
    #[serde(skip)]
    pub auto_update: bool,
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
    engine: RefCell<Option<Rules>>,
    count: Cell<u64>,
}

pub struct Rules {
    engine: Engine,
    generic: Vec<String>,
}

fn simple(selector: &str) -> bool {
    let bytes = selector.as_bytes();
    (2..=96).contains(&bytes.len())
        && matches!(bytes[0], b'.' | b'#')
        && (bytes[1].is_ascii_alphabetic() || bytes[1] == b'_')
        && bytes[2..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'-'))
}

pub fn compile(extra: impl IntoIterator<Item = String>) -> Rules {
    let mut filters = FilterSet::new(false);
    filters.add_filter_list(
        RULES.to_owned(),
        ParseOptions {
            rule_types: RuleTypes::NetworkOnly,
            ..Default::default()
        },
    );
    let mut generic = BTreeSet::new();
    // The last slot is the custom list. Leave space for site-specific rules.
    let inputs = extra.into_iter().collect::<Vec<_>>();
    for list in inputs.into_iter().rev().filter(|s| !s.is_empty()) {
        for selector in list
            .lines()
            .filter_map(|l| l.trim().strip_prefix("##"))
            .filter(|s| simple(s))
        {
            if generic.len() >= 384 {
                break;
            }
            generic.insert(selector.to_string());
        }
        filters.add_filter_list(list, ParseOptions::default());
    }
    Rules {
        engine: Engine::new_with_filter_set(filters),
        generic: generic.into_iter().collect(),
    }
}

impl Blocker {
    pub fn configure(&self, settings: Config) {
        if settings.disabled {
            self.engine.borrow_mut().take();
        }
        self.settings.replace(settings);
    }

    pub fn install(&self, rules: Option<Rules>) {
        if self.enabled() {
            self.engine.replace(rules);
        }
    }

    // Only simple class and ID selectors reach the renderer. Discard actions,
    // scriptlets, arbitrary CSS, redirects and data supplied by web content.
    pub fn cosmetic_css(&self, url: &str) -> Option<String> {
        let config = self.settings.borrow();
        if config.disabled || !config.cosmetics || config.exceptions.contains(&sites::host(url)?) {
            return None;
        }
        let slot = self.engine.borrow();
        let rules = slot.as_ref()?;
        let result = rules.engine.url_cosmetic_resources(url);
        let mut selectors = BTreeSet::new();
        if !result.generichide {
            let by_prefix = |prefix: char| {
                rules
                    .generic
                    .iter()
                    .filter_map(move |s| s.strip_prefix(prefix))
            };
            selectors.extend(
                rules
                    .engine
                    .hidden_class_id_selectors(by_prefix('.'), by_prefix('#'), &result.exceptions)
                    .into_iter()
                    .filter(|s| simple(s)),
            );
        }
        selectors.extend(
            result
                .hide_selectors
                .into_iter()
                .filter(|s| simple(s))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .take(512 - selectors.len().min(512)),
        );
        if selectors.is_empty() {
            return None;
        }
        let group = selectors
            .into_iter()
            .take(512)
            .collect::<Vec<_>>()
            .join(",");
        Some(format!("{group}{{display:none!important}}"))
    }

    pub fn config(&self) -> Config {
        self.settings.borrow().clone()
    }

    #[cfg(windows)]
    pub fn styling(&self) -> bool {
        self.enabled() && self.settings.borrow().cosmetics && self.engine.borrow().is_some()
    }

    #[cfg(windows)]
    pub fn automatic(&self) -> bool {
        self.enabled() && self.settings.borrow().auto_update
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
            .get_or_insert_with(|| compile([]))
            .engine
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
    #[test]
    fn imported_selectors_survive_large_generic_subscriptions() {
        let many = (0..600).map(|i| format!("##.ad{i}\n")).collect::<String>();
        let b = Blocker::default();
        b.install(Some(compile([
            many,
            String::new(),
            "##.zzpersonal\nnews.example.org##.zzspecific\n".to_string(),
        ])));
        b.configure(Config {
            cosmetics: true,
            ..Default::default()
        });
        let css = b.cosmetic_css(TOP).unwrap();
        assert!(css.contains(".zzpersonal") && css.contains(".zzspecific"));
    }
    #[test]
    fn selectors_respect_cosmetic_exceptions_and_never_execute_list_text() {
        for bad in [
            "body",
            ".",
            "#",
            ".a:hover",
            "#a,.b",
            ".foo{color:red}",
            ".a\\b",
            ".a<script>",
            ".a:has(a)",
            "##script:inject",
        ] {
            assert!(!simple(bad));
        }
        let b = Blocker::default();
        let rules=compile(["##.promo\nnews.example.org#@#.promo\nnews.example.org##.sponsor\nnews.example.org##div:has(span)\nnews.example.org##+js(foo)\n".into()]);
        b.install(Some(rules));
        assert!(b.cosmetic_css(TOP).is_none());
        let mut config = Config {
            cosmetics: true,
            ..Default::default()
        };
        b.configure(config.clone());
        assert_eq!(
            b.cosmetic_css(TOP).as_deref(),
            Some(".sponsor{display:none!important}")
        );
        assert_eq!(
            b.cosmetic_css("https://other.org/").as_deref(),
            Some(".promo{display:none!important}")
        );
        config.toggle_site("news.example.org".into());
        b.configure(config);
        assert!(b.cosmetic_css(TOP).is_none());
    }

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
