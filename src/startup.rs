//! "Start with Windows" through the per-user Run key. No elevation involved.
use std::{env, io};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "HWMonitor";
/// Marks a launch made by Windows, where the panel may stay hidden.
pub const FLAG: &str = "--startup";

/// Also repairs the path after the app folder was moved.
pub fn set(enabled: bool) -> io::Result<()> {
    // A new user may not have the key.
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(RUN, KEY_READ | KEY_SET_VALUE)?;
    if enabled {
        let command = format!("\"{}\" {FLAG}", env::current_exe()?.display());
        if key.get_value::<String, _>(NAME).is_ok_and(|v| v == command) {
            return Ok(());
        }
        return key.set_value(NAME, &command);
    }
    match key.delete_value(NAME) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
