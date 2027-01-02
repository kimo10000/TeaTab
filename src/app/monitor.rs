//! Modeless native task manager. Only the app loop reads or changes tabs.
//! A selected row carries a stable tab id, never a mutable tab index.
use super::{
    App, Event, Mode, State, Tab, enqueue,
    management::{Command, Management, Target},
    renderers::{self, Renderers},
};
use crate::{memory, metrics};
use std::time::Instant;
use windows::{
    Win32::{
        Foundation::*,
        System::{
            LibraryLoader::GetModuleHandleW,
            Threading::{ALL_PROCESSOR_GROUPS, GetActiveProcessorCount},
        },
        UI::{
            Controls::{EM_GETSEL, EM_SETSEL},
            Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus},
            WindowsAndMessaging::*,
        },
    },
    core::{Error, HSTRING, PCWSTR, Result},
};

const LIST: i32 = 207;

// Retain an unfinished edit only for an uninterrupted visit to this dialog.
// On blur the browser continues to show the actual committed address.
struct Draft {
    id: u64,
    view: u64,
    url: String,
    text: Vec<u16>,
    range: u32,
}

impl Draft {
    fn capture(edit: HWND, tab: &Tab) -> Option<Self> {
        unsafe {
            if GetFocus() != edit {
                return None;
            }
            let mut text = vec![0u16; GetWindowTextLengthW(edit).max(0) as usize + 1];
            let n = GetWindowTextW(edit, &mut text) as usize;
            text.truncate(n + 1);
            let range = SendMessageW(edit, EM_GETSEL, None, None).0 as u32;
            Some(Self {
                id: tab.id,
                view: tab.view_id,
                url: tab.url.clone(),
                text,
                range,
            })
        }
    }

    fn belongs_to(&self, tab: &Tab) -> bool {
        self.id == tab.id && self.view == tab.view_id && self.url == tab.url
    }

    fn restore(self, edit: HWND) {
        unsafe {
            let _ = SetFocus(Some(edit));
            if GetFocus() == edit && SetWindowTextW(edit, PCWSTR(self.text.as_ptr())).is_ok() {
                SendMessageW(
                    edit,
                    EM_SETSEL,
                    Some(WPARAM((self.range & 0xffff) as usize)),
                    Some(LPARAM((self.range >> 16) as isize)),
                );
            }
        }
    }
}

pub(super) struct Monitor {
    draft: Option<Draft>,
    window: HWND,
    rows: Vec<(u64, String)>,
    displayed: Vec<(u64, Target)>,
    revision: isize,
    renderers: Renderers,
    previous: Option<(Instant, Vec<metrics::Process>)>,
}

impl Drop for Monitor {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}

fn list(h: HWND, msg: u32, index: usize, value: isize) -> isize {
    unsafe { SendDlgItemMessageW(h, LIST, msg, WPARAM(index), LPARAM(value)).0 }
}

fn selection(h: HWND) -> Option<u64> {
    let row = list(h, LB_GETCURSEL, 0, 0);
    if row < 0 {
        return None;
    }
    let id = list(h, LB_GETITEMDATA, row as usize, 0);
    (id > 0).then_some(id as u64)
}

unsafe extern "system" fn dialog(h: HWND, msg: u32, wp: WPARAM, _: LPARAM) -> isize {
    let command = wp.0 as u16 as i32;
    let event = match msg {
        WM_INITDIALOG => return 1,
        WM_ACTIVATE if command == WA_INACTIVE as i32 => Event::MonitorDeactivated,
        WM_CLOSE => Event::CloseMonitor,
        WM_COMMAND if command == LIST && wp.0 >> 16 == LBN_SELCHANGE as usize => {
            Event::ManagerSelection
        }
        WM_COMMAND if (210..=215).contains(&command) && wp.0 >> 16 == 0 => {
            let cmd = match command {
                210 => Command::Suspend,
                211 => Command::Unload,
                212 => Command::Resume,
                213 => Command::Protect,
                214 => Command::All,
                _ => Command::Stop,
            };
            // Read the revision at click time. An earlier queued callback
            // could otherwise turn a pending Resume into a network Restore.
            let revision = unsafe { GetWindowLongPtrW(h, GWLP_USERDATA) };
            Event::Manage(cmd, selection(h).unwrap_or(0), revision)
        }
        WM_COMMAND if command == IDCANCEL.0 => Event::CloseMonitor,
        WM_COMMAND
            if command == IDOK.0 || (command == LIST && wp.0 >> 16 == LBN_DBLCLK as usize) =>
        {
            let Some(id) = selection(h) else { return 1 };
            Event::SwitchFromMonitor(id)
        }
        _ => return 0,
    };
    if let Ok(owner) = unsafe { GetWindow(h, GW_OWNER) } {
        enqueue(owner, event);
    }
    isize::from(msg != WM_ACTIVATE)
}

