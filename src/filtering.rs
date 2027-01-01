//! WebView2 adapter. The existing activity observer sees every original request.
//! If we can't classify or intercept a request, leave it to the runtime.
use crate::blocking::Blocker;
use std::rc::Rc;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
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
                w!("Cache-Control: no-store\r\nContent-Length: 0\r\n"),
            )?;
        args.SetResponse(&response)
    }
}

fn filter(
    web: &ICoreWebView2,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
    blocker: &Blocker,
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
        let mut source = COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS::default();
        args.cast::<ICoreWebView2WebResourceRequestedEventArgs2>()?
            .RequestedSourceKind(&mut source)?;
        if source != COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT {
            return Ok(false);
        }
        let request = args.Request()?;
        let mut url = PWSTR::null();
        web.Source(&mut url)?;
        let top = take_pwstr(url);
        let mut uri = PWSTR::null();
        request.Uri(&mut uri)?;
        let target = take_pwstr(uri);
        let mut method = PWSTR::null();
        request.Method(&mut method)?;
        Ok(
            blocker.respond(&top, &target, kind, &take_pwstr(method), || {
                deny(web, args).is_ok()
            }),
        )
    }
}

pub fn install(web: &ICoreWebView2, blocker: Rc<Blocker>) -> Result<()> {
    unsafe {
        // Activity already registered XHR, fetch and media for all sources.
        let filters = web.cast::<ICoreWebView2_22>()?;
        for kind in [
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT,
        ] {
            filters.AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                kind,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
            )?;
        }
        let mut token = 0;
        web.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
                if blocker.enabled()
                    && let (Some(web), Some(args)) = (sender, args)
                    && filter(&web, &args, &blocker).unwrap_or(false)
                {
                    crate::app::trace_state(0, "request blocked");
                }
                Ok(())
            })),
            &mut token,
        )
    }
}
