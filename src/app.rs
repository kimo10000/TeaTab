mod management;
mod monitor;
mod renderers;
mod tools;
use crate::{
    bookmarks::{self, Bookmark},
    chrome::{Canvas, Layout},
    dialogs, downloads,
    engine::{self, Controller, Environment, Page},
    lifecycle::{Mode, Policy, Position, State},
    memory,
    menu::{self, BookmarkChoice, Choice},
    navigation,
    permissions::Grants,
    profile::{Journal, Preferences},
    recovery::{Probe, Step, Task},
    sites::Sites,
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::Rc,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW},
        UI::{
            Controls::{EM_SETCUEBANNER, EM_SETLIMITTEXT, EM_SETSEL},
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    New,
    Close(usize),
    CloseActive,
    Select(usize),
    Next,
    Prev,
    Back,
    Forward,
    Reload,
    Stop,
    Address,
    Submit,
    Queue,
    Options,
    TaskManager,
    Tools,
    Private,
    History,
    Settings,
    Downloads,
    Recover,
    Bookmarks,
    ToggleBookmark,
    Protect,
    Escape,
    SelectAll,
}

impl Action {
    pub fn accepts_key(self, flags: i32) -> bool {
        // Bit 30 is the previous key state in both Win32 and WebView2.
        !matches!(
            self,
            Self::Protect
                | Self::Queue
                | Self::Options
                | Self::TaskManager
                | Self::ToggleBookmark
                | Self::Bookmarks
                | Self::Tools
                | Self::Private
                | Self::Settings
                | Self::History
                | Self::Downloads
                | Self::Recover
        ) || flags & (1 << 30) == 0
    }
}

pub enum Event {
    Environment(Result<Environment>),
    Failed(u64, bool),
    Download(downloads::Transfer),
    Cleared(bool, bool),
    Created(u64, Result<Controller>),
    Suspended(u64, u64, bool),
    Loading(u64, u64),
    Loaded(u64, u64, bool),
    Inspection(u64, u64, Step),
    Style(u64, u64, crate::cosmetic::Step),
    Refresh(u64),
    Open(String),
    Action(Action),
    Click(i32, i32, bool),
    Hover(i32, i32),
    Resize,
    Move,
    Paint,
    Memory,
    Foreground(bool, Instant),
    Manage(management::Command, u64, isize),
    ManagerSelection,
    RendererInfo(u64, Option<renderers::Collection>),
    CloseMonitor,
    MonitorDeactivated,
    SwitchFromMonitor(u64),
    Quit,
    Blur,
}

// The message loop is the sole owner of the app. HWND callbacks can be
// re-entrant, so they only enqueue work, never borrow the app or synchronously
// close WebViews. Posted messages carry no pointers or commands.
thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
}

pub fn enqueue(hwnd: HWND, event: Event) {
    EVENTS.with_borrow_mut(|q| q.push_back(event));
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_APP, WPARAM(0), LPARAM(0));
    }
}

pub fn shortcut(key: u32) -> Option<Action> {
    let down = |v: VIRTUAL_KEY| unsafe { GetKeyState(v.0 as i32) < 0 };
    let ctrl = down(VK_CONTROL);
    let alt = down(VK_MENU);
    let shift = down(VK_SHIFT);
    key_action(ctrl, alt, shift, key)
}

