//! Reads an address over HTTPS with what Windows already has. No cookies, and
//! nothing that identifies the user or the app.
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_DISABLE_COOKIES, WINHTTP_FLAG_SECURE,
        WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
        WinHttpSetTimeouts,
    },
    w,
};

/// Milliseconds for each step.
const PATIENCE: i32 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Unreachable,
    /// The code of the answer.
    Status(u32),
    TooBig,
}

/// Closed when it is dropped.
struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(handle: *mut core::ffi::c_void) -> Result<Self, Failure> {
        if handle.is_null() {
            return Err(Failure::Unreachable);
        }
        Ok(Self(handle))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: it is valid and nobody else closes it.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// The answer to `https://host/path`, of up to `largest` bytes. Blocks until it
/// is complete, or for several seconds if the other side says nothing.
pub fn get(host: &str, path: &str, largest: usize) -> Result<Vec<u8>, Failure> {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
    let (host, path) = (wide(host), wide(path));
    let without: u32 = WINHTTP_DISABLE_COOKIES;
    let done = |ok: i32| {
        if ok != 0 {
            Ok(())
        } else {
            Err(Failure::Unreachable)
        }
    };
    // SAFETY: the texts end in NUL and outlive the calls, every buffer is as
    // big as it is said to be, and the handles are closed after the ones that
    // come from them.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("desktop-app/1.0"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        done(WinHttpSetTimeouts(
            session.0, PATIENCE, PATIENCE, PATIENCE, PATIENCE,
        ))?;
        let server = Handle::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        done(WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&raw const without).cast(),
            size_of::<u32>() as u32,
        ))?;
        done(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
        done(WinHttpReceiveResponse(request.0, null_mut()))?;

        let (mut status, mut size) = (0u32, size_of::<u32>() as u32);
        done(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut size,
            null_mut(),
        ))?;
        if status != 200 {
            return Err(Failure::Status(status));
        }
        let mut data = Vec::new();
        let mut part = [0u8; 8192];
        loop {
            let mut read = 0;
            let size = part.len() as u32;
            done(WinHttpReadData(
                request.0,
                part.as_mut_ptr().cast(),
                size,
                &mut read,
            ))?;
            if read == 0 {
                return Ok(data);
            }
            data.extend_from_slice(&part[..read as usize]);
            if data.len() > largest {
                return Err(Failure::TooBig);
            }
        }
    }
}

/// Text as part of an address.
pub fn escape(text: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._~".contains(&b);
    text.bytes()
        .map(|b| {
            if plain(b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cannot_change_the_address() {
        assert_eq!(escape("Río 4&x=1/?#"), "R%C3%ADo%204%26x%3D1%2F%3F%23");
    }
}
