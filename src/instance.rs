//! A named event lets a second launch open the panel of the running one
//! without a network port or a visible window. Another one asks it to end.
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr, thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0},
    System::Threading::{
        CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects,
    },
};

/// Asks to show the panel and to end.
pub struct Instance([OwnedHandle; 2]);

/// A development build runs next to the installed app instead of opening it.
fn name(event: &str) -> Vec<u16> {
    let build = if cfg!(debug_assertions) { ".Debug" } else { "" };
    let name = format!(r"Local\HWMonitor.{event}{build}");
    name.encode_utf16().chain([0]).collect()
}

/// Ends the running instance and waits until it is gone. True if there is none
/// at the end.
pub fn quit() -> bool {
    let open = |name: &[u16]| {
        // SAFETY: the name is NUL terminated and the handle is owned once.
        unsafe {
            let raw = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
            (!raw.is_null()).then(|| OwnedHandle::from_raw_handle(raw))
        }
    };
    if let Some(event) = open(&name("Quit")) {
        // SAFETY: the handle is open.
        unsafe { SetEvent(event.as_raw_handle()) };
    }
    let start = Instant::now();
    // Its events disappear with the process.
    while open(&name("Open")).is_some() {
        if start.elapsed() > Duration::from_secs(10) {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    true
}

impl Instance {
    /// `None` when another instance is running. It is asked to show its panel
    /// unless this launch was meant to stay hidden.
    pub fn acquire(hidden: bool) -> io::Result<Option<Self>> {
        let create = |event| {
            // SAFETY: the name is NUL terminated and the handle is owned once.
            unsafe {
                let raw = CreateEventW(ptr::null(), 0, 0, name(event).as_ptr());
                if raw.is_null() {
                    return Err(io::Error::last_os_error());
                }
                let exists = GetLastError() == ERROR_ALREADY_EXISTS;
                Ok((OwnedHandle::from_raw_handle(raw), exists))
            }
        };
        let (event, exists) = create("Open")?;
        if !exists {
            return Ok(Some(Self([event, create("Quit")?.0])));
        }
        // SAFETY: the handle is open.
        unsafe {
            if !hidden && SetEvent(event.as_raw_handle()) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(None)
        }
    }

    pub fn listen(self) {
        const QUIT: u32 = WAIT_OBJECT_0 + 1;
        thread::spawn(move || {
            let events = self.0.each_ref().map(AsRawHandle::as_raw_handle);
            loop {
                // SAFETY: this thread owns the events for as long as it waits.
                match unsafe { WaitForMultipleObjects(2, events.as_ptr(), 0, INFINITE) } {
                    WAIT_OBJECT_0 => crate::desktop::post("show"),
                    QUIT => crate::desktop::post("quit"),
                    _ => break,
                }
            }
        });
    }
}
