//! Minimal PawnIO client. Opening the device needs administrator rights.
use std::{
    fs::File,
    io,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    ptr,
};
use windows_sys::Win32::{
    Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE},
    System::IO::DeviceIoControl,
};

const DEVICE: &str = r"\\?\GLOBALROOT\Device\PawnIO";
const NAME_LEN: usize = 32;
const LOAD: u32 = code(0x821);
const EXECUTE: u32 = code(0x841);

const fn code(function: u32) -> u32 {
    41394 << 16 | function << 2
}

pub struct Module(File);

impl Module {
    pub fn load(blob: &[u8]) -> io::Result<Self> {
        let device = File::options()
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .open(DEVICE)?;
        let module = Self(device);
        module.control(LOAD, blob, &mut [])?;
        Ok(module)
    }

    /// Runs a one-argument, one-result read function.
    pub fn read(&self, function: &str, argument: u64) -> io::Result<u64> {
        let mut input = [0u8; NAME_LEN + 8];
        input[..function.len()].copy_from_slice(function.as_bytes());
        input[NAME_LEN..].copy_from_slice(&argument.to_le_bytes());
        let mut output = [0u8; 8];
        self.control(EXECUTE, &input, &mut output)?;
        Ok(u64::from_le_bytes(output))
    }

    fn control(&self, code: u32, input: &[u8], output: &mut [u8]) -> io::Result<()> {
        let mut written = 0;
        // SAFETY: both buffers outlive this synchronous call and their real
        // lengths are passed along.
        let ok = unsafe {
            DeviceIoControl(
                self.0.as_raw_handle(),
                code,
                input.as_ptr().cast(),
                input.len() as u32,
                if output.is_empty() {
                    ptr::null_mut()
                } else {
                    output.as_mut_ptr().cast()
                },
                output.len() as u32,
                &mut written,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}