fn key_action(ctrl: bool, alt: bool, shift: bool, key: u32) -> Option<Action> {
    use Action::*;
    match (ctrl, alt, key) {
        (false, false, 27) if shift => Some(TaskManager),
        (true, false, 0x4e) if shift => Some(Private),
        (true, false, 0x48) if !shift => Some(History),
        (true, false, 0x4a) if !shift => Some(Downloads),
        (true, false, 0xbc) if !shift => Some(Settings),
        (false, true, 0x46) if !shift => Some(Tools),
        (true, false, 0x54) if !shift => Some(New),
        (true, false, 0x44) if !shift => Some(ToggleBookmark),
        (true, false, 0x4f) if shift => Some(Bookmarks),
        (true, false, 0x4d) if shift => Some(Options),
        (true, false, 0x4b) if shift => Some(Protect),
        (true, false, 0x57) => Some(CloseActive),
        (true, false, 0x4c) | (false, true, 0x44) | (false, false, 0x75) => Some(Address),
        (true, false, 0x09) => Some(if shift { Prev } else { Next }),
        (true, false, 0x31..=0x38) => Some(Select((key - 0x31) as usize)),
        (true, false, 0x39) => Some(Select(usize::MAX)),
        (false, true, 0x25) => Some(Back),
        (false, true, 0x27) => Some(Forward),
        (false, false, 0x74) | (true, false, 0x52) => Some(Reload),
        _ => None,
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    unsafe {
        match msg {
            WM_ACTIVATE => {
                enqueue(
                    hwnd,
                    Event::Foreground(wp.0 as u16 as u32 != WA_INACTIVE, Instant::now()),
                );
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            WM_DESTROY | WM_CLOSE => enqueue(hwnd, Event::Quit),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                let _ = EndPaint(hwnd, &ps);
                enqueue(hwnd, Event::Paint);
            }
            WM_GETMINMAXINFO => {
                let m = &mut *(lp.0 as *mut MINMAXINFO);
                let dpi = GetDpiForWindow(hwnd) as i32;
                m.ptMinTrackSize = POINT {
                    x: 560 * dpi / 96,
                    y: 360 * dpi / 96,
                };
            }
            WM_DPICHANGED => {
                let r = *(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                enqueue(hwnd, Event::Resize);
            }
            WM_SIZE => enqueue(hwnd, Event::Resize),
            WM_MOVE => enqueue(hwnd, Event::Move),
            // TrackPopupMenu runs a nested loop. Coalesce timer messages until
            // the app can take a fresh measurement and process one interval.
            WM_TIMER if wp.0 == 1 => {
                if !EVENTS.with_borrow(|q| q.iter().any(|e| matches!(e, Event::Memory))) {
                    enqueue(hwnd, Event::Memory);
                }
            }
            WM_COMMAND if (wp.0 >> 16) as u32 == EN_KILLFOCUS => enqueue(hwnd, Event::Blur),
            WM_LBUTTONUP | WM_MBUTTONUP => enqueue(hwnd, Event::Click(x, y, msg == WM_MBUTTONUP)),
            WM_MOUSEWHEEL => {
                let mut cursor = POINT { x, y };
                if !ScreenToClient(hwnd, &mut cursor).as_bool()
                    || cursor.y < 0
                    || cursor.y >= 45 * GetDpiForWindow(hwnd) as i32 / 96
                {
                    return DefWindowProcW(hwnd, msg, wp, lp);
                }
                if (wp.0 >> 16) as i16 > 0 {
                    enqueue(hwnd, Event::Action(Action::Prev));
                } else {
                    enqueue(hwnd, Event::Action(Action::Next));
                }
            }
            WM_MOUSEMOVE => {
                let mut event = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    ..Default::default()
                };
                let _ = TrackMouseEvent(&mut event);
                enqueue(hwnd, Event::Hover(x, y));
            }
            0x02a3 => enqueue(hwnd, Event::Hover(-1, -1)), // WM_MOUSELEAVE
            WM_APP => {}
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    LRESULT(0)
}

pub fn icon(px: i32) -> Result<HICON> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let raw = LoadImageW(
            Some(instance.into()),
            PCWSTR(std::ptr::without_provenance(1)),
            IMAGE_ICON,
            px,
            px,
            LR_SHARED,
        )?;
        Ok(HICON(raw.0))
    }
}

#[derive(Default)]
pub struct Tab {
    id: u64,
    // A logical tab survives eviction. Controller callbacks never do.
    view_id: u64,
    suspended_since: Option<Instant>,
    interacted: Option<Instant>,
    cooldown: Option<Instant>,
    probe: Option<Probe>,
    restore: Option<(String, Position)>,
    pub state: State,
    pub protected: bool,
    pub site_protected: bool,
    retry_after: Option<Instant>,
    session_url: Option<String>,
    pub title: String,
    pub url: String,
    pub page: Option<Page>,
    opening: bool,
    pub loading: bool,
    navigation_id: Option<u64>,
    style_id: Option<u64>,
    pub back: bool,
    pub forward: bool,
    pub error: Option<String>,
}

impl Tab {
    fn cancel_probe(&mut self) {
        if self.probe.take().is_some_and(|p| p.task == Task::Inspect)
            && let Some(page) = &self.page
        {
            Probe::stop_search(&page.web);
        }
    }

    fn progress(&mut self, id: u64, start: bool) {
        if start {
            if self.navigation_id.is_some_and(|previous| previous != id) {
                self.restore = None;
            }
            self.cancel_probe();
            self.suspended_since = None;
            if matches!(
                self.state,
                State::Suspended | State::Suspending(_) | State::Waking(_)
            ) {
                self.state = State::Warm(Instant::now());
            }
            self.navigation_id = Some(id);
            self.style_id = None;
            self.loading = true;
        } else if self.navigation_id == Some(id) {
            // Only a fresh, verified GET below can repopulate a completed tab.
            // A same-URL failure or POST does not emit a new SourceChanged.
            self.session_url.take();
            self.navigation_id = None;
            self.loading = false;
        }
    }

    fn begin(&mut self, target: String, submitted: Result<()>) -> Result<()> {
        submitted?;
        self.cancel_probe();
        if self
            .restore
            .as_ref()
            .is_some_and(|(saved, _)| *saved != target)
        {
            self.restore = None;
        }
        // Live pages take their address and loading state from WebView2.
        // Fragment changes can update the source without a loading event.
        if self.page.is_none() {
            self.error = None;
            self.loading = true;
            self.url = target;
        }
        Ok(())
    }

    fn source(&mut self, url: String) {
        if !url.is_empty() {
            if url != self.url {
                self.session_url = None;
                self.cancel_probe();
            }
            self.url = url;
        }
    }

    fn attach(&mut self, result: Result<Page>) {
        self.opening = false;
        match result {
            Ok(page) => self.page = Some(page),
            Err(e) => self.failed(e),
        }
    }

    fn failed(&mut self, e: Error) {
        if std::env::var_os("TEATAB_DIAGNOSTICS").is_some() {
            eprintln!("Page operation failed: {e:?}");
        }
        self.unavailable(format!(
            "WebView2 error ({:#010x}). Reload to retry.",
            e.code().0
        ));
    }

    fn restore_failed(&mut self) {
        trace_state(self.id, "restore failed");
        self.unavailable("Could not restore this page. Reload to try again.".into());
    }

    fn unavailable(&mut self, message: String) {
        self.opening = false;
        self.loading = false;
        self.navigation_id = None;
        self.back = false;
        self.forward = false;
        self.page = None;
        self.view_id = 0;
        self.probe = None;
        self.suspended_since = None;
        if let Some((saved, _)) = &self.restore {
            self.url.clone_from(saved);
        }
        self.error = Some(message);
    }

    fn display(&mut self, area: RECT, visible: bool) {
        if let Some(page) = &self.page
            && let Err(error) = page.show(area, visible)
        {
            self.failed(error);
        }
    }

    fn update_site(&mut self, sites: &Sites) {
        self.site_protected = sites.protects(&self.url);
        if !self.site_protected || !matches!(self.state, State::Suspended | State::Suspending(_)) {
            return;
        }
        self.cancel_probe();
        self.suspended_since = None;
        self.wake_hidden();
    }

    fn wake_hidden(&mut self) {
        let confirmed = self
            .page
            .as_ref()
            .is_none_or(|page| page.resume().is_ok() && matches!(page.suspended(), Ok(false)));
        self.state.wake(confirmed, Instant::now());
        trace_state(
            self.id,
            if confirmed && self.site_protected {
                "resumed for site"
            } else if confirmed {
                "resumed while hidden"
            } else {
                "resume unavailable"
            },
        );
    }

    fn inactive(&self) -> bool {
        !self.protected
            && !self.site_protected
            && !self.loading
            && !self.opening
            && self.navigation_id.is_none()
            && self.error.is_none()
    }

    fn eligible(&self, now: Instant) -> bool {
        matches!(self.state, State::Warm(_))
            && self.inactive()
            && self.retry_after.is_none_or(|retry| now >= retry)
    }

    fn discardable(&self, now: Instant) -> bool {
        self.state == State::Suspended
            && self.inactive()
            && !self.back
            && !self.forward
            && self.restore.is_none()
            && self.cooldown.is_none_or(|until| now >= until)
            && navigation::allowed(&self.url)
    }

    fn current_probe(&self, view: u64, ticket: u64, now: Instant) -> Option<Probe> {
        self.probe
            .filter(|p| view != 0 && self.view_id == view && p.ticket == ticket && !p.expired(now))
    }

    fn release(&mut self, position: Position) {
        self.view_id = 0;
        self.page = None;
        self.state = State::Unloaded(position);
        self.suspended_since = None;
        self.retry_after = None;
        self.probe = None;
    }

    fn activate(&mut self) -> State {
        self.retry_after = None;
        self.suspended_since = None;
        if matches!(
            self.probe,
            Some(Probe {
                task: Task::Inspect,
                ..
            })
        ) {
            self.cancel_probe();
        }
        let previous = std::mem::take(&mut self.state);
        if let State::Unloaded(position) = previous {
            self.restore = Some((self.url.clone(), position));
            self.cooldown = Some(Instant::now() + Duration::from_secs(120));
        }
        previous
    }

    pub fn restoring(&self) -> bool {
        self.restore.is_some()
    }

    pub fn caption(&self) -> &str {
        if self.error.is_some() {
            "Page unavailable"
        } else if !self.title.is_empty() {
            &self.title
        } else if self.loading {
            "Loading…"
        } else if !self.url.is_empty() {
            &self.url
        } else {
            "New tab"
        }
    }
}

pub struct App {
    pub hwnd: HWND,
    edit: HWND,
    font: HFONT,
    pub layout: Layout,
    canvas: Option<Canvas>,
    pub tabs: Vec<Tab>,
    pub bookmarks: Vec<Bookmark>,
    pub private: bool,
    dir: std::path::PathBuf,
    pub prefs: Preferences,
    pub grants: Rc<Grants>,
    pub blocker: Rc<crate::blocking::Blocker>,
    pub trial: Option<crate::retention::Trial>,
    pub lists: crate::subscriptions::Service,
    pub updates: crate::updates::Checker,
    pub install: crate::installer::Install,
    pub journal: Option<Journal>,
    pub transfers: Vec<downloads::Transfer>,
    session_warning: bool,
    history_warning: bool,
    pub active: usize,
    next_id: u64,
    policy: Policy,
    custom: Policy,
    sites: Sites,
    monitor: Option<monitor::Monitor>,
    management: management::Management,
    foreground_since: Option<Instant>,
    pub resident: Option<usize>,
    next_ticket: u64,
    environment: Option<Environment>,
    waiting_environment: Option<Environment>,
    starting: bool,
    pub hover: Option<Action>,
    pub reading: String,
    running: bool,
    dirty: bool,
}

pub(crate) fn trace_state(id: u64, state: &str) {
    if std::env::var_os("TEATAB_DIAGNOSTICS").is_some() {
        eprintln!("Tab {id} {state}");
    }
}

pub fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        // The installer observes this marker and must never close a window.
        // Hold it until the process exits, including any private file cleanup.
        let _window_marker = windows::Win32::System::Threading::CreateMutexW(
            None,
            false,
            w!("Local\\TeaTab.Browser.Running"),
        )?;
        let private = std::env::args_os().any(|s| s == "--private");
        let temp = if private {
            Some(tools::PrivateDirectory::create()?)
        } else {
            None
        };
        let result = run_window(temp.as_ref());
        EVENTS.with_borrow_mut(|q| q.clear());
        CoUninitialize();
        result
    }
}

