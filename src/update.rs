//! Looks for a newer version among the releases of the project on GitHub, only
//! when the user asks for it or turned the daily check on, and installs it.
use crate::{desktop, sources::web};
use serde_json::Value;
use std::{env, fs, io, path::PathBuf, process::Command, ptr, thread};
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const API: &str = "api.github.com";
const LATEST: &str = "/repos/ezequias12/HW-Monitor/releases/latest";
const SITE: &str = "github.com";
const FILES: &str = "/ezequias12/HW-Monitor/releases/download/";
const PAGE: &str = "https://github.com/ezequias12/HW-Monitor/releases/latest";
const SETUP: &str = "HW-Monitor-Setup.exe";
/// Bytes.
const LARGEST: usize = 100 * 1024 * 1024;

const UNEXPECTED: &str = "github.com respondió algo inesperado.";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    version: [u32; 3],
    /// Where the installer is in `SITE`.
    path: String,
    sha256: [u8; 32],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Unknown,
    Checking,
    Current,
    Available(Release),
    Installing(Release),
    Failed(String),
}

fn dotted([major, minor, patch]: [u32; 3]) -> String {
    format!("{major}.{minor}.{patch}")
}

impl State {
    /// What to say, and the title of the button or nothing.
    pub fn text(&self, installed: bool) -> (String, &'static str) {
        match self {
            Self::Unknown => ("Consulta github.com".into(), "Buscar"),
            Self::Checking => ("Consultando github.com…".into(), ""),
            Self::Current => ("Es la última".into(), "Buscar"),
            Self::Available(new) => (
                format!("Hay una nueva: {}", dotted(new.version)),
                if installed { "Actualizar" } else { "Ver" },
            ),
            Self::Installing(new) => (format!("Instalando la {}…", dotted(new.version)), ""),
            Self::Failed(why) => (why.clone(), "Reintentar"),
        }
    }

    /// For the panel.
    pub fn notice(&self) -> Option<String> {
        match self {
            Self::Available(new) => Some(format!(
                "Hay una versión nueva, la {}. Está en Configuración > Acerca de.",
                dotted(new.version)
            )),
            _ => None,
        }
    }
}

/// Whether the installer put this copy here. The one of who compiles it is
/// updated with `actualizar.bat`.
pub fn installed() -> bool {
    env::current_exe().is_ok_and(|exe| exe.with_file_name("unins000.exe").is_file())
}

/// Does what the button says. The new states arrive through `desktop`.
pub fn advance(state: &State) -> State {
    match state {
        State::Checking | State::Installing(_) => state.clone(),
        State::Available(_) if !installed() => {
            crate::shell::open_web(PAGE);
            state.clone()
        }
        State::Available(new) => {
            let release = new.clone();
            thread::spawn(move || {
                // If everything goes well the installer closes the app first.
                let why = match install(&release) {
                    Ok(()) => "La instalación no terminó.".into(),
                    Err(why) => why,
                };
                desktop::updated(State::Failed(why));
            });
            State::Installing(new.clone())
        }
        State::Unknown | State::Current | State::Failed(_) => {
            thread::spawn(|| desktop::updated(check()));
            State::Checking
        }
    }
}

fn get(host: &str, path: &str, largest: usize) -> Result<Vec<u8>, String> {
    web::get(host, path, largest).map_err(|failure| match failure {
        web::Failure::Unreachable => "Sin conexión con github.com.".into(),
        web::Failure::Status(code) => format!("github.com respondió con el error {code}."),
        web::Failure::TooBig => UNEXPECTED.into(),
    })
}

fn check() -> State {
    let answer = get(API, LATEST, 1024 * 1024);
    let found = answer.and_then(|data| {
        let data = serde_json::from_slice(&data).ok();
        data.as_ref()
            .and_then(release)
            .ok_or_else(|| UNEXPECTED.into())
    });
    match found {
        Ok(new) if Some(new.version) > version(VERSION) => State::Available(new),
        Ok(_) => State::Current,
        Err(why) => State::Failed(why),
    }
}

