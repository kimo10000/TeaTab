//! Observe transfers while leaving file selection and reputation checks to
//! WebView2. The window retains live operations, never executes downloaded files.
use webview2_com::{Microsoft::Web::WebView2::Win32::*, take_pwstr};
use windows::core::{BOOL, PWSTR, Result};

pub type Transfer = ICoreWebView2DownloadOperation;

#[derive(Clone, Copy)]
pub enum Command {
    Pause,
    Resume,
    Cancel,
}
pub struct Status {
    pub caption: String,
    pub active: bool,
    pub resumable: bool,
}

pub fn status(op: &Transfer) -> Result<Status> {
    unsafe {
        let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
        op.State(&mut state)?;
        let mut path = PWSTR::null();
        op.ResultFilePath(&mut path)?;
        let path = take_pwstr(path);
        let name = std::path::Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Download");
        let name: String = name
            .chars()
            .filter(|c| {
                !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            .take(75)
            .collect();
        let mut size = 0;
        let mut received = 0;
        op.BytesReceived(&mut received)?;
        op.TotalBytesToReceive(&mut size)?;
        let active = state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
        let resumable = state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED && can_resume(op)?;
        let label = match state {
            COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => "Complete".into(),
            COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS if size > 0 => {
                format!("{:.0}%", 100. * received as f64 / size as f64)
            }
            COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS => format!("{} KiB", received / 1024),
            _ if resumable => "Paused or interrupted".into(),
            _ => "Stopped".into(),
        };
        Ok(Status {
            caption: format!("{label}   ·   {name}").replace('&', "&&"),
            active,
            resumable,
        })
    }
}

pub fn apply(op: &Transfer, command: Command) -> Result<()> {
    let s = status(op)?;
    unsafe {
        match command {
            Command::Pause if s.active => op.Pause(),
            Command::Resume if s.resumable => op.Resume(),
            Command::Cancel if s.active || s.resumable => op.Cancel(),
            _ => Ok(()),
        }
    }
}
fn can_resume(op: &Transfer) -> Result<bool> {
    unsafe {
        let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
        op.InterruptReason(&mut reason)?;
        if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED {
            return Ok(true);
        }
        let mut can = BOOL::default();
        op.CanResume(&mut can)?;
        Ok(can.as_bool())
    }
}
pub fn ongoing(op: &Transfer) -> bool {
    unsafe {
        let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
        if op.State(&mut state).is_err() {
            return true;
        }
        match state {
            COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => false,
            COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED => can_resume(op).unwrap_or(true),
            _ => true,
        }
    }
}