fn run_window(temp: Option<&tools::PrivateDirectory>) -> Result<()> {
    let private = temp.is_some();
    let dir = match temp {
        Some(t) => t.0.clone(),
        None => engine::profile()?,
    };
    let blocker = Rc::new(crate::blocking::Blocker::default());
    let filter_settings_valid = private
        || match crate::profile::filtering(&dir) {
            Ok(config) => {
                blocker.configure(config);
                true
            }
            Err(_) => {
                blocker.configure(crate::blocking::Config {
                    disabled: true,
                    ..Default::default()
                });
                false
            }
        };
    let loaded = if private {
        Ok(Preferences::private())
    } else {
        Preferences::load(&dir)
    };
    let valid = loaded.is_ok();
    let prefs = loaded.unwrap_or_default();
    let journal = if !private && valid {
        Journal::open(&dir, prefs.restore).ok()
    } else {
        None
    };
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: icon(32)?,
            hIconSm: icon(16)?,
            lpszClassName: w!("TeaTab.Main"),
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(Error::from_thread());
        }
        let dpi = GetDpiForSystem() as i32;
        let mut work = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(std::ptr::from_mut(&mut work).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )?;
        let width = (1200 * dpi / 96).min(work.right - work.left - 24);
        let height = (800 * dpi / 96).min(work.bottom - work.top - 24);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!("TeaTab"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            work.left + (work.right - work.left - width) / 2,
            work.top + (work.bottom - work.top - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0,
            0,
            1,
            1,
            Some(hwnd),
            None,
            Some(instance),
            None,
        )?;
        SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(32768)), None);
        SendMessageW(
            edit,
            EM_SETCUEBANNER,
            Some(WPARAM(1)),
            Some(LPARAM(
                w!("Search Google or type an address").as_ptr() as isize
            )),
        );
        let args: Vec<_> = std::env::args_os()
            .skip(1)
            .filter_map(|s| s.into_string().ok())
            .collect();
        let sites = if args.iter().any(|a|a.starts_with("--protect-site=")){ Sites::launch(&args) }else{prefs.site_rules()}.ok_or_else(|| Error::new(E_INVALIDARG,
            "Use a host name such as --protect-site=example.org, without a URL, port or wildcard."))?;
        let mut policy = if args.iter().any(|s| {
            [
                "--mode=",
                "--warm-tabs=",
                "--budget-mib=",
                "--idle-seconds=",
                "--unload-seconds=",
            ]
            .iter()
            .any(|key| s.starts_with(key))
        }) {
            Policy::launch(&args)
        } else {
            prefs.policy(prefs.mode)
        };
        let (reading, resident) = memory::reading(memory::measure(false).as_ref());
        policy.sample(resident, memory::physical());
        let install = if private {
            crate::installer::Install::default()
        } else {
            crate::installer::Install::init(&dir)
        };
        let mut app = App {
            install,
            hwnd,
            edit,
            font: HFONT::default(),
            layout: Layout::new(hwnd)?,
            canvas: None,
            tabs: Vec::new(),
            // A corrupt bookmark file must never prevent a browser launch.
            // Opening the menu rereads the file and reports errors before edits.
            bookmarks: if private {
                Vec::new()
            } else {
                bookmarks::read(&dir).unwrap_or_default()
            },
            private,
            dir,
            journal,
            grants: Rc::default(),
            trial: None,
            lists: crate::subscriptions::Service::default(),
            updates: crate::updates::Checker::default(),
            blocker,
            transfers: Vec::new(),
            history_warning: false,
            session_warning: false,
            active: 0,
            next_id: 1,
            policy,
            custom: if policy.mode == Mode::Custom {
                policy
            } else {
                prefs.policy(Mode::Custom)
            },
            prefs,
            sites,
            monitor: None,
            management: Default::default(),
            foreground_since: None,
            resident,
            next_ticket: 1,
            environment: None,
            waiting_environment: None,
            starting: false,
            reading,
            hover: None,
            running: true,
            dirty: true,
        };
        if !private && app.blocker.enabled() {
            app.lists.restore(&app.dir);
        }
        app.trace_policy();
        app.resize()?;
        let load_all = args.iter().any(|arg| arg == "--load-all");
        let mut urls = args
            .into_iter()
            .filter(|s| navigation::allowed(s))
            .peekable();
        while let Some(url) = urls.next() {
            if load_all || urls.peek().is_none() {
                app.new_tab(Some(url))?;
            } else {
                app.defer(url);
            }
        }
        if app.tabs.is_empty()
            && app.pending().is_some_and(|s| s.clean)
            && app.restore_tabs().is_err()
        {
            app.notify("The previous session could not be opened.");
        }
        if app.tabs.is_empty() {
            app.new_tab(None)?;
        }
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        if app.tabs[app.active].url.is_empty() {
            app.address();
        }
        if SetTimer(Some(hwnd), 1, 2000, None) == 0 {
            return Err(Error::from_thread());
        }
        if !filter_settings_valid {
            app.notify("TeaTab could not read the filter settings. Ad filtering is off. The settings files have been preserved.");
        }
        if !valid {
            app.notify(
                "TeaTab could not read settings. Password saving and session recovery are off.",
            );
        }
        if app.prefs.restore && app.journal.is_none() {
            app.notify("This profile is busy or the session file is damaged. This window won’t save a session.");
        }
        app.save_session(false);
        if !private && app.install.daily(&app.dir) {
            app.check_update(true);
        }
        let result = app.event_loop();
        let session_saved = result.is_ok() && app.save_session(true);
        app.transfers.clear();
        let _ = KillTimer(Some(hwnd), 1);
        app.monitor = None;
        app.tabs.clear();
        app.environment = None;
        app.canvas = None;
        if session_saved && !private && app.install.finish(&app.dir).is_err() {
            app.notify("The update could not start. Reopen TeaTab and check for updates again.");
        }
        let _ = DestroyWindow(hwnd);
        let _ = DeleteObject(app.font.into());
        result
    }
}

impl App {
    fn event_loop(&mut self) -> Result<()> {
        let mut msg = MSG::default();
        while self.running {
            while let Some(e) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
                let update = matches!(
                    e,
                    Event::Refresh(_)
                        | Event::Loaded(..)
                        | Event::Open(_)
                        | Event::SwitchFromMonitor(_)
                        | Event::Manage(..)
                        | Event::Action(_)
                        | Event::Click(..)
                );
                self.handle(e)?;
                if update && self.running {
                    self.save_session(false);
                }
                if !self.running {
                    return Ok(());
                }
            }
            if self.dirty && !unsafe { IsIconic(self.hwnd) }.as_bool() {
                self.dirty = false;
                if self.canvas.is_none() {
                    self.canvas = Some(Canvas::new(self).map_err(|e| {
                        Error::new(e.code(), format!("Creating Direct2D toolbar: {e}"))
                    })?);
                }
                if let Some(canvas) = &self.canvas
                    && let Err(e) = canvas.draw(self)
                {
                    if e.code() != D2DERR_RECREATE_TARGET {
                        return Err(e);
                    }
                    self.canvas = None;
                    enqueue(self.hwnd, Event::Paint);
                }
            }
            unsafe {
                match GetMessageW(&mut msg, None, 0, 0).0 {
                    -1 => return Err(Error::from_thread()),
                    0 => break,
                    _ => {}
                }
                if self.monitor.as_ref().is_some_and(|m| m.handles(&msg)) {
                    continue;
                }
                if matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
                    let key = msg.wParam.0 as u32;
                    let action = if msg.hwnd == self.edit {
                        match key {
                            13 => {
                                let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                                let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                                Some(if ctrl && shift {
                                    Action::Queue
                                } else {
                                    Action::Submit
                                })
                            }
                            27 => shortcut(key).or(Some(Action::Escape)),
                            65 if GetKeyState(VK_CONTROL.0 as i32) < 0 => Some(Action::SelectAll),
                            _ => shortcut(key),
                        }
                    } else {
                        shortcut(key)
                    };
                    if let Some(action) = action {
                        if action.accepts_key(msg.lParam.0 as i32) {
                            self.action(action)?;
                            if self.running {
                                self.advance_management();
                                self.refresh_monitor_rows();
                                self.save_session(false);
                            }
                        }
                        continue;
                    }
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }

    fn resize(&mut self) -> Result<()> {
        if unsafe { IsIconic(self.hwnd) }.as_bool() {
            return Ok(());
        }
        self.layout = Layout::new(self.hwnd)?;
        self.canvas = None;
        let l = &self.layout;
        unsafe {
            let font = CreateFontW(
                -l.px(15.),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            );
            if !font.is_invalid() {
                SendMessageW(
                    self.edit,
                    WM_SETFONT,
                    Some(WPARAM(font.0 as usize)),
                    Some(LPARAM(1)),
                );
                if !self.font.is_invalid() {
                    let _ = DeleteObject(self.font.into());
                }
                self.font = font;
            }
            MoveWindow(
                self.edit,
                l.px(154.),
                l.px(59.),
                l.px(l.star().left - 159.),
                l.px(22.),
                true,
            )?;
        }
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.display(l.page(), true);
        }
        self.dirty = true;
        Ok(())
    }

