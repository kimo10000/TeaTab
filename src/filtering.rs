//! WebView2 adapter. The existing activity observer sees every original request.
//! If we can't classify or intercept a request, leave it to the runtime.
use crate::blocking::Blocker;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, take_pwstr};
use windows::{
    Win32::System::Com::IStream,
    core::{Interface, PWSTR, Result, w},
};

fn deny(web: &ICoreWebView2, args: &ICoreWebView2WebResourceRequestedEventArgs) -> Result<()> {
    unsafe {
        let response = web
            .cast::<ICoreWebView2_2>()?
            .Environment()?
            .CreateWebResourceResponse(
                None::<&IStream>,
                403,
                w!("Blocked"),
                w!("Content-Type: text/plain\r\nCache-Control: no-store"),
            )?;
        args.SetResponse(&response)
    }
}

pub fn filter(
    web: &ICoreWebView2,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
    blocker: &Blocker,
    document: &crate::navigation::Document,
) -> Result<bool> {
    unsafe {
        let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
        args.ResourceContext(&mut context)?;
        let kind = match context {
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
            | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
            _ => return Ok(false),
        };
        if kind == "script" {
            crate::app::trace_state(0, "filter script observed");
        }
        let mut source = COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS::default();
        args.cast::<ICoreWebView2WebResourceRequestedEventArgs2>()?
            .RequestedSourceKind(&mut source)?;
        if source != COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT {
            crate::app::trace_state(0, "filter source skipped");
            return Ok(false);
        }
        let request = args.Request()?;
        let mut url = PWSTR::null();
        web.Source(&mut url)?;
        let mut top = take_pwstr(url);
        if top.is_empty() || top == "about:blank" {
            let Some(first) = document.initial_source() else {
                crate::app::trace_state(0, "filter no document");
                return Ok(false);
            };
            crate::app::trace_state(0, "filter initial document");
            top = first;
        }
        let mut uri = PWSTR::null();
        request.Uri(&mut uri)?;
        let target = take_pwstr(uri);
        let mut method = PWSTR::null();
        request.Method(&mut method)?;
        Ok(
            blocker.respond(&top, &target, kind, &take_pwstr(method), || {
                let installed = deny(web, args).is_ok();
                if !installed {
                    crate::app::trace_state(0, "filter response refused");
                }
                installed
            }),
        )
    }
}

pub fn register(filters: &ICoreWebView2_22) -> Result<()> {
    // Activity already registered XHR, fetch and media for all sources.
    for kind in [
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT,
    ] {
        unsafe {
            filters.AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                kind,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
            )?;
        }
    }
    Ok(())
}