fn row(tab: &Tab, number: usize, private: bool, now: Instant, renderer: &str) -> String {
    let state = match tab.state {
        _ if tab.error.is_some() => "Unavailable",
        State::Active => "Active",
        State::Warm(_) => "Warm",
        State::Suspending(_) => "Suspending",
        State::Suspended => "Suspended",
        State::Waking(_) => "Resuming",
        State::Unloaded(_) => "Unloaded",
        State::Lazy => "Waiting",
    };
    let protection = match (tab.protected, tab.site_protected) {
        (true, true) => "Tab and site",
        (true, false) => "Tab",
        (false, true) => "Site",
        (false, false) => "None",
    };
    // A page title cannot add a fake column, line or bidi override.
    let title = if private {
        "Private tab".to_owned()
    } else {
        let name: String = tab
            .title
            .chars()
            .take(96)
            .filter(|c| {
                !c.is_control() && !matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            })
            .collect();
        match name.trim() {
            "" if tab.url.is_empty() => "New tab".to_owned(),
            "" => "Untitled page".to_owned(),
            display => display.to_owned(),
        }
    };
    let age = metrics::age(tab.interacted, now);
    format!("{number}\t{state}\t{protection}\t{age}\t{renderer}\t{title}")
}

impl Monitor {
    fn new(owner: HWND) -> Result<Self> {
        let window = unsafe {
            CreateDialogParamW(
                Some(GetModuleHandleW(None)?.into()),
                PCWSTR(std::ptr::without_provenance(121)),
                Some(owner),
                Some(dialog),
                LPARAM(0),
            )?
        };
        let monitor = Self {
            window,
            draft: None,
            rows: vec![],
            displayed: vec![],
            revision: 0,
            renderers: Renderers::default(),
            previous: None,
        };
        let stops = [30_i32, 95, 161, 215, 282];
        if list(window, LB_SETTABSTOPS, stops.len(), stops.as_ptr() as isize) == 0 {
            return Err(Error::from(E_FAIL));
        }
        Ok(monitor)
    }

    pub(super) fn handles(&self, msg: &MSG) -> bool {
        unsafe {
            if msg.hwnd != self.window && !IsChild(self.window, msg.hwnd).as_bool() {
                return false;
            }
            if !IsDialogMessageW(self.window, msg).as_bool() {
                let _ = TranslateMessage(msg);
                DispatchMessageW(msg);
            }
        }
        true
    }

