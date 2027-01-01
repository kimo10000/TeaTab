//! Optional list retrieval. Use the Windows TLS stack without a WebView,
//! credentials, cookies, redirects, arbitrary hosts or user-supplied URLs.
use crate::{
    app::trace_state,
    blocking::Blocker,
    lists::{self, Edit, Loaded, Source, Status},
};
use std::{
    ffi::c_void,
    io,
    path::Path,
    ptr::null_mut,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::Networking::WinHttp::*,
    core::{Error, PCWSTR, Result, w},
};

struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Self(raw))
        }
    }
    fn number(&self, field: u32) -> Result<u32> {
        let mut n = 0u32;
        let mut length = 4u32;
        unsafe {
            WinHttpQueryHeaders(
                self.0,
                field | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&raw mut n).cast()),
                &mut length,
                null_mut(),
            )?;
        }
        Ok(n)
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

fn download(source: Source) -> io::Result<String> {
    let path = match source {
        Source::EasyList => w!("/easylist/easylist.txt"),
        Source::EasyPrivacy => w!("/easylist/easyprivacy.txt"),
        Source::Custom => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let started = Instant::now();
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("TeaTab filter lists/1"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))
        .map_err(io::Error::other)?;
        WinHttpSetTimeouts(session.0, 5000, 8000, 8000, 10000).map_err(io::Error::other)?;
        let host = Handle::new(WinHttpConnect(session.0, w!("easylist.to"), 443, 0))
            .map_err(io::Error::other)?;
        let request = Handle::new(WinHttpOpenRequest(
            host.0,
            w!("GET"),
            path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))
        .map_err(io::Error::other)?;
        let disable =
            WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS;
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_DISABLE_FEATURE,
            Some(&disable.to_ne_bytes()),
        )
        .map_err(io::Error::other)?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(io::Error::other)?;
        WinHttpReceiveResponse(request.0, null_mut()).map_err(io::Error::other)?;
        if request
            .number(WINHTTP_QUERY_STATUS_CODE)
            .map_err(io::Error::other)?
            != 200
        {
            return Err(invalid());
        }
        let length = request
            .number(WINHTTP_QUERY_CONTENT_LENGTH)
            .ok()
            .map(|n| n as usize);
        if length.is_some_and(|n| n > lists::MAX_DOWNLOAD) {
            return Err(invalid());
        }
        let mut bytes = Vec::new();
        let mut buf = [0u8; 32768];
        loop {
            if started.elapsed() > Duration::from_secs(60) {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let mut n = 0;
            WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n)
                .map_err(io::Error::other)?;
            if n == 0 {
                break;
            }
            if bytes.len() + n as usize > lists::MAX_DOWNLOAD {
                return Err(invalid());
            }
            bytes.extend_from_slice(&buf[..n as usize]);
        }
        if length.is_some_and(|n| n != bytes.len()) {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        String::from_utf8(bytes).map_err(|_| invalid())
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Default)]
pub struct Service {
    pub status: Status,
    pub failed: bool,
    pub restoring: bool,
    pub unreadable: bool,
    pending: Option<Receiver<io::Result<Loaded>>>,
    next_check: Option<Instant>,
}
impl Service {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn restore(&mut self, dir: &Path) {
        if dir.join(lists::CACHE).exists() && !self.busy() && self.start(dir, Edit::Load).is_err() {
            self.failed = true;
        }
    }
    pub fn start(&mut self, dir: &Path, edit: Edit) -> io::Result<()> {
        if self.busy() {
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        let restoring = matches!(edit, Edit::Load);
        let dir = dir.to_owned();
        let expected = self.status.revision;
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("TeaTab lists".into())
            .spawn(move || {
                let result = lists::prepare(&dir, expected, edit, now(), download);
                let _ = tx.send(result);
            })?;
        self.restoring = restoring;
        self.pending = Some(rx);
        trace_state(0, "lists loading");
        Ok(())
    }
    pub fn poll(&mut self, dir: &Path, blocker: &Blocker) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(Ok(loaded)) => {
                    self.status = loaded.status;
                    blocker.install(loaded.rules);
                    self.failed = false;
                    self.unreadable = false;
                    self.next_check = None;
                    trace_state(0, "lists ready");
                }
                _ => {
                    self.failed = true;
                    self.unreadable |= self.restoring;
                    self.next_check = Some(Instant::now() + Duration::from_secs(6 * 3600));
                    trace_state(0, "lists failed");
                }
            }
            self.restoring = false;
            self.pending = None;
        }
        if self.status.online()
            && blocker.automatic()
            && self.next_check.is_none_or(|t| t <= Instant::now())
        {
            self.next_check = Some(Instant::now() + Duration::from_secs(3600));
            if self.status.due(now())
                && crate::profile::filtering(dir).is_ok_and(|c| c.auto_update && !c.disabled)
                && self.start(dir, Edit::Refresh).is_err()
            {
                self.failed = true;
            }
        }
    }
}