    fn address(&self) {
        unsafe {
            let _ = SetFocus(Some(self.edit));
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }

    fn set_url(&self) -> Result<()> {
        unsafe { SetWindowTextW(self.edit, &HSTRING::from(&self.tabs[self.active].url)) }
    }

    fn refresh(&mut self, force: bool) -> Result<()> {
        self.dirty = true;
        let tab = &self.tabs[self.active];
        unsafe {
            SetWindowTextW(
                self.hwnd,
                &HSTRING::from(format!(
                    "{} — TeaTab{}",
                    tab.caption(),
                    if self.private { " Private" } else { "" }
                )),
            )?;
            if force || GetFocus() != self.edit {
                self.set_url()?;
            }
        }
        Ok(())
    }

    fn user_select(&mut self, i: usize) -> Result<()> {
        self.sample_interaction();
        if let Some(t) = self.tabs.get_mut(i) {
            t.interacted = Some(Instant::now());
        }
        if i >= self.tabs.len() || i == self.active {
            return self.select(i);
        }
        let from = self.tabs[self.active].id;
        self.select(i)?;
        if let Some(trial) = &mut self.trial {
            trial.switch(from, self.tabs[i].id);
            if std::env::var_os("TEATAB_DIAGNOSTICS").is_some() {
                eprintln!(
                    "Mode Retention switches {} lru {} predicted {}",
                    trial.switches, trial.lru_hits, trial.predicted_hits
                );
            }
        }
        Ok(())
    }

    fn select(&mut self, i: usize) -> Result<()> {
        if i >= self.tabs.len() {
            return Ok(());
        }
        if self.active != i
            && let Some(t) = self.tabs.get_mut(self.active)
        {
            t.display(self.layout.page(), false);
            t.state.hide(Instant::now());
        }
        self.active = i;
        self.foreground_since = self.foreground_since.map(|_| Instant::now());
        let tab = &mut self.tabs[i];
        let previous = tab.activate();
        if matches!(previous, State::Unloaded(_)) {
            trace_state(tab.id, "restoring");
            let url = tab.url.clone();
            return self.go(url);
        }
        if previous == State::Lazy {
            tab.title.clear();
            let url = std::mem::take(&mut tab.url);
            return self.go(url);
        }
        // Visibility also resumes WebView2 if explicit Resume fails.
        if matches!(
            previous,
            State::Suspended | State::Suspending(_) | State::Waking(_)
        ) && let Some(page) = &tab.page
            && page.resume().is_ok()
            && matches!(page.suspended(), Ok(false))
        {
            trace_state(tab.id, "resumed");
        }
        self.tabs[i].display(self.layout.page(), true);
        self.refresh(true)?;
        if let Some(p) = &self.tabs[i].page {
            p.focus();
        } else if self.tabs[i].url.is_empty() {
            self.address();
        } else {
            unsafe {
                let _ = SetFocus(Some(self.hwnd));
            }
        }
        Ok(())
    }

    fn close(&mut self, i: usize) -> Result<()> {
        if i >= self.tabs.len() {
            return Ok(());
        }
        if self.tabs.len() == 1 && !self.can_exit() {
            return Ok(());
        }
        let active = self.active == i;
        let removed = self.tabs.remove(i);
        if let Some(trial) = &mut self.trial {
            trial.forget(removed.id);
        }
        if removed.state == State::Lazy {
            trace_state(removed.id, "closed before loading");
        } else if matches!(removed.state, State::Unloaded(_)) {
            trace_state(removed.id, "closed while unloaded");
        }
        drop(removed);
        if self.tabs.is_empty() {
            self.running = false;
        } else if active {
            self.select(i.min(self.tabs.len() - 1))?;
        } else {
            if self.active > i {
                self.active -= 1;
            }
            self.dirty = true;
        }
        Ok(())
    }

    fn defer(&mut self, url: String) {
        let title = url::Url::parse(&url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();
        self.tabs.push(Tab {
            id: self.next_id,
            state: State::Lazy,
            session_url: Some(url.clone()),
            site_protected: self.sites.protects(&url),
            url,
            title,
            ..Default::default()
        });
        self.next_id += 1;
        self.dirty = true;
    }

    fn new_tab(&mut self, url: Option<String>) -> Result<()> {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            ..Default::default()
        });
        self.select(self.tabs.len() - 1)?;
        if let Some(url) = url {
            self.go(url)?;
        }
        Ok(())
    }

    fn go(&mut self, url: String) -> Result<()> {
        let tab = &mut self.tabs[self.active];
        unsafe {
            let _ = SetFocus(Some(self.hwnd));
        }
        if tab.page.is_none() && tab.session_url.as_ref() != Some(&url) {
            tab.session_url = None;
        }
        let submission = tab.page.as_ref().map_or(Ok(()), |p| p.navigate(&url));
        if let Err(e) = tab.begin(url, submission) {
            Self::report(self.hwnd, e);
        } else if let Some(p) = &tab.page {
            p.focus();
        } else if !tab.opening {
            tab.view_id = self.next_ticket;
            self.next_ticket += 1;
            if let Some(env) = &self.environment {
                match engine::open(env, self.hwnd, tab.view_id, self.private) {
                    Ok(()) => tab.opening = true,
                    Err(e) => tab.failed(e),
                }
            } else if !self.starting {
                match engine::start(self.hwnd, &self.dir) {
                    Ok(()) => self.starting = true,
                    Err(e) => tab.failed(e),
                }
            }
        }
        tab.update_site(&self.sites);
        self.refresh(true)
    }

    fn report(hwnd: HWND, e: Error) {
        if std::env::var_os("TEATAB_DIAGNOSTICS").is_some() {
            eprintln!("Navigation command failed: {e:?}");
        } else {
            unsafe {
                MessageBoxW(
                    Some(hwnd),
                    &HSTRING::from(format!("Navigation failed. {e}")),
                    w!("TeaTab"),
                    MB_ICONWARNING,
                );
            }
        }
    }

    fn current_bookmark(&self) -> Option<Bookmark> {
        let tab = &self.tabs[self.active];
        if tab.loading || tab.error.is_some() {
            return None;
        }
        // Use the committed document, never an address field draft or a
        // navigation that has not reached the host's displayed URL yet.
        let (url, title, _, _) = tab.page.as_ref()?.metadata().ok()?;
        if url != tab.url {
            return None;
        }
        Bookmark::new(&url, &title)
    }