/// "1.2.3".
fn version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split('.').map(|part| part.parse().ok());
    let all = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(all)
}

/// `None` unless it has everything that is needed to install it.
fn release(answer: &Value) -> Option<Release> {
    let tag = answer["tag_name"].as_str()?;
    let mut files = answer["assets"].as_array()?.iter();
    let file = files.find(|file| file["name"] == SETUP)?;
    let digest = file["digest"].as_str()?.strip_prefix("sha256:")?;
    Some(Release {
        version: version(tag.strip_prefix('v')?)?,
        // Not the address of the answer, so that it is always of this project.
        path: format!("{FILES}{tag}/{SETUP}"),
        sha256: bytes(digest)?,
    })
}

fn bytes(hexadecimal: &str) -> Option<[u8; 32]> {
    let digits: Option<Vec<u32>> = hexadecimal.chars().map(|c| c.to_digit(16)).collect();
    let digits = digits.filter(|digits| digits.len() == 64)?;
    Some(std::array::from_fn(|i| {
        (digits[i * 2] * 16 + digits[i * 2 + 1]) as u8
    }))
}

fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut hash = [0; 32];
    let size = data.len().try_into().ok()?;
    // SAFETY: both buffers have the sizes that are given, and this algorithm
    // takes no secret.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            ptr::null(),
            0,
            data.as_ptr(),
            size,
            hash.as_mut_ptr(),
            32,
        )
    };
    (status == 0).then_some(hash)
}

fn setup_file() -> PathBuf {
    env::temp_dir().join(SETUP)
}

/// Deletes what the last update left.
pub fn clean() {
    let _ = fs::remove_file(setup_file());
}

/// Returns only if the installer did not close the app.
fn install(release: &Release) -> Result<(), String> {
    let data = get(SITE, &release.path, LARGEST)?;
    if sha256(&data) != Some(release.sha256) {
        return Err("La descarga llegó dañada.".into());
    }
    let failed = |e: io::Error| format!("No se pudo instalar: {e}");
    let file = setup_file();
    fs::write(&file, data).map_err(failed)?;
    Command::new(file)
        .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/OPEN=1"])
        .status()
        .map_err(failed)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(tag: &str, name: &str, digest: &str) -> Value {
        json!({ "tag_name": tag, "assets": [
            { "name": "SHA256SUMS.txt", "digest": "sha256:00" },
            { "name": name, "digest": digest, "browser_download_url": "https://example.com/x.exe" },
        ]})
    }

    #[test]
    fn releases_are_read_only_if_they_are_complete() {
        let digest = format!("sha256:{}", "0aF1".repeat(16));
        let found = release(&answer("v1.10.0", SETUP, &digest)).unwrap();
        assert_eq!(found.version, [1, 10, 0]);
        assert_eq!(found.sha256[..2], [0x0a, 0xf1]);
        assert_eq!(
            found.path,
            "/ezequias12/HW-Monitor/releases/download/v1.10.0/HW-Monitor-Setup.exe"
        );
        assert!(found.version > version("1.9.12").unwrap());
        for wrong in [
            answer("v1.2", SETUP, &digest),
            answer("v1.2.3/../x", SETUP, &digest),
            answer("1.2.3", SETUP, &digest),
            answer("v1.2.3", "otro.exe", &digest),
            answer("v1.2.3", SETUP, "sha256:12"),
            json!({ "message": "Not Found" }),
        ] {
            assert_eq!(release(&wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_version_of_the_app_can_be_compared() {
        assert!(version(VERSION).is_some());
    }

    #[test]
    fn hashes_are_the_standard_ones() {
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(b"abc"), bytes(expected));
    }

    /// Uses the internet: `cargo test real_releases -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_releases() {
        println!("{:?}", check());
    }
}