    pub(super) fn displayed(&self, id: u64) -> Option<Target> {
        self.displayed
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, t)| *t)
    }

    pub(super) fn current(&self, revision: isize) -> bool {
        revision != 0 && self.revision == revision
    }

    pub(super) fn invalidate(&mut self) {
        self.renderers.invalidate();
    }

    fn update_rows(&mut self, rows: Vec<(u64, String)>, active: u64) -> Result<()> {
        if self.rows == rows {
            return Ok(());
        }
        let h = self.window;
        let selected = selection(h).unwrap_or(active);
        let index = rows
            .iter()
            .position(|r| r.0 == selected)
            .or_else(|| rows.iter().position(|r| r.0 == active));
        let top = list(h, LB_GETTOPINDEX, 0, 0);
        let first = self.rows.is_empty();
        list(h, LB_RESETCONTENT, 0, 0);
        for (i, (id, text)) in rows.iter().enumerate() {
            let value = HSTRING::from(text.as_str());
            if list(h, LB_ADDSTRING, 0, value.as_ptr() as isize) != i as isize
                || list(h, LB_SETITEMDATA, i, *id as isize) < 0
            {
                return Err(Error::from(E_FAIL));
            }
        }
        if let Some(i) = index {
            list(h, LB_SETCURSEL, i, 0);
        }
        if !first && top >= 0 {
            list(h, LB_SETTOPINDEX, top as usize, 0);
        }
        self.rows = rows;
        Ok(())
    }

    fn update(&mut self, sample: Option<memory::Snapshot>) -> Result<()> {
        let text =
            |id, value: &str| unsafe { SetDlgItemTextW(self.window, id, &HSTRING::from(value)) };
        let mib = |bytes: usize| format!("{:.1} MiB", bytes as f64 / 1048576.0);
        if let Some(s) = sample {
            text(
                201,
                &s.resident.map(mib).unwrap_or_else(|| "Unavailable".into()),
            )?;
            text(209, &mib(s.working_set))?;
            text(202, &mib(s.commit))?;
            text(203, &s.count.to_string())?;
            let cpu = match &self.previous {
                None => "Measuring...".to_owned(),
                Some((time, previous)) => metrics::cpu_percent(
                    previous,
                    &s.processes,
                    s.at.duration_since(*time),
                    unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) },
                )
                .map(|v| format!("{v:.1}%"))
                .unwrap_or_else(|| "Unavailable".into()),
            };
            text(204, &cpu)?;
            self.previous = Some((s.at, s.processes));
        } else {
            self.previous = None;
            self.renderers = Renderers::default();
            text(209, "Unavailable")?;
            for id in 201..=204 {
                text(id, "Unavailable")?;
            }
        }
        Ok(())
    }

    fn refresh(
        &mut self,
        tabs: &[Tab],
        active: usize,
        mode: Mode,
        private: bool,
        controls: &Management,
    ) -> Result<()> {
        let h = self.window;
        let text = |id, value: &str| unsafe { SetDlgItemTextW(h, id, &HSTRING::from(value)) };
        let now = Instant::now();
        self.renderers.check_membership(tabs);
        let n = tabs.len();
        let noun = if n == 1 { "tab" } else { "tabs" };
        text(205, &format!("{mode:?} mode    |    {n} {noun}"))?;
        let rows = tabs
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id, row(t, i + 1, private, now, &self.renderers.label(t))))
            .collect();
        self.update_rows(rows, tabs[active].id)?;
        let displayed: Vec<_> = tabs.iter().map(|t| (t.id, Target::from(t))).collect();
        if self.displayed != displayed {
            self.displayed = displayed;
            self.revision = self.revision.wrapping_add(1).max(1);
            unsafe {
                SetWindowLongPtrW(h, GWLP_USERDATA, self.revision);
            }
        }
        let selected = selection(h).and_then(|id| tabs.iter().find(|t| t.id == id));
        let hidden = selected.filter(|t| t.id != tabs[active].id);
        let busy = controls.busy();
        let restore = hidden.is_some_and(|t| matches!(t.state, State::Unloaded(_)));
        let protected = selected.is_some_and(|t| t.protected);
        text(206, &controls.savings.label())?;
        text(
            208,
            if controls.notice.is_empty() {
                "Select a background tab to manage it. Double-click a row to switch."
            } else {
                &controls.notice
            },
        )?;
        text(212, if restore { "&Restore" } else { "&Resume" })?;
        text(213, if protected { "Un&protect" } else { "&Protect" })?;
        for (id, enabled) in [
            (210, !busy && hidden.is_some_and(|t| t.can_suspend(now))),
            (
                211,
                !busy && hidden.is_some_and(|t| t.can_request_unload(now)),
            ),
            (212, restore || hidden.is_some_and(Tab::can_resume)),
            (213, selected.is_some()),
            (
                214,
                !busy
                    && tabs
                        .iter()
                        .enumerate()
                        .any(|(i, t)| i != active && t.can_request_unload(now)),
            ),
            (215, busy),
            (IDOK.0, selected.is_some()),
        ] {
            unsafe {
                let control = GetDlgItem(Some(h), id)?;
                if !enabled && GetFocus() == control {
                    let _ = SetFocus(Some(GetDlgItem(Some(h), LIST)?));
                }
                let _ = EnableWindow(control, enabled);
            }
        }
        Ok(())
    }
}