    fn bookmark_action(&mut self, toggle: bool) -> Result<()> {
        if self.private {
            return Ok(());
        }
        let profile = self.dir.clone();
        let current = self.current_bookmark();
        let id = self.tabs[self.active].id;
        self.dirty = true;
        if toggle && let Some(item) = &current {
            let (entries, saved) = bookmarks::toggle(&profile, item, &self.bookmarks)?;
            self.bookmarks = entries;
            trace_state(
                id,
                if saved {
                    "bookmark saved"
                } else {
                    "bookmark removed"
                },
            );
            return Ok(());
        }
        self.bookmarks = bookmarks::read(&profile)?;
        let saved = current
            .as_ref()
            .and_then(|page| self.bookmarks.iter().position(|b| b.url == page.url));
        let choice = menu::bookmarks(self, current.as_ref(), saved)?;
        match choice {
            Some(BookmarkChoice::Save) => {
                // The native menu runs a nested message loop. A redirect
                // may already have replaced the document beneath it.
                if let Some(item) = current
                    && self
                        .current_bookmark()
                        .is_some_and(|live| live.url == item.url)
                {
                    self.bookmarks = bookmarks::set(&profile, &item, true)?;
                    trace_state(id, "bookmark saved");
                }
            }
            Some(BookmarkChoice::Remove(index)) => {
                self.bookmarks = bookmarks::set(&profile, &self.bookmarks[index], false)?;
                trace_state(id, "bookmark removed");
            }
            Some(BookmarkChoice::Move(folder)) => {
                if let Some(i) = saved {
                    let folder = if let Some(label) = folder {
                        Some(label)
                    } else {
                        dialogs::folder(self.hwnd)?
                    };
                    if let Some(name) = folder
                        && self
                            .current_bookmark()
                            .is_some_and(|b| b.url == self.bookmarks[i].url)
                    {
                        self.bookmarks = bookmarks::move_to(&profile, &self.bookmarks[i], &name)?;
                        trace_state(id, "bookmark moved");
                    }
                }
            }
            Some(BookmarkChoice::Import) => {
                if let Some(from) = dialogs::backup(self.hwnd, false)? {
                    self.bookmarks = bookmarks::import(&profile, &from)?;
                    trace_state(id, "bookmarks imported");
                }
            }
            Some(BookmarkChoice::Export) => {
                if let Some(to) = dialogs::backup(self.hwnd, true)? {
                    bookmarks::export(&profile, &to)?;
                    trace_state(id, "bookmarks exported");
                }
            }
            Some(BookmarkChoice::Open(index)) => {
                self.new_tab(Some(self.bookmarks[index].url.clone()))?;
            }
            None => {}
        }
        Ok(())
    }

    fn options(&mut self) -> Result<()> {
        match menu::show(self, self.policy, self.custom)? {
            None => return Ok(()),
            Some(Choice::Compare) => {
                if !self.private {
                    self.trial = self
                        .trial
                        .take()
                        .is_none()
                        .then(crate::retention::Trial::default);
                    trace_state(
                        0,
                        if self.trial.is_some() {
                            "comparison started"
                        } else {
                            "comparison erased"
                        },
                    );
                }
                return Ok(());
            }
            Some(Choice::Tab) => return self.action(Action::Protect),
            Some(Choice::Site(key)) => {
                if !self
                    .current_bookmark()
                    .is_some_and(|b| crate::sites::host(&b.url).as_ref() == Some(&key))
                {
                    return Ok(());
                }
                let mut next = self.prefs.clone();
                let mut persisted = next.site_rules().ok_or(Error::from(E_FAIL))?;
                if persisted.protects(&self.tabs[self.active].url)
                    == self.tabs[self.active].site_protected
                {
                    persisted.toggle(key.clone());
                }
                next.sites = persisted.names();
                self.persist(next)?;
                self.sites.toggle(key);
                for tab in &mut self.tabs {
                    tab.update_site(&self.sites);
                }
            }
            Some(Choice::Policy(mut policy)) => {
                let mut next = self.prefs.clone();
                next.remember(policy);
                self.persist(next)?;
                if self.policy.unload != policy.unload {
                    // A pending layout reply must not evict under a superseded rule.
                    for tab in &mut self.tabs {
                        if tab.probe.is_some_and(|probe| probe.task == Task::Inspect) {
                            tab.cancel_probe();
                        }
                    }
                }
                policy.pressure = false;
                policy.sample(self.resident, memory::physical());
                if policy.mode == Mode::Custom {
                    self.custom = policy;
                }
                self.policy = policy;
            }
        }
        self.trace_policy();
        self.dirty = true;
        Ok(())
    }

    fn trace_policy(&self) {
        if std::env::var_os("TEATAB_DIAGNOSTICS").is_some() {
            eprintln!(
                "Mode {:?} budget {:?} target {:?} resident {:?} pressure {} warm {} idle {} unload {}",
                self.policy.mode,
                self.policy.budget,
                self.policy.target,
                self.resident,
                self.policy.pressure,
                self.policy.warm_limit,
                self.policy.idle.as_secs(),
                self.policy.unload.unwrap_or_default().as_secs()
            );
        }
    }

    fn action(&mut self, cmd: Action) -> Result<()> {
        use Action::*;
        let i = self.active;
        let n = self.tabs.len();
        if matches!(
            cmd,
            Back | Forward
                | Reload
                | Stop
                | Address
                | Submit
                | Queue
                | SelectAll
                | Protect
                | ToggleBookmark
        ) {
            self.tabs[i].interacted = Some(Instant::now());
        }
        let tab = &self.tabs[i];
        match cmd {
            Tools | Private | History | Settings | Downloads | Recover => {
                if self.tools(cmd).is_err() {
                    self.notify("This action could not be completed. Check profile access, available space and whether another window changed the settings.");
                }
            }
            New => self.new_tab(None)?,
            Close(j) => self.close(j)?,
            CloseActive => self.close(i)?,
            Select(j) => self.user_select(if j == usize::MAX { n - 1 } else { j })?,
            Next => self.user_select((i + 1) % n)?,
            Prev => self.user_select((i + n - 1) % n)?,
            Address | SelectAll => self.address(),
            Bookmarks | ToggleBookmark => {
                if self.bookmark_action(cmd == ToggleBookmark).is_err() {
                    if std::env::var_os("TEATAB_DIAGNOSTICS").is_some() {
                        trace_state(self.tabs[self.active].id, "bookmark unavailable");
                    } else {
                        unsafe {
                            MessageBoxW(
                                Some(self.hwnd),
                                w!(
                                    "TeaTab could not read or update your bookmarks. Check the profile folder, available space and file format."
                                ),
                                w!("Bookmarks"),
                                MB_ICONWARNING,
                            );
                        }
                    }
                }
            }
            TaskManager => {
                if let Err(error) = self.open_monitor() {
                    Self::report(self.hwnd, error);
                }
            }
            Options => {
                if let Err(error) = self.options() {
                    Self::report(self.hwnd, error);
                }
            }
            Protect => {
                self.tabs[i].toggle_protection();
                self.dirty = true;
            }
            Escape => {
                self.set_url()?;
                if let Some(p) = &tab.page {
                    p.focus();
                }
            }
            Submit | Queue => {
                let mut buf = vec![0u16; 32769];
                let n = unsafe { GetWindowTextW(self.edit, &mut buf) } as usize;
                if let Some(url) = navigation::resolve(&String::from_utf16_lossy(&buf[..n])) {
                    if cmd == Queue {
                        self.defer(url);
                        self.action(Escape)?;
                    } else {
                        self.go(url)?;
                    }
                } else {
                    self.address();
                }
            }
            Back | Forward | Reload | Stop => {
                if let Some(p) = &tab.page {
                    let result = unsafe {
                        match cmd {
                            Back if tab.back => p.web.GoBack(),
                            Forward if tab.forward => p.web.GoForward(),
                            Reload => p.web.Reload(),
                            Stop => p.web.Stop(),
                            _ => return Ok(()),
                        }
                    };
                    if let Err(error) = result {
                        Self::report(self.hwnd, error);
                    } else if unsafe { GetFocus() } == self.edit {
                        // Only an accepted command ends the edit. Queued source
                        // changes can then update the address after navigation.
                        unsafe {
                            let _ = SetFocus(Some(self.hwnd));
                        }
                        p.focus();
                    }
                } else if cmd == Reload && tab.error.is_some() {
                    self.go(tab.url.clone())?;
                }
            }
        }
        Ok(())
    }

