//! Match only main frames belonging to this window against the same process
//! sample as the totals. The asynchronous reply never holds a page alive.
use super::{Event, Tab, enqueue, trace_state};
use crate::{
    engine::Environment,
    memory,
    metrics::{self, Process, Renderer},
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use webview2_com::{GetProcessExtendedInfosCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::{
    Win32::Foundation::{E_FAIL, HWND},
    core::{BOOL, Error, Interface, Result},
};

pub type Collection = ICoreWebView2ProcessExtendedInfoCollection;

#[derive(Default)]
pub(super) struct Renderers {
    values: HashMap<u64, Renderer>,
    owners: Vec<(u64, u32)>,
    pending: Option<u64>,
}

fn main_frame(tab: &Tab) -> Option<u32> {
    if tab.loading || tab.error.is_some() || tab.view_id == 0 {
        return None;
    }
    let mut frame = 0;
    unsafe {
        tab.page
            .as_ref()?
            .web
            .cast::<ICoreWebView2_20>()
            .ok()?
            .FrameId(&mut frame)
            .ok()?;
    }
    (frame != 0).then_some(frame)
}

fn owners(tabs: &[Tab]) -> Option<Vec<(u64, u32)>> {
    tabs.iter()
        .filter(|t| t.page.is_some())
        .map(|t| Some((t.view_id, main_frame(t)?)))
        .collect()
}

fn process_list(infos: Collection, samples: &[Process]) -> Result<Vec<(Vec<u32>, Option<usize>)>> {
    let mut result = Vec::new();
    unsafe {
        let mut count = 0;
        infos.Count(&mut count)?;
        for i in 0..count {
            let detail = infos.GetValueAtIndex(i)?;
            let info = detail.ProcessInfo()?;
            let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
            info.Kind(&mut kind)?;
            if kind != COREWEBVIEW2_PROCESS_KIND_RENDERER {
                continue;
            }
            let mut pid = 0;
            info.ProcessId(&mut pid)?;
            let mut frames = Vec::new();
            let mut other_frames = false;
            trace_state(0, "renderer found");
            // The iterator borrows the runtime's frame collection. Keep that
            // COM reference alive until the last frame has been read.
            let collection = detail.AssociatedFrameInfos()?;
            trace_state(0, "renderer collection ready");
            let iter = collection.GetIterator()?;
            trace_state(0, "renderer iterator ready");
            let mut more = BOOL::default();
            iter.HasCurrent(&mut more)?;
            trace_state(0, "renderer iterator checked");
            while more.as_bool() {
                let current = iter.GetCurrent()?;
                trace_state(0, "renderer frame returned");
                let item = current.cast::<ICoreWebView2FrameInfo2>()?;
                let mut ty = COREWEBVIEW2_FRAME_KIND::default();
                item.FrameKind(&mut ty)?;
                if ty == COREWEBVIEW2_FRAME_KIND_MAIN_FRAME {
                    let mut id = 0;
                    item.FrameId(&mut id)?;
                    frames.push(id);
                } else {
                    other_frames = true;
                }
                trace_state(0, "renderer frame read");
                iter.MoveNext(&mut more)?;
            }
            if frames.is_empty() {
                continue;
            }
            if other_frames {
                trace_state(0, "renderer includes subframes");
            }
            let pid = u32::try_from(pid).map_err(|_| Error::from(E_FAIL))?;
            // Only the one-frame case can carry a byte estimate. Subframes
            // may belong to other tabs. Missing counters are never zero.
            let bytes = samples
                .iter()
                .find(|p| p.pid == pid && !other_frames)
                .filter(|p| memory::still_current(p))
                .and_then(|p| p.resident);
            if bytes.is_none() && !other_frames {
                trace_state(0, "renderer missing process sample");
            }
            result.push((frames, bytes));
        }
    }
    Ok(result)
}

impl Renderers {
    pub(super) fn request(
        &mut self,
        env: Option<&Environment>,
        owner: HWND,
        ticket: u64,
        tabs: &[Tab],
    ) {
        if self.pending.take().is_some() {
            self.values.clear();
            trace_state(0, "renderer mapping deadline");
        }
        trace_state(0, "renderer checking views");
        let Some(frames) = owners(tabs) else {
            trace_state(0, "renderer waiting for frame identities");
            self.invalidate();
            return;
        };
        if frames != self.owners {
            self.values.clear();
        }
        self.owners = frames;
        let Some(api) = env.and_then(|e| e.cast::<ICoreWebView2Environment13>().ok()) else {
            trace_state(0, "renderer mapping unavailable");
            self.values.clear();
            return;
        };
        if self.owners.is_empty() {
            return;
        }
        let done =
            GetProcessExtendedInfosCompletedHandler::create(Box::new(move |status, infos| {
                enqueue(owner, Event::RendererInfo(ticket, status.ok().and(infos)));
                Ok(())
            }));
        if unsafe { api.GetProcessExtendedInfos(&done) }.is_ok() {
            trace_state(0, "renderer request submitted");
            self.pending = Some(ticket);
        } else {
            trace_state(0, "renderer mapping request refused");
            self.values.clear();
        }
    }

    pub(super) fn receive(
        &mut self,
        ticket: u64,
        infos: Option<Collection>,
        tabs: &[Tab],
        at: Instant,
        samples: &[Process],
    ) {
        trace_state(0, "renderer reply received");
        if self.pending != Some(ticket) {
            return;
        }
        self.pending = None;
        self.values.clear();
        if at.elapsed() > Duration::from_secs(2) {
            return;
        }
        let Some(infos) = infos else {
            trace_state(0, "renderer mapping callback failed");
            return;
        };
        trace_state(0, "renderer enumerating frames");
        let data = match process_list(infos, samples) {
            Ok(data) => data,
            Err(_) => {
                trace_state(0, "renderer enumeration failed");
                return;
            }
        };
        if data.is_empty() {
            trace_state(0, "renderer list has no main frame");
        }
        // A controller may have navigated or gone away since the sample.
        // An apparently exclusive process might have had a second owner.
        let Some(reply) = owners(tabs) else { return };
        if !metrics::stable_owners(&self.owners, &reply) {
            trace_state(0, "renderer owner changed");
            return;
        }
        for (view, frame) in reply {
            let value = metrics::classify(frame, &data);
            trace_state(
                0,
                match value {
                    Renderer::Exclusive(_) => "renderer estimate ready",
                    Renderer::Shared => "renderer shared",
                    Renderer::Unknown => "renderer mapping unknown",
                },
            );
            self.values.insert(view, value);
        }
    }

    pub(super) fn invalidate(&mut self) {
        *self = Self::default();
    }

    pub(super) fn check_membership(&mut self, tabs: &[Tab]) {
        if !tabs
            .iter()
            .filter(|t| t.page.is_some())
            .map(|t| t.view_id)
            .eq(self.owners.iter().map(|(view, _)| *view))
        {
            self.invalidate();
        }
    }

    pub(super) fn label(&self, tab: &Tab) -> String {
        if tab.page.is_none() {
            return "No view".into();
        }
        if tab.loading {
            return "Pending".into();
        }
        match self.values.get(&tab.view_id) {
            Some(Renderer::Exclusive(bytes)) => format!("~{:.1} MiB", *bytes as f64 / 1048576.),
            Some(Renderer::Shared) => "Shared".into(),
            _ => "Unknown".into(),
        }
    }
}
