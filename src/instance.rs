//! A named event lets a second launch open the panel of the running one
//! without a network port or a visible window.
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr, thread,
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0},
    System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
};

pub struct Instance(OwnedHandle);

impl Instance {
    /// `None` when another instance is running. It is asked to show its panel
    /// unless this launch was meant to stay hidden.
    pub fn acquire(hidden: bool) -> io::Result<Option<Self>> {
        // A development build runs next to the installed app instead of opening it.
        let name = if cfg!(debug_assertions) {
            r"Local\HWMonitor.Open.Debug"
        } else {
            r"Local\HWMonitor.Open"
        };
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: the name is NUL terminated and the handle is owned once.
        unsafe {
            let raw = CreateEventW(ptr::null(), 0, 0, name.as_ptr());
            if raw.is_null() {
                return Err(io::Error::last_os_error());
            }
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            let event = OwnedHandle::from_raw_handle(raw);
            if !exists {
                return Ok(Some(Self(event)));
            }
            if !hidden && SetEvent(event.as_raw_handle()) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(None)
        }
    }

    pub fn listen(self) {
        thread::spawn(move || {
            // SAFETY: this thread owns the event for as long as it waits.
            while unsafe { WaitForSingleObject(self.0.as_raw_handle(), INFINITE) } == WAIT_OBJECT_0
            {
                crate::desktop::post("show");
            }
        });
    }
}
