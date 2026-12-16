//! What the app asks from Windows on behalf of a widget.
use std::{
    ffi::OsStr,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr, thread,
};
use windows_sys::Win32::{
    System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    },
    UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
        },
        Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

/// Opens a folder in Explorer.
pub fn open_folder(path: &Path) {
    open(only_folder(path));
}

/// Without the separator at the end Windows would rather run a program with the
/// same name next to the folder, such as one that came with a downloaded skin.
fn only_folder(path: &Path) -> PathBuf {
    path.components().collect::<PathBuf>().join("")
}

/// Opens a web address with the browser.
pub fn open_web(address: &str) {
    open(address);
}

fn open(target: impl AsRef<OsStr>) {
    let target: Vec<u16> = target.as_ref().encode_wide().chain([0]).collect();
    // It processes window messages while it waits, which must not happen in
    // the thread of the app, and it may take seconds.
    thread::spawn(move || {
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpVerb: verb.as_ptr(),
            lpFile: target.as_ptr(),
            nShow: SW_SHOWNORMAL,
            ..Default::default()
        };
        // SAFETY: the texts are NUL terminated and outlive the call, and COM is
        // released by the same thread only if it was started.
        unsafe {
            let mode = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
            let started = CoInitializeEx(ptr::null(), mode as u32) >= 0;
            if ShellExecuteExW(&mut info) == 0 {
                let e = std::io::Error::last_os_error();
                eprintln!("HW Monitor: no se pudo abrir: {e}");
            }
            if started {
                CoUninitialize();
            }
        }
    });
}

/// Presses and releases one key, such as those of a multimedia keyboard.
pub fn press(key: VIRTUAL_KEY) {
    let event = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let events = [event(0), event(KEYEVENTF_KEYUP)];
    // SAFETY: the count and the size describe the array.
    unsafe { SendInput(2, events.as_ptr(), size_of::<INPUT>() as i32) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_not_mistaken_for_a_program() {
        let path = only_folder(&Path::new(r"C:\skins").join("local/reloj"));
        assert_eq!(path.as_os_str(), r"C:\skins\local\reloj\");
    }
}
