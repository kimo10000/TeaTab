//! Short, isolated requests. No remote debugger, page bridge or persistent script.
//! Defer each subsequent WebView2 call to the UI queue. The owner checks the
//! controller generation and ticket before every step, including the final Close.
use crate::{
    app::{Event, enqueue},
    lifecycle::Position,
};
use std::time::{Duration, Instant};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2,
};
use windows::{
    Data::Json::{JsonObject, JsonValue},
    Win32::Foundation::HWND,
    core::{HSTRING, Result, h},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Inspect,
    Scroll(Position),
}

#[derive(Clone, Copy)]
pub struct Probe {
    pub ticket: u64,
    pub started: Instant,
    pub task: Task,
}

pub enum Step {
    Enable,
    Search,
    Disable(bool),
    Root,
    World(HSTRING),
    Evaluate(i32),
    Complete(Position),
    Blocked,
}

fn coordinate(n: f64) -> Option<i32> {
    (n.fract() == 0.0 && n.abs() <= 100_000_000.0).then_some(n as i32)
}

fn quote(s: &HSTRING) -> Result<HSTRING> {
    JsonValue::CreateStringValue(s)?.Stringify()
}

fn response(step: Step, raw: String) -> Option<Step> {
    let obj = JsonObject::Parse(&HSTRING::from(raw)).ok()?;
    match step {
        Step::Enable => Some(Step::Search),
        Step::Search => Some(Step::Disable(
            obj.GetNamedNumber(h!("resultCount")).ok()? == 0.0,
        )),
        Step::Disable(true) => Some(Step::Root),
        Step::Root => {
            let tree = obj.GetNamedObject(h!("frameTree")).ok()?;
            if tree.HasKey(h!("childFrames")).ok()?
                && tree.GetNamedArray(h!("childFrames")).ok()?.Size().ok()? != 0
            {
                return None;
            }
            let frame = tree.GetNamedObject(h!("frame")).ok()?;
            let id = frame.GetNamedString(h!("id")).ok()?;
            (!id.is_empty()).then_some(Step::World(id))
        }
        Step::World(_) => {
            let context = coordinate(obj.GetNamedNumber(h!("executionContextId")).ok()?)?;
            (context > 0).then_some(Step::Evaluate(context))
        }
        Step::Evaluate(_) => {
            if obj.HasKey(h!("exceptionDetails")).ok()? {
                return None;
            }
            let pair = obj
                .GetNamedObject(h!("result"))
                .ok()?
                .GetNamedArray(h!("value"))
                .ok()?;
            if pair.Size().ok()? != 2 {
                return None;
            }
            Some(Step::Complete(Position {
                x: coordinate(pair.GetNumberAt(0).ok()?)?,
                y: coordinate(pair.GetNumberAt(1).ok()?)?,
            }))
        }
        _ => None,
    }
}

impl Probe {
    pub fn stop_search(web: &ICoreWebView2) {
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        unsafe {
            let _ = web.CallDevToolsProtocolMethod(
                &HSTRING::from("DOM.disable"),
                &HSTRING::from("{}"),
                &done,
            );
        }
    }

    pub fn expired(self, now: Instant) -> bool {
        now.duration_since(self.started) >= Duration::from_secs(10)
    }

    fn expression(self) -> String {
        match self.task {
            Task::Inspect => include_str!("inspect.js").to_owned(),
            Task::Scroll(Position { x, y }) => format!(
                "(() => {{ if (navigator.userActivation?.hasBeenActive !== false ||
                    scrollX !== 0 || scrollY !== 0) return null;
                    scrollTo({{left:{x},top:{y},behavior:'instant'}});
                    return [Math.round(scrollX),Math.round(scrollY)]; }})()"
            ),
        }
    }

    pub fn issue(self, web: &ICoreWebView2, hwnd: HWND, view: u64, step: Step) -> Result<()> {
        let (method, args) = match &step {
            Step::Enable => ("DOM.enable", "{}".to_owned()),
            // Chromium also queries author shadow roots, including closed ones.
            // Only the count crosses the boundary. Never request matching nodes.
            Step::Search => (
                "DOM.performSearch",
                concat!(
                    r#"{"query":"form,input,textarea,select,[contenteditable],[role=textbox],"#,
                    r#"audio,video,canvas,iframe,frame,object,embed,[download],dialog[open]"}"#
                )
                .to_owned(),
            ),
            Step::Disable(_) => ("DOM.disable", "{}".to_owned()),
            Step::Root => ("Page.getFrameTree", "{}".to_owned()),
            Step::World(id) => (
                "Page.createIsolatedWorld",
                format!(
                    r#"{{"frameId":{},"worldName":"TeaTab layout"}}"#,
                    quote(id)?
                ),
            ),
            Step::Evaluate(context) => (
                "Runtime.evaluate",
                format!(
                    r#"{{"contextId":{context},"expression":{},"silent":true,"returnByValue":true,"timeout":1500}}"#,
                    quote(&HSTRING::from(self.expression()))?
                ),
            ),
            _ => return Ok(()),
        };
        let handler =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, raw| {
                let cleanup = matches!(step, Step::Search | Step::Enable);
                let reply = status
                    .ok()
                    .and_then(|_| response(step, raw))
                    .unwrap_or(if cleanup {
                        Step::Disable(false)
                    } else {
                        Step::Blocked
                    });
                enqueue(hwnd, Event::Inspection(view, self.ticket, reply));
                Ok(())
            }));
        unsafe {
            web.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(args), &handler)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_partial_or_untrusted_layout_results() {
        let _apartment = unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            )
            .ok()
            .unwrap();
            struct Apartment;
            impl Drop for Apartment {
                fn drop(&mut self) {
                    unsafe { windows::Win32::System::Com::CoUninitialize() }
                }
            }
            Apartment
        };
        let read = |s: &str| response(Step::Evaluate(1), s.to_owned());
        for bad in [
            r#"{}"#,
            r#"{"result":{"value":null}}"#,
            r#"{"result":{"value":[0]}}"#,
            r#"{"result":{"value":[123,-3.5]}}"#,
            r#"{"result":{"value":[0,1e20]}}"#,
            r#"{"exceptionDetails":{},"result":{"value":[0,1]}}"#,
        ] {
            assert!(read(bad).is_none());
        }
        assert!(matches!(
            read(r#"{"result":{"value":[-100,927]}}"#),
            Some(Step::Complete(Position { x: -100, y: 927 }))
        ));
    }
}
