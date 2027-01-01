//! COM callbacks run on the UI apartment. Post work back to the event loop so
//! that closing or switching a tab never re-enters WebView2 inside a callback.
use crate::{
    activity::Activity,
    app::{Event, enqueue, shortcut},
    navigation,
};
use std::{path::PathBuf, rc::Rc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::Foundation::{E_FAIL, HWND, RECT},
    core::{BOOL, Error, HSTRING, Interface, PCWSTR, PWSTR, Result},
};

pub type Environment = ICoreWebView2Environment;
pub type Controller = ICoreWebView2Controller;

pub fn profile() -> Result<PathBuf> {
    std::env::var_os("TEATAB_PROFILE_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(|p| PathBuf::from(p).join("TeaTab").join("Profile"))
        })
        .ok_or_else(|| Error::new(E_FAIL, "Missing LocalAppData"))
}

pub fn start(hwnd: HWND) -> Result<()> {
    let profile = profile()?;
    std::fs::create_dir_all(&profile)?;
    let callback =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |status, env| {
            enqueue(
                hwnd,
                Event::Environment(status.and_then(|_| env.ok_or_else(|| Error::from(E_FAIL)))),
            );
            Ok(())
        }));
    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(profile.as_os_str()),
            None,
            &callback,
        )
    }
}

pub fn open(env: &Environment, hwnd: HWND, id: u64) -> Result<()> {
    let callback = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |status, controller| {
            enqueue(
                hwnd,
                Event::Created(
                    id,
                    status.and_then(|_| controller.ok_or_else(|| Error::from(E_FAIL))),
                ),
            );
            Ok(())
        },
    ));
    unsafe { env.CreateCoreWebView2Controller(hwnd, &callback) }
}

pub struct Page {
    pub controller: Controller,
    pub web: ICoreWebView2,
    activity: Rc<Activity>,
    closed: bool,
}

impl Drop for Page {
    fn drop(&mut self) {
        // Close releases all controller event handlers as well as the view.
        if !self.closed {
            unsafe {
                let _ = self.controller.Close();
            }
        }
    }
}

