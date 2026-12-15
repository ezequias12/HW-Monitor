//! Outbound named pipe. Administrators own it and interactive users may only
//! read, so it cannot be used to reach the driver.
use hw_sensors::{PIPE, Sample};
use std::{
    fs::File,
    io::{self, Write},
    os::windows::io::{AsRawHandle, FromRawHandle},
    process, ptr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE, LocalFree},
    Security::{
        Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
        SECURITY_ATTRIBUTES,
    },
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_OUTBOUND},
    System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_REJECT_REMOTE_CLIENTS,
        PIPE_TYPE_BYTE, PIPE_WAIT,
    },
};

/// The helper exits by itself once the app has been gone for this long.
const IDLE: Duration = Duration::from_secs(20);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn create() -> io::Result<File> {
    let mut descriptor = ptr::null_mut();
    let sddl = wide("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GR;;;IU)");
    // SAFETY: strings are NUL terminated, the descriptor is freed once and the
    // returned handle is owned by exactly one File.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            ptr::null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let handle = CreateNamedPipeW(
            wide(PIPE).as_ptr(),
            PIPE_ACCESS_OUTBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            64,
            0,
            0,
            &attributes,
        );
        let error = io::Error::last_os_error();
        LocalFree(descriptor);
        if handle == INVALID_HANDLE_VALUE {
            return Err(error);
        }
        Ok(File::from_raw_handle(handle))
    }
}

pub fn serve(sample: impl Fn() -> Sample) -> io::Result<()> {
    let mut pipe = create()?;
    let busy = Arc::new(AtomicBool::new(false));
    let watched = busy.clone();
    thread::spawn(move || {
        let mut since = Instant::now();
        loop {
            thread::sleep(Duration::from_secs(1));
            if watched.load(Ordering::Relaxed) {
                since = Instant::now();
            } else if since.elapsed() > IDLE {
                process::exit(0);
            }
        }
    });
    loop {
        // SAFETY: the pipe handle stays open for the whole loop.
        let connected = unsafe { ConnectNamedPipe(pipe.as_raw_handle(), ptr::null_mut()) } != 0
            || io::Error::last_os_error().raw_os_error() == Some(ERROR_PIPE_CONNECTED as i32);
        if connected {
            busy.store(true, Ordering::Relaxed);
            // `sample` paces this loop.
            while pipe.write_all(&sample().encode()).is_ok() {}
            busy.store(false, Ordering::Relaxed);
        }
        // SAFETY: as above.
        unsafe { DisconnectNamedPipe(pipe.as_raw_handle()) };
    }
}