impl App {
    pub(super) fn open_monitor(&mut self) -> Result<()> {
        self.sample_interaction();
        let draft = Draft::capture(self.edit, &self.tabs[self.active]);
        if self.monitor.is_none() {
            self.monitor = Some(Monitor::new(self.hwnd)?);
            self.management.notice.clear();
            self.update_monitor(memory::measure(true));
        }
        if let Some(m) = &mut self.monitor {
            m.draft = draft;
            unsafe {
                let _ = ShowWindow(m.window, SW_SHOWNORMAL);
                let _ = SetForegroundWindow(m.window);
            }
        }
        Ok(())
    }

    pub(super) fn discard_monitor_draft(&mut self) {
        if let Some(m) = &mut self.monitor {
            m.draft = None;
        }
    }

    pub(super) fn cancel_monitor(&mut self) {
        let draft = self.monitor.take().and_then(|mut m| m.draft.take());
        if let Some(draft) = draft
            && draft.belongs_to(&self.tabs[self.active])
        {
            draft.restore(self.edit);
        }
    }

    fn monitor_failed(&mut self) {
        self.stop_management();
        self.monitor = None;
        self.notify("TeaTab could not refresh the task manager.");
    }

    pub(super) fn refresh_monitor_rows(&mut self) {
        if let Some(m) = &mut self.monitor
            && self.active < self.tabs.len()
            && m.refresh(
                &self.tabs,
                self.active,
                self.policy.mode,
                self.private,
                &self.management,
            )
            .is_err()
        {
            self.monitor_failed();
        }
    }

    pub(super) fn receive_renderers(&mut self, ticket: u64, infos: Option<renderers::Collection>) {
        if let Some(m) = &mut self.monitor
            && let Some((at, samples)) = &m.previous
        {
            m.renderers.receive(ticket, infos, &self.tabs, *at, samples);
            self.refresh_monitor_rows();
        }
    }

    pub(super) fn update_monitor(&mut self, sample: Option<memory::Snapshot>) {
        let Some(m) = &mut self.monitor else { return };
        if m.update(sample).is_err() {
            self.monitor_failed();
            return;
        }
        if m.previous.is_some() {
            let ticket = self.next_ticket;
            self.next_ticket += 1;
            m.renderers
                .request(self.environment.as_ref(), self.hwnd, ticket, &self.tabs);
        }
        self.refresh_monitor_rows();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_draft_never_follows_a_replacement_page() {
        let mut tab = Tab {
            id: 3,
            view_id: 8,
            url: "https://example.org/".into(),
            ..Default::default()
        };
        let draft = Draft {
            id: 3,
            view: 8,
            url: tab.url.clone(),
            text: vec![0],
            range: 0,
        };
        assert!(draft.belongs_to(&tab));
        tab.id += 1;
        assert!(!draft.belongs_to(&tab));
        tab.id = 3;
        tab.view_id += 1;
        assert!(!draft.belongs_to(&tab));
        tab.view_id = 8;
        tab.url.push('x');
        assert!(!draft.belongs_to(&tab));
    }

    #[test]
    fn rows_keep_their_shape_and_hide_private_titles() {
        let mut t = Tab {
            title: "Hi\t\r\n\u{202e}world".into(),
            protected: true,
            ..Default::default()
        };
        let now = Instant::now();
        let row = |tab: &Tab, n, p| row(tab, n, p, now, "Shared");
        assert_eq!(row(&t, 5, false), "5\tActive\tTab\tNone\tShared\tHiworld");
        t.interacted = Some(now);
        t.state = State::Lazy;
        t.site_protected = true;
        assert_eq!(
            row(&t, 2, true),
            "2\tWaiting\tTab and site\t0s\tShared\tPrivate tab"
        );
        t.state = State::Suspended;
        assert!(row(&t, 12, false).contains("\tSuspended\t"));
        t.error = Some("Crash".into());
        assert!(row(&t, 12, false).contains("\tUnavailable\t"));
    }
}
