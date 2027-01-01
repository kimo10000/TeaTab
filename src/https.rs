//! Bounded native GETs without credentials, cookies or redirects.
use std::{
    ffi::c_void,
    io,
    ptr::null_mut,
    time::{Duration, Instant},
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

pub fn latest_release() -> io::Result<String> {
    fetch(
        w!("api.github.com"),
        w!("/repos/kimo10000/TeaTab/releases/latest"),
        crate::updates::MAX_METADATA,
    )
}

pub fn filters(source: crate::lists::Source) -> io::Result<String> {
    use crate::lists::Source;
    let path = match source {
        Source::EasyList => w!("/easylist/easylist.txt"),
        Source::EasyPrivacy => w!("/easylist/easyprivacy.txt"),
        Source::Custom => return Err(io::ErrorKind::InvalidInput.into()),
    };
    fetch(w!("easylist.to"), path, crate::lists::MAX_DOWNLOAD)
}

// The only call sites above provide static HTTPS origins and paths.
fn fetch(server: PCWSTR, path: PCWSTR, maximum: usize) -> io::Result<String> {
    let started = Instant::now();
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("TeaTab Windows"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))
        .map_err(io::Error::other)?;
        WinHttpSetTimeouts(session.0, 5000, 8000, 8000, 10000).map_err(io::Error::other)?;
        let host =
            Handle::new(WinHttpConnect(session.0, server, 443, 0)).map_err(io::Error::other)?;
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
        if length.is_some_and(|n| n > maximum) {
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
            if bytes.len() + n as usize > maximum {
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
