//! Controller-local vetoes are sticky. Keep only transient GET evidence here.
//! Missing event support permanently vetoes automatic unloading.
use std::{cell::Cell, rc::Rc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{Interface, PWSTR, Result, w};

#[derive(Default)]
pub struct Activity {
    veto: Cell<bool>,
    started: Cell<bool>,
    document_get: Cell<bool>,
    success: Cell<bool>,
    pending_get: crate::navigation::Document,
}

impl Activity {
    pub fn block(&self) {
        self.veto.set(true);
    }

    pub fn eligible(&self) -> bool {
        !self.veto.get() && self.document_get.get() && self.success.get()
    }

    pub fn starting(&self) {
        if self.started.replace(true) {
            // Redirects and subsequent navigations can change the request
            // method, hold history, or depend on an earlier document.
            self.block();
        }
        self.success.set(false);
        self.pending_get.start();
    }

    pub fn completed(&self, ok: bool) {
        self.pending_get.complete();
        self.success.set(ok && self.started.get());
    }

    fn observe(&self, context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT, method: &str) {
        if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
            if method != "GET" || self.document_get.replace(true) {
                self.block();
            }
        } else if !matches!(method, "GET" | "HEAD")
            || matches!(
                context,
                // Response headers cannot prove that a streaming body ended.
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
                    | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH
                    | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA
                    | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_EVENT_SOURCE
                    | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET
            )
        {
            self.block();
        }
    }

    pub fn verified_get(&self, url: &str) -> bool {
        self.pending_get.matches(url)
    }

    fn request(&self, args: &ICoreWebView2WebResourceRequestedEventArgs) -> Result<()> {
        unsafe {
            let mut kind = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            args.ResourceContext(&mut kind)?;
            if self.veto.get() && kind != COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                return Ok(());
            }
            let request = args.Request()?;
            let mut method = PWSTR::null();
            request.Method(&mut method)?;
            let method = take_pwstr(method);
            if kind == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                let mut p = PWSTR::null();
                request.Uri(&mut p)?;
                let address = take_pwstr(p);
                self.pending_get.observe(&method, &address);
            }
            self.observe(kind, &method);
        }
        Ok(())
    }

    pub fn install(
        self: &Rc<Self>,
        web: &Rc<ICoreWebView2>,
        blocker: Rc<crate::blocking::Blocker>,
    ) -> Result<()> {
        unsafe {
            let mut token = 0;
            // Bind this handler to the controller without retaining it on close.
            let owner = Rc::downgrade(web);
            let blocker_on = blocker.enabled();
            let debug = std::env::var_os("TEATAB_CHECK_FILTER").is_some();
            let guard = self.clone();
            web.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    if args
                        .as_ref()
                        .is_none_or(|args| guard.request(args).is_err())
                    {
                        guard.pending_get.observe("", "");
                        guard.block();
                        if debug {
                            crate::app::trace_state(0, "filter guard unavailable");
                        }
                    } else if blocker.enabled()
                        && let (Some(web), Some(args)) = (owner.upgrade(), args)
                    {
                        match crate::filtering::filter(
                            &web,
                            &args,
                            &blocker,
                            &guard.pending_get,
                            debug,
                        ) {
                            Ok(true) => crate::app::trace_state(0, "request blocked"),
                            Ok(false) => (),
                            Err(_) => crate::app::trace_state(0, "filter metadata unavailable"),
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            // One wildcard covers the guard and the blocker. Restrict the
            // request type and source in the handler, after observing activity.
            web.cast::<ICoreWebView2_22>()?
                .AddWebResourceRequestedFilterWithRequestSourceKinds(
                    w!("*"),
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                )?;
            if debug {
                crate::app::trace_state(
                    0,
                    if blocker_on {
                        "filter attached"
                    } else {
                        "filter off"
                    },
                );
            }
            if self.install_vetoes(web).is_err() {
                self.block();
            }
            Ok(())
        }
    }

    fn install_vetoes(self: &Rc<Self>, web: &ICoreWebView2) -> Result<()> {
        unsafe {
            let mut token = 0;
            let observer = web.cast::<ICoreWebView2_4>()?;
            let guard = self.clone();
            observer.add_FrameCreated(
                &FrameCreatedEventHandler::create(Box::new(move |_, _| {
                    guard.block();
                    Ok(())
                })),
                &mut token,
            )?;
            let guard = self.clone();
            web.cast::<ICoreWebView2_27>()?.add_ScreenCaptureStarting(
                &ScreenCaptureStartingEventHandler::create(Box::new(move |_, _| {
                    guard.block();
                    Ok(())
                })),
                &mut token,
            )?;
            let guard = self.clone();
            web.cast::<ICoreWebView2_8>()?
                .add_IsDocumentPlayingAudioChanged(
                    &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |_, _| {
                        guard.block();
                        Ok(())
                    })),
                    &mut token,
                )?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(method: &str) -> Activity {
        let guard = Activity::default();
        guard.starting();
        guard.observe(COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, method);
        guard.completed(true);
        guard
    }

    #[test]
    fn require_one_confirmed_read_only_document() {
        let open = Activity::default();
        open.starting();
        open.completed(true);
        assert!(!open.eligible());
        let get = document("GET");
        assert!(get.eligible());
        get.starting();
        get.completed(true);
        assert!(!get.eligible());
        assert!(!document("POST").eligible());
        let failed = document("GET");
        failed.completed(false);
        assert!(!failed.eligible());
    }

    #[test]
    fn transfers_and_activity_block_eviction_for_this_view() {
        for (kind, method) in [
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING, "POST"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH, "GET"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, "HEAD"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH, "POST"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, "PUT"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_EVENT_SOURCE, "GET"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET, "GET"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, "GET"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, "GET"),
        ] {
            let guard = document("GET");
            guard.observe(kind, method);
            assert!(!guard.eligible());
            guard.observe(COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER, "GET");
            assert!(!guard.eligible());
        }
    }
}