impl Page {
    pub fn new(controller: Controller, hwnd: HWND, id: u64) -> Result<Self> {
        unsafe {
            let web = controller.CoreWebView2()?;
            let page = Self {
                controller,
                web,
                activity: Rc::default(),
                closed: false,
            };
            page.controller.SetIsVisible(false)?;
            let web = &page.web;
            let settings = web.Settings()?;
            settings.SetIsWebMessageEnabled(false)?;
            settings.SetAreHostObjectsAllowed(false)?;
            let form = settings.cast::<ICoreWebView2Settings4>()?;
            form.SetIsPasswordAutosaveEnabled(false)?;
            form.SetIsGeneralAutofillEnabled(false)?;
            let rep = settings.cast::<ICoreWebView2Settings8>()?;
            rep.SetIsReputationCheckingRequired(true)?;
            let mut required = BOOL::default();
            rep.IsReputationCheckingRequired(&mut required)?;
            if !required.as_bool() {
                return Err(Error::new(
                    E_FAIL,
                    "WebView2 reputation checking unavailable",
                ));
            }
            // Web content gets no bridge, startup script or native protocol access.
            // A mode change can enable unloading later. Observe the original
            // request from the start, even in Performance mode.
            if page.activity.install(web).is_err() {
                page.activity.block();
            }
            let mut token = 0;
            web.cast::<ICoreWebView2_18>()?
                .add_LaunchingExternalUriScheme(
                    &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, a| {
                        if let Some(a) = a {
                            a.SetCancel(true)?;
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
            let guard = page.activity.clone();
            web.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_, a| {
                    guard.block();
                    if let Some(a) = a {
                        a.cast::<ICoreWebView2PermissionRequestedEventArgs3>()?
                            .SetSavesInProfile(false)?;
                        a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let guard = page.activity.clone();
            web.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, a| {
                    guard.starting();
                    if let Some(a) = a {
                        let mut p = PWSTR::null();
                        a.Uri(&mut p)?;
                        let uri = take_pwstr(p);
                        if !navigation::allowed(&uri) && uri != "about:blank" {
                            a.SetCancel(true)?;
                        } else {
                            let mut nav = 0;
                            a.NavigationId(&mut nav)?;
                            enqueue(hwnd, Event::Loading(id, nav));
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let guard = page.activity.clone();
            web.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        let mut nav = 0;
                        a.NavigationId(&mut nav)?;
                        let mut success = BOOL::default();
                        let ok = a.IsSuccess(&mut success).is_ok() && success.as_bool();
                        let mut code = 0;
                        let status = a
                            .cast::<ICoreWebView2NavigationCompletedEventArgs2>()
                            .and_then(|args| args.HttpStatusCode(&mut code));
                        let document_ok = ok && status.is_ok() && code == 200;
                        guard.completed(document_ok);
                        enqueue(hwnd, Event::Loaded(id, nav, document_ok));
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            web.add_DocumentTitleChanged(
                &DocumentTitleChangedEventHandler::create(Box::new(move |_, _| {
                    enqueue(hwnd, Event::Refresh(id));
                    Ok(())
                })),
                &mut token,
            )?;
            let guard = page.activity.clone();
            web.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |_, args| {
                    let mut new_document = BOOL::default();
                    if args.is_none_or(|a| a.IsNewDocument(&mut new_document).is_err())
                        || !new_document.as_bool()
                    {
                        guard.block();
                    }
                    enqueue(hwnd, Event::Refresh(id));
                    Ok(())
                })),
                &mut token,
            )?;
            web.add_HistoryChanged(
                &HistoryChangedEventHandler::create(Box::new(move |_, _| {
                    enqueue(hwnd, Event::Refresh(id));
                    Ok(())
                })),
                &mut token,
            )?;
            web.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        a.SetHandled(true)?;
                        let mut user = BOOL::default();
                        a.IsUserInitiated(&mut user)?;
                        if user.as_bool() {
                            let mut p = PWSTR::null();
                            a.Uri(&mut p)?;
                            let uri = take_pwstr(p);
                            if navigation::allowed(&uri) {
                                enqueue(hwnd, Event::Open(uri));
                            }
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            page.controller.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                        let mut vk = 0;
                        a.KeyEventKind(&mut kind)?;
                        a.VirtualKey(&mut vk)?;
                        if matches!(
                            kind,
                            COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                                | COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                        ) && let Some(cmd) = shortcut(vk)
                        {
                            a.SetHandled(true)?;
                            let mut flags = 0;
                            a.KeyEventLParam(&mut flags)?;
                            if cmd.accepts_key(flags) {
                                enqueue(hwnd, Event::Action(cmd));
                            }
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            Ok(page)
        }
    }

    pub fn show(&self, rect: RECT, visible: bool) -> Result<()> {
        unsafe {
            if visible {
                self.controller.SetBounds(rect)?;
            }
            self.controller.SetIsVisible(visible)
        }
    }

    pub fn focus(&self) {
        unsafe {
            let _ = self
                .controller
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }

    pub fn navigate(&self, url: &str) -> Result<()> {
        unsafe { self.web.Navigate(&HSTRING::from(url)) }
    }

    pub fn suspend(&self, hwnd: HWND, id: u64, ticket: u64, expected: &str) -> Result<bool> {
        // Do not suspend over an unseen redirect to a protected host.
        if self.metadata()?.0 != expected {
            return Ok(false);
        }
        unsafe {
            let mut visible = BOOL::default();
            self.controller.IsVisible(&mut visible)?;
            let mut audio = BOOL::default();
            let media = self.web.cast::<ICoreWebView2_8>()?;
            media.IsDocumentPlayingAudio(&mut audio)?;
            if visible.as_bool() || audio.as_bool() {
                return Ok(false);
            }
            let callback = TrySuspendCompletedHandler::create(Box::new(move |status, ok| {
                let confirmed = status.is_ok() && ok;
                enqueue(hwnd, Event::Suspended(id, ticket, confirmed));
                Ok(())
            }));
            self.web.cast::<ICoreWebView2_3>()?.TrySuspend(&callback)?;
            Ok(true)
        }
    }

    pub fn can_unload(&self, expected: &str) -> bool {
        if self.closed || !self.activity.eligible() || !navigation::allowed(expected) {
            return false;
        }
        let safe = || -> Result<bool> {
            let (url, _, back, forward) = self.metadata()?;
            let mut visible = BOOL::default();
            let mut audio = BOOL::default();
            unsafe {
                self.controller.IsVisible(&mut visible)?;
                self.web
                    .cast::<ICoreWebView2_8>()?
                    .IsDocumentPlayingAudio(&mut audio)?;
            }
            Ok(url == expected
                && !back
                && !forward
                && !visible.as_bool()
                && !audio.as_bool()
                && self.suspended()?
                && self.activity.eligible())
        };
        safe().unwrap_or(false)
    }

    pub fn close_for_unload(&mut self, expected: &str) -> bool {
        if !self.can_unload(expected) {
            return false;
        }
        self.closed = unsafe { self.controller.Close() }.is_ok();
        self.closed
    }

    pub fn suspended(&self) -> Result<bool> {
        unsafe {
            let mut suspended = BOOL::default();
            self.web
                .cast::<ICoreWebView2_3>()?
                .IsSuspended(&mut suspended)?;
            Ok(suspended.as_bool())
        }
    }

    pub fn resume(&self) -> Result<()> {
        unsafe { self.web.cast::<ICoreWebView2_3>()?.Resume() }
    }

    pub fn metadata(&self) -> Result<(String, String, bool, bool)> {
        unsafe {
            let mut p = PWSTR::null();
            self.web.Source(&mut p)?;
            let url = take_pwstr(p);
            let mut p = PWSTR::null();
            self.web.DocumentTitle(&mut p)?;
            let title = take_pwstr(p)
                .chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect();
            let (mut back, mut forward) = (BOOL::default(), BOOL::default());
            self.web.CanGoBack(&mut back)?;
            self.web.CanGoForward(&mut forward)?;
            Ok((url, title, back.as_bool(), forward.as_bool()))
        }
    }
}
