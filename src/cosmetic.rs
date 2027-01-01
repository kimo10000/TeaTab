//! Apply a fixed display rule in an isolated top-frame world after load.
//! No persistent script, page bridge, scriptlets or content-derived commands.
use crate::app::{Event, enqueue, trace_state};
use serde_json::{Value, json};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2,
};
use windows::{
    Win32::Foundation::HWND,
    core::{HSTRING, Result},
};

pub enum Step {
    Frame,
    World(String),
    Apply(i32),
}

fn reply(step: Step, raw: &str) -> Option<Step> {
    if raw.len() > 512 * 1024 {
        return None;
    }
    let result: Value = serde_json::from_str(raw).ok()?;
    match step {
        Step::Frame => {
            let id = result.pointer("/frameTree/frame/id")?.as_str()?;
            (!id.is_empty() && id.len() < 256).then(|| Step::World(id.to_string()))
        }
        Step::World(_) => {
            let id = i32::try_from(result.get("executionContextId")?.as_i64()?).ok()?;
            (id > 0).then_some(Step::Apply(id))
        }
        Step::Apply(_) => {
            if result.pointer("/result/value").and_then(Value::as_bool) == Some(true) {
                trace_state(0, "cosmetic style installed");
            }
            None
        }
    }
}

pub fn issue(
    web: &ICoreWebView2,
    hwnd: HWND,
    view: u64,
    nav: u64,
    url: &str,
    css: Option<String>,
    step: Step,
) -> Result<()> {
    let (method, params) = match &step {
        Step::Frame => ("Page.getFrameTree", json!({})),
        Step::World(id) => (
            "Page.createIsolatedWorld",
            json!({"frameId":id,"worldName":"TeaTab styles"}),
        ),
        Step::Apply(id) => {
            let Some(css) = css else { return Ok(()) };
            let expression = format!(
                "(()=>{{if(location.href!=={}||!document.head)return false;const group={}.split('{{')[0].split(',').filter(v=>document.querySelector(v));if(!group.length)return false;const s=document.createElement('style');s.textContent=group.join(',')+'{{display:none!important}}';document.head.appendChild(s);return !!s.sheet;}})()",
                json!(url),
                json!(css)
            );
            (
                "Runtime.evaluate",
                json!({"contextId":id,"expression":expression,"silent":true,"returnByValue":true,"timeout":1000}),
            )
        }
    };
    let handler =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, raw| {
            if status.is_ok()
                && let Some(next) = reply(step, &raw)
            {
                enqueue(hwnd, Event::Style(view, nav, next));
            }
            Ok(())
        }));
    unsafe {
        web.CallDevToolsProtocolMethod(
            &HSTRING::from(method),
            &HSTRING::from(params.to_string()),
            &handler,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_missing_frames_and_invalid_world_identifiers() {
        assert!(reply(Step::Frame, "{}").is_none());
        for bad in [
            r#"{"executionContextId":0}"#,
            r#"{"executionContextId":1.1}"#,
            r#"{"executionContextId":4294967296}"#,
        ] {
            assert!(reply(Step::World(String::new()), bad).is_none());
        }
    }
}
