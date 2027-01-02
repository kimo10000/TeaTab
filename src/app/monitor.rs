//! Modeless native task manager. Only the app loop reads or changes tabs.
//! A selected row carries a stable tab id, never a mutable tab index.
use super::{App, Event, Mode, State, Tab, enqueue};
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
            Input::KeyboardAndMouse::{GetFocus, SetFocus},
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

fn row(tab: &Tab, number: usize, private: bool) -> String {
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
    format!("{number}\t{state}\t{protection}\t{title}")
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
            previous: None,
        };
        let stops = [34_i32, 111, 190];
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

    fn update(
        &mut self,
        sample: Option<memory::Snapshot>,
        tabs: &[Tab],
        active: usize,
        mode: Mode,
        private: bool,
    ) -> Result<()> {
        let text =
            |id, value: &str| unsafe { SetDlgItemTextW(self.window, id, &HSTRING::from(value)) };
        let mib = |bytes: usize| format!("{:.1} MiB", bytes as f64 / 1048576.0);
        if let Some(s) = sample {
            text(
                201,
                &s.resident.map(mib).unwrap_or_else(|| "Unavailable".into()),
            )?;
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
            for id in 201..=204 {
                text(id, "Unavailable")?;
            }
        }
        let n = tabs.len();
        let noun = if n == 1 { "tab" } else { "tabs" };
        text(205, &format!("{mode:?} mode    |    {n} {noun}"))?;
        let rows = tabs
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id, row(t, i + 1, private)))
            .collect();
        self.update_rows(rows, tabs[active].id)
    }
}

impl App {
    pub(super) fn open_monitor(&mut self) -> Result<()> {
        let draft = Draft::capture(self.edit, &self.tabs[self.active]);
        if self.monitor.is_none() {
            self.monitor = Some(Monitor::new(self.hwnd)?);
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

    pub(super) fn update_monitor(&mut self, sample: Option<memory::Snapshot>) {
        if let Some(m) = &mut self.monitor
            && m.update(
                sample,
                &self.tabs,
                self.active,
                self.policy.mode,
                self.private,
            )
            .is_err()
        {
            self.monitor = None;
            self.notify("TeaTab could not refresh the task manager.");
        }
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
        assert_eq!(row(&t, 5, false), "5\tActive\tTab\tHiworld");
        t.state = State::Lazy;
        t.site_protected = true;
        assert_eq!(row(&t, 2, true), "2\tWaiting\tTab and site\tPrivate tab");
        t.state = State::Suspended;
        assert!(row(&t, 12, false).contains("\tSuspended\t"));
        t.error = Some("Crash".into());
        assert!(row(&t, 12, false).contains("\tUnavailable\t"));
    }
}
