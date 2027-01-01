//! Bounded native GETs without credentials, cookies or automatic redirects.
use std::{
    ffi::c_void,
    io,
    io::Write,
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

// All host names are literals. Only downloads may use a validated redirect.
struct Response {
    request: Handle,
    _host: Handle,
    _session: Handle,
    status: u32,
}

fn send(server: PCWSTR, path: PCWSTR) -> io::Result<Response> {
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
        let status = request
            .number(WINHTTP_QUERY_STATUS_CODE)
            .map_err(io::Error::other)?;
        Ok(Response {
            request,
            _host: host,
            _session: session,
            status,
        })
    }
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn read(
    response: Response,
    maximum: usize,
    mut output: impl Write,
    started: Instant,
) -> io::Result<()> {
    if response.status != 200 {
        return Err(invalid());
    }
    let request = &response.request;
    let length = request
        .number(WINHTTP_QUERY_CONTENT_LENGTH)
        .ok()
        .map(|n| n as usize);
    if length.is_some_and(|n| n > maximum) {
        return Err(invalid());
    }
    let mut total = 0;
    let mut buf = [0u8; 32768];
    loop {
        if started.elapsed() > Duration::from_secs(60) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let mut n = 0;
        unsafe { WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) }
            .map_err(io::Error::other)?;
        if n == 0 {
            break;
        }
        total += n as usize;
        if total > maximum {
            return Err(invalid());
        }
        output.write_all(&buf[..n as usize])?;
    }
    if length.is_some_and(|n| n != total) {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(())
}

fn fetch(server: PCWSTR, path: PCWSTR, maximum: usize) -> io::Result<String> {
    let started = Instant::now();
    let mut bytes = Vec::new();
    read(send(server, path)?, maximum, &mut bytes, started)?;
    String::from_utf8(bytes).map_err(|_| invalid())
}

pub fn installer(offer: crate::updates::Offer, file: &mut std::fs::File) -> io::Result<()> {
    let started = Instant::now();
    let path = offer.asset();
    let resource = windows::core::HSTRING::from(
        path.strip_prefix("https://github.com")
            .ok_or_else(invalid)?,
    );
    let mut response = send(w!("github.com"), PCWSTR(resource.as_ptr()))?;
    if matches!(response.status, 302 | 303 | 307 | 308) {
        let mut buffer = [0u16; 8400];
        let mut len = size_of_val(&buffer) as u32;
        unsafe {
            WinHttpQueryHeaders(
                response.request.0,
                WINHTTP_QUERY_LOCATION,
                PCWSTR::null(),
                Some(buffer.as_mut_ptr().cast()),
                &mut len,
                null_mut(),
            )
        }
        .map_err(io::Error::other)?;
        let location = String::from_utf16(&buffer[..len as usize / 2]).map_err(|_| invalid())?;
        let path =
            windows::core::HSTRING::from(crate::updates::redirect(&location).ok_or_else(invalid)?);
        response = send(
            w!("release-assets.githubusercontent.com"),
            PCWSTR(path.as_ptr()),
        )?;
    }
    read(response, offer.size as usize, file, started)
}