    fn suspend_oldest(&mut self) {
        if self.management.busy() {
            return;
        }
        let now = Instant::now();
        let candidates = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, tab)| *i != self.active && tab.page.is_some() && tab.eligible(now))
            .map(|(i, tab)| (i, tab.state));
        let Some(index) = self.policy.candidate(candidates, now) else {
            return;
        };
        self.request_suspend(index, now);
    }

    fn request_suspend(&mut self, index: usize, now: Instant) -> Option<u64> {
        if index == self.active {
            return None;
        }
        let tab = &mut self.tabs[index];
        let page = tab.page.as_ref()?;
        let State::Warm(since) = tab.state else {
            return None;
        };
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        if matches!(
            page.suspend(self.hwnd, tab.view_id, ticket, &tab.url),
            Ok(true)
        ) {
            tab.suspended_since = Some(since);
            tab.state = State::Suspending(ticket);
            Some(ticket)
        } else {
            tab.retry_after = Some(now + Duration::from_secs(60));
            None
        }
    }

    fn finish_suspend(&mut self, id: u64, ticket: u64, ok: bool) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.view_id == id) else {
            return;
        };
        let Some(page) = &tab.page else {
            return;
        };
        let now = Instant::now();
        let status = page.suspended();
        let asleep = ok && matches!(status, Ok(true));
        let awake = matches!(status, Ok(false));
        if tab.state.finish(ticket, asleep, now) {
            if asleep {
                trace_state(tab.id, "suspended");
            } else {
                if !awake {
                    tab.wake_hidden();
                }
                tab.retry_after = Some(now + Duration::from_secs(60));
            }
            self.dirty = true;
        } else if !awake && matches!(tab.state, State::Active | State::Warm(_) | State::Waking(_)) {
            // Selection, protection or navigation won the race with TrySuspend.
            if tab.state == State::Active {
                let _ = page.resume();
            } else {
                tab.wake_hidden();
            }
        }
    }

    fn start_probe(&mut self, index: usize, task: Task) {
        let tab = &mut self.tabs[index];
        let Some(page) = &tab.page else {
            return;
        };
        let probe = Probe {
            ticket: self.next_ticket,
            started: Instant::now(),
            task,
        };
        self.next_ticket += 1;
        tab.probe = Some(probe);
        if probe
            .issue(
                &page.web,
                self.hwnd,
                tab.view_id,
                if task == Task::Inspect {
                    Step::Enable
                } else {
                    Step::Root
                },
            )
            .is_err()
        {
            tab.probe = None;
            trace_state(tab.id, "layout unavailable");
        }
    }

    fn unload_oldest(&mut self) {
        let now = Instant::now();
        for tab in &mut self.tabs {
            if matches!(tab.state, State::Waking(after) if now >= after) {
                tab.wake_hidden();
            }
            if tab.probe.is_some_and(|probe| probe.expired(now)) {
                tab.cancel_probe();
                trace_state(tab.id, "layout timeout");
            }
        }
        if self.management.busy() || !self.policy.unloading_enabled() {
            return;
        }
        let index = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, t)| {
                *i != self.active
                    && t.probe.is_none()
                    && t.suspended_since
                        .and_then(|since| self.policy.deadline(since))
                        .is_some_and(|due| due <= now)
                    && t.discardable(now)
            })
            .min_by_key(|(_, t)| t.suspended_since)
            .map(|(i, _)| i);
        let Some(index) = index else {
            return;
        };
        self.inspect_for_release(index);
    }

    fn inspect_for_release(&mut self, index: usize) -> Option<u64> {
        let tab = &mut self.tabs[index];
        if index == self.active || !tab.discardable(Instant::now()) || tab.probe.is_some() {
            return None;
        }
        // At most one automatic inspection per suspension. Unknown or busy means keep.
        tab.suspended_since = None;
        if tab.page.as_ref().is_some_and(|p| p.can_unload(&tab.url)) {
            self.start_probe(index, Task::Inspect);
            self.tabs[index].probe.map(|p| p.ticket)
        } else {
            trace_state(tab.id, "kept by activity guard");
            None
        }
    }

    fn finish_probe(&mut self, view: u64, ticket: u64, step: Step) {
        let now = Instant::now();
        let Some(index) = self.tabs.iter().position(|t| t.view_id == view) else {
            return;
        };
        let tab = &mut self.tabs[index];
        let Some(probe) = tab.current_probe(view, ticket, now) else {
            if matches!(step, Step::Search | Step::Disable(_))
                && let Some(page) = &tab.page
            {
                Probe::stop_search(&page.web);
            }
            return;
        };
        if probe.task == Task::Inspect && (index == self.active || !tab.discardable(now)) {
            tab.cancel_probe();
            return;
        }
        tab.probe = None;
        let Some(page) = &mut tab.page else {
            return;
        };
        match step {
            Step::Blocked => trace_state(tab.id, "layout refused"),
            Step::Complete(position) => match probe.task {
                Task::Inspect => {
                    if page.close_for_unload(&tab.url) {
                        tab.release(position);
                        trace_state(tab.id, "unloaded");
                        self.dirty = true;
                    } else {
                        trace_state(tab.id, "kept after recheck");
                    }
                }
                Task::Scroll(saved) => {
                    if position == saved {
                        trace_state(tab.id, "scroll restored");
                    }
                }
            },
            next => {
                if probe.issue(&page.web, self.hwnd, view, next).is_ok() {
                    tab.probe = Some(probe);
                } else {
                    if probe.task == Task::Inspect {
                        Probe::stop_search(&page.web);
                    }
                    trace_state(tab.id, "layout unavailable");
                }
            }
        }
    }

    fn handle(&mut self, evt: Event) -> Result<()> {
        let refresh = matches!(
            evt,
            Event::Manage(..)
                | Event::ManagerSelection
                | Event::Created(..)
                | Event::Suspended(..)
                | Event::Inspection(..)
                | Event::Action(_)
                | Event::Click(..)
                | Event::Failed(..)
                | Event::Loading(..)
                | Event::Loaded(..)
                | Event::Open(_)
        );
        match evt {
            Event::Cleared(passwords, ok) => {
                if ok {
                    trace_state(
                        0,
                        if passwords {
                            "saved passwords cleared"
                        } else {
                            "runtime history cleared"
                        },
                    );
                    if std::env::var_os("TEATAB_DIAGNOSTICS").is_none() {
                        unsafe {
                            MessageBoxW(
                                Some(self.hwnd),
                                w!("The selected WebView2 data was cleared."),
                                w!("TeaTab"),
                                MB_ICONINFORMATION,
                            );
                        }
                    }
                } else {
                    self.notify("WebView2 could not clear the selected data.");
                }
            }
            Event::Download(op) => {
                if self.transfers.len() >= 64 {
                    self.transfers.retain(downloads::ongoing);
                }
                self.transfers.push(op);
                trace_state(0, "download started");
            }
            Event::Failed(id, browser) => {
                if self.tabs.iter().any(|t| t.view_id == id) {
                    for t in &mut self.tabs {
                        if t.view_id == id || (browser && t.view_id != 0) {
                            t.unavailable("Page stopped. Reload to try again.".into());
                            trace_state(t.id, "engine interrupted");
                        }
                    }
                    if browser {
                        self.environment = None;
                    }
                    self.refresh(false)?;
                }
            }
            Event::Environment(env) => {
                // The runtime may start while saved rules compile. Wait only
                // for the local snapshot, never for a download or refresh.
                if self.lists.restoring {
                    self.lists.poll(&self.dir, &self.blocker);
                    if self.lists.restoring && env.is_ok() {
                        self.waiting_environment = env.ok();
                        return Ok(());
                    }
                }
                self.starting = false;
                for t in &mut self.tabs {
                    if t.state == State::Lazy || !t.loading || t.page.is_some() || t.opening {
                        continue;
                    }
                    match &env {
                        Ok(env) => match engine::open(env, self.hwnd, t.view_id, self.private) {
                            Ok(()) => t.opening = true,
                            Err(e) => t.failed(e),
                        },
                        Err(e) => t.failed(e.clone()),
                    }
                }
                self.environment = env.ok();
                self.refresh(false)?;
            }
            Event::Created(id, result) => {
                let Some(index) = self.tabs.iter().position(|t| t.view_id == id && t.opening)
                else {
                    if let Ok(controller) = result {
                        unsafe {
                            let _ = controller.Close();
                        }
                    }
                    return Ok(());
                };
                let t = &mut self.tabs[index];
                let configured = result.and_then(|controller| {
                    let passwords =
                        !self.private && Preferences::load(&self.dir).is_ok_and(|p| p.passwords);
                    let page = Page::new(
                        controller,
                        self.hwnd,
                        id,
                        self.private,
                        passwords,
                        self.grants.clone(),
                        self.blocker.clone(),
                    )?;
                    if self.private {
                        trace_state(t.id, "private verified");
                    }
                    if passwords {
                        trace_state(t.id, "password prompts enabled");
                    }
                    page.show(self.layout.page(), index == self.active)?;
                    page.navigate(&t.url)?;
                    if index == self.active
                        && unsafe { GetActiveWindow() == self.hwnd && GetFocus() != self.edit }
                    {
                        page.focus();
                    }
                    Ok(page)
                });
                t.attach(configured);
                self.refresh(false)?;
            }
            Event::Suspended(id, ticket, ok) => self.finish_suspend(id, ticket, ok),
            Event::Style(view, nav, step) => {
                if self.blocker.styling()
                    && let Some(tab) = self
                        .tabs
                        .iter()
                        .find(|t| t.view_id == view && t.style_id == Some(nav) && !t.loading)
                    && let Some(page) = &tab.page
                {
                    let css = if matches!(step, crate::cosmetic::Step::Apply(_)) {
                        self.blocker.cosmetic_css(&tab.url)
                    } else {
                        None
                    };
                    let _ = crate::cosmetic::issue(
                        &page.web, self.hwnd, view, nav, &tab.url, css, step,
                    );
                }
            }
            Event::Inspection(view, ticket, step) => self.finish_probe(view, ticket, step),
            Event::Loading(view, _) | Event::Loaded(view, _, _) | Event::Refresh(view) => {
                if let Some(index) = self
                    .tabs
                    .iter()
                    .position(|t| t.view_id == view && t.page.is_some())
                {
                    let t = &mut self.tabs[index];
                    let mut restoring = false;
                    let mut completed = false;
                    match evt {
                        Event::Loading(_, nav) => {
                            if let Some(m) = &mut self.monitor {
                                m.invalidate();
                            }
                            t.progress(nav, true)
                        }
                        Event::Loaded(_, nav, ok) if t.navigation_id == Some(nav) => {
                            t.progress(nav, false);
                            completed = ok;
                            t.style_id = ok.then_some(nav);
                            trace_state(
                                t.id,
                                if ok {
                                    "document ready"
                                } else {
                                    "document unconfirmed"
                                },
                            );
                            if t.restore.is_some() {
                                if ok {
                                    restoring = true;
                                } else {
                                    t.restore_failed();
                                }
                            }
                        }
                        _ => {}
                    }
                    if let Some((url, title, back, forward)) =
                        t.page.as_ref().and_then(|p| p.metadata().ok())
                    {
                        if t.url != url {
                            t.source(url);
                            t.update_site(&self.sites);
                        }
                        t.title = title;
                        t.back = back;
                        t.forward = forward;
                        if restoring
                            && let Some((saved, position)) = t.restore.take()
                            && saved == t.url
                        {
                            trace_state(t.id, "restored");
                            if position != Position::default() {
                                self.start_probe(index, Task::Scroll(position));
                            }
                        }
                    } else if restoring {
                        t.restore_failed();
                    }
                    if completed {
                        let tab = &self.tabs[index];
                        if !self.private
                            && self.blocker.styling()
                            && let Some(nav) = tab.style_id
                        {
                            enqueue(
                                self.hwnd,
                                Event::Style(view, nav, crate::cosmetic::Step::Frame),
                            );
                        }
                        self.remember_visit(index);
                    }
                    self.refresh(false)?;
                }
            }
            Event::Open(url) => self.new_tab(Some(url))?,
            Event::Action(cmd) => self.action(cmd)?,
            Event::Click(x, y, middle) => {
                if let Some(cmd) = self.layout.hit(self, x, y) {
                    match (middle, cmd) {
                        (true, Action::Select(i) | Action::Close(i)) => self.close(i)?,
                        (false, cmd) => self.action(cmd)?,
                        _ => {}
                    }
                }
            }
            Event::Hover(x, y) => {
                let over = self.layout.hit(self, x, y);
                if self.hover != over {
                    self.hover = over;
                    self.dirty = true;
                }
            }
            Event::Paint => self.dirty = true,
            Event::Resize => self.resize()?,
            Event::Move => {
                if let Some(p) = &self.tabs[self.active].page {
                    unsafe {
                        let _ = p.controller.NotifyParentWindowPositionChanged();
                    }
                }
            }
            Event::Foreground(on, at) => self.foreground_since = on.then_some(at),
            Event::Manage(cmd, id, revision) => self.manage(cmd, id, revision)?,
            Event::ManagerSelection => (),
            Event::RendererInfo(ticket, infos) => self.receive_renderers(ticket, infos),
            Event::CloseMonitor => {
                self.stop_management();
                self.cancel_monitor();
            }
            Event::MonitorDeactivated => self.discard_monitor_draft(),
            Event::SwitchFromMonitor(id) => {
                if self.monitor.is_some()
                    && let Some(index) = self.tabs.iter().position(|t| t.id == id)
                {
                    self.stop_management();
                    self.monitor = None;
                    unsafe {
                        let _ = SetForegroundWindow(self.hwnd);
                    }
                    self.user_select(index)?;
                }
            }
            Event::Memory => {
                self.sample_interaction();
                if !self.private {
                    self.report_update()?;
                    self.lists.poll(&self.dir, &self.blocker);
                    if !self.lists.restoring
                        && let Some(env) = self.waiting_environment.take()
                    {
                        enqueue(self.hwnd, Event::Environment(Ok(env)));
                    }
                }
                let sample = memory::measure(self.monitor.is_some());
                let (reading, resident) = memory::reading(sample.as_ref());
                let changed = (self.policy.target, self.policy.pressure);
                self.management.savings.sample(
                    resident,
                    sample.as_ref().map_or_else(Instant::now, |s| s.at),
                );
                self.resident = resident;
                self.policy.sample(resident, memory::physical());
                if changed != (self.policy.target, self.policy.pressure) {
                    self.trace_policy();
                }
                self.unload_oldest();
                self.suspend_oldest();
                self.advance_management();
                self.update_monitor(sample);
                if self.reading != reading {
                    self.reading = reading;
                    self.dirty = true;
                }
            }
            Event::Blur => {
                if unsafe { GetFocus() } != self.edit {
                    self.set_url()?;
                }
            }
            Event::Quit => {
                if self.can_exit() {
                    self.running = false;
                }
            }
        }
        if self.running && refresh {
            self.advance_management();
            self.refresh_monitor_rows();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle_tab(now: Instant) -> Tab {
        Tab {
            id: 7,
            view_id: 12,
            state: State::Suspended,
            url: "https://example.org/article".into(),
            title: "Article".into(),
            probe: Some(Probe {
                ticket: 18,
                started: now,
                task: Task::Inspect,
            }),
            ..Default::default()
        }
    }

    #[test]
    fn close_requires_the_same_hidden_generation_and_ticket() {
        let now = Instant::now();
        let mut tab = idle_tab(now);
        assert!(tab.discardable(now));
        assert!(tab.current_probe(12, 18, now).is_some());
        assert!(tab.current_probe(13, 18, now).is_none());
        assert!(tab.current_probe(12, 19, now).is_none());
        assert!(
            tab.current_probe(12, 18, now + Duration::from_secs(10))
                .is_none()
        );
        tab.activate();
        assert!(!tab.discardable(now));
        assert!(tab.current_probe(12, 18, now).is_none());
        let mut tab = idle_tab(now);
        tab.progress(1, true);
        assert!(!tab.discardable(now));
        assert!(tab.current_probe(12, 18, now).is_none());
    }

    #[test]
    fn protection_cancels_queued_eviction_and_survives_switches_but_follows_the_host() {
        let now = Instant::now();
        let sites = Sites::launch(&["--protect-site=example.org".into()]).unwrap();
        let mut tab = idle_tab(now);
        tab.suspended_since = Some(now);
        tab.update_site(&sites);
        assert!(!tab.discardable(now));
        assert!(!tab.eligible(now));
        assert!(tab.suspended_since.is_none());
        assert!(tab.current_probe(12, 18, now).is_none());
        tab.activate();
        tab.state.hide(now);
        assert!(!tab.eligible(now));
        tab.source("https://another.example/".into());
        tab.update_site(&sites);
        assert!(tab.eligible(now));
        tab.state = State::Suspending(22);
        tab.source("https://example.org/".into());
        tab.update_site(&sites);
        assert!(!tab.state.finish(22, true, now));
        assert!(!tab.eligible(now));
        tab.state = State::Suspended;
        assert!(!tab.discardable(now));
    }

    #[test]
    fn site_exceptions_do_not_create_a_view_or_remove_manual_protection() {
        let mut tab = Tab {
            state: State::Lazy,
            url: "https://example.org/".into(),
            ..Default::default()
        };
        let sites = Sites::launch(&["--protect-site=example.org".into()]).unwrap();
        tab.update_site(&sites);
        assert!(tab.site_protected && tab.page.is_none() && tab.state == State::Lazy);
        tab.protected = true;
        tab.state = State::Unloaded(Position::default());
        tab.update_site(&Sites::default());
        assert!(tab.protected && !tab.site_protected && matches!(tab.state, State::Unloaded(_)));
    }

    #[test]
    fn same_document_navigation_cancels_pending_scroll() {
        let now = Instant::now();
        let mut tab = idle_tab(now);
        tab.probe.as_mut().unwrap().task = Task::Scroll(Position { x: 0, y: 735 });
        tab.source("https://example.org/other".into());
        assert!(tab.current_probe(12, 18, now).is_none());
    }

    #[test]
    fn history_or_protection_prevents_automatic_discard() {
        let now = Instant::now();
        let mut tab = idle_tab(now);
        tab.protected = true;
        assert!(!tab.discardable(now));
        tab.protected = false;
        tab.back = true;
        assert!(!tab.discardable(now));
        tab.back = false;
        tab.forward = true;
        assert!(!tab.discardable(now));
        tab.forward = false;
        tab.url = "about:blank".into();
        assert!(!tab.discardable(now));
    }

    #[test]
    fn restore_keeps_the_original_target_on_failure_and_observes_cooldown() {
        let now = Instant::now();
        let mut tab = idle_tab(now);
        let position = Position { x: 12, y: 710 };
        let saved = tab.url.clone();
        tab.release(position);
        assert_eq!(tab.id, 7);
        assert_eq!(tab.title, "Article");
        assert_eq!(tab.view_id, 0);
        assert!(tab.current_probe(12, 18, now).is_none());
        assert_eq!(tab.activate(), State::Unloaded(position));
        assert_eq!(tab.restore, Some((saved.clone(), position)));
        tab.source("about:blank".to_owned());
        tab.restore_failed();
        assert_eq!(tab.url, saved);
        assert_eq!(
            tab.error.as_deref(),
            Some("Could not restore this page. Reload to try again.")
        );
        tab.begin(saved.clone(), Ok(())).unwrap();
        assert!(tab.restoring());
        tab.begin("https://example.net/".into(), Ok(())).unwrap();
        assert!(!tab.restoring());
        tab.loading = false;
        tab.state = State::Suspended;
        assert!(!tab.discardable(now));
        assert!(tab.discardable(tab.cooldown.unwrap()));
    }

    #[test]
    fn suspension_respects_activity_protection_and_retry_delay() {
        let now = Instant::now();
        let mut tab = Tab::default();
        assert!(!tab.eligible(now));
        tab.state.hide(now);
        assert!(tab.eligible(now));
        tab.protected = true;
        assert!(!tab.eligible(now));
        tab.protected = false;
        tab.progress(1, true);
        assert!(!tab.eligible(now));
        tab.progress(1, false);
        let retry = now + Duration::from_secs(60);
        tab.retry_after = Some(retry);
        assert!(!tab.eligible(now));
        assert!(tab.eligible(retry));
    }

    #[test]
    fn multiple_timer_messages_during_a_native_menu_count_as_one_tick() {
        EVENTS.with_borrow_mut(|q| q.clear());
        for _ in 0..4 {
            unsafe {
                window_proc(HWND::default(), WM_TIMER, WPARAM(1), LPARAM(0));
            }
        }
        EVENTS.with_borrow_mut(|q| {
            assert_eq!(q.iter().filter(|e| matches!(e, Event::Memory)).count(), 1);
            q.clear();
        });
    }

    #[test]
    fn only_shift_escape_opens_the_task_manager() {
        assert_eq!(
            key_action(false, false, true, 27),
            Some(Action::TaskManager)
        );
        assert_eq!(key_action(false, false, false, 27), None);
        assert_eq!(key_action(true, false, true, 27), None);
        assert_eq!(key_action(false, true, true, 27), None);
    }

    #[test]
    fn holding_a_key_cannot_toggle_protection_or_queue_twice() {
        for action in [
            Action::Protect,
            Action::Queue,
            Action::Options,
            Action::TaskManager,
            Action::Bookmarks,
            Action::ToggleBookmark,
        ] {
            assert!(action.accepts_key(1));
            assert!(!action.accepts_key((1 << 30) | 1));
        }
    }

    #[test]
    fn late_completions_do_not_hide_stop() {
        let mut t = Tab::default();
        t.progress(41, true);
        t.progress(42, true);
        t.progress(41, false);
        assert!(t.loading);
        t.progress(42, false);
        assert!(!t.loading);
    }

    #[test]
    fn same_address_needs_fresh_evidence_after_navigation() {
        let mut t = Tab {
            url: "https://a.test/".into(),
            session_url: Some("https://a.test/".into()),
            ..Default::default()
        };
        t.progress(7, true);
        t.progress(6, false);
        assert!(t.session_url.is_some());
        t.progress(7, false);
        assert!(t.session_url.is_none());
    }
    #[test]
    fn changing_source_drops_the_preceding_session_address() {
        let mut t = Tab {
            url: "https://a.test/?temporary=x".into(),
            session_url: Some("https://a.test/?temporary=x".into()),
            ..Default::default()
        };
        t.source("https://a.test/".into());
        assert!(t.session_url.is_none());
    }
    #[test]
    fn blank_source_replaces_the_previous_origin() {
        let mut t = Tab {
            url: "https://example.org/".into(),
            ..Default::default()
        };
        t.source("about:blank".into());
        assert_eq!(t.url, "about:blank");
    }

    #[test]
    fn navigation_while_awaiting_a_controller_keeps_the_latest_target() {
        let mut tab = Tab::default();
        tab.begin("https://example.org/".into(), Ok(())).unwrap();
        tab.begin("https://example.net/".into(), Ok(())).unwrap();
        assert_eq!(tab.url, "https://example.net/");
        assert!(tab.loading);
        assert_eq!(tab.navigation_id, None);
    }

    #[test]
    fn rejected_navigation_preserves_address_without_querying_the_failed_controller() {
        let mut tab = Tab {
            url: "https://example.org/".into(),
            ..Default::default()
        };
        tab.progress(7, true);
        assert!(
            tab.begin("https://other.example/".into(), Err(Error::from(E_FAIL)))
                .is_err()
        );
        assert_eq!(tab.url, "https://example.org/");
        assert!(tab.loading);
        assert_eq!(tab.navigation_id, Some(7));
    }

    #[test]
    fn failed_controller_does_not_close_its_neighbor() {
        let mut tabs = [
            Tab {
                url: "https://example.org/".into(),
                ..Default::default()
            },
            Tab {
                url: "https://example.net/".into(),
                loading: true,
                ..Default::default()
            },
        ];
        tabs[1].attach(Err(Error::from(E_FAIL)));
        assert!(tabs[1].error.is_some());
        assert_eq!(tabs[1].url, "https://example.net/");
        assert!(!tabs[1].loading);
        assert!(tabs[0].error.is_none());
        assert_eq!(tabs[0].url, "https://example.org/");
    }
}
