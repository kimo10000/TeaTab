//! Optional list retrieval. Use the Windows TLS stack without a WebView,
//! credentials, cookies, redirects, arbitrary hosts or user-supplied URLs.
use crate::{
    app::trace_state,
    blocking::Blocker,
    lists::{self, Edit, Loaded, Status},
};
use std::{
    io,
    path::Path,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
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
                let result = lists::prepare(&dir, expected, edit, now(), crate::https::filters);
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
