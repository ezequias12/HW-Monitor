#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

slint::include_modules!();

mod desktop;
mod files;
mod gallery;
mod icon;
mod instance;
mod metrics;
mod popup;
mod quick;
mod sensors;
mod settings;
mod shell;
mod sources;
mod startup;
mod state;
mod tray;
mod update;
mod view;
mod widgets;
mod worker;

use desktop::Launch;
use metrics::{Metric, Reading, Table};
use std::{env, io, path::PathBuf, process::ExitCode, thread, time::Duration};
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

/// Folder of `config.json`: next to the executable, or the project root when
/// running from Cargo's target folder.
fn app_dir() -> io::Result<PathBuf> {
    let mut dir = env::current_exe()?;
    dir.pop();
    let root = dir
        .ancestors()
        .find(|d| d.ends_with("target"))
        .and_then(|d| d.parent())
        .filter(|d| d.join("Cargo.toml").is_file())
        .map(Into::into);
    Ok(root.unwrap_or(dir))
}

/// Prints every metric once, for diagnostics.
fn print_readings() {
    let mut sensors = sensors::Sensors::new();
    let all = Table::filled(true);
    for _ in 0..3 {
        sensors.sample(all.clone());
        thread::sleep(Duration::from_secs(1));
    }
    let readings = sensors.sample(all);
    for &m in Metric::ALL {
        let text = match &readings[m] {
            Reading::Value(v) => format!("{v:.2}"),
            Reading::Used { used, total } => format!("{used:.0} / {total:.0} bytes"),
            Reading::Text(t) => t.replace('\n', " | ").replace('\t', " "),
            Reading::Missing(reason) => format!("N/D ({reason})"),
        };
        println!("{:18} {text}", m.key());
    }
}

const USAGE: &str = "Uso: hw-monitor.exe [--tray | --quit | --version | --once | --skin-check <carpeta> | \
    --skin-shot <carpeta> <salida.png> [escala] [dark|light]]";

fn skin(command: &str) -> Result<(), Box<dyn std::error::Error>> {
    let rest: Vec<_> = env::args_os().skip(2).map(PathBuf::from).collect();
    let parse_scale = |raw: &PathBuf| -> Result<f32, Box<dyn std::error::Error>> {
        let scale = raw
            .to_str()
            .and_then(|s| s.parse().ok())
            .filter(|s| (0.5..=4.).contains(s))
            .ok_or("La escala va de 0.5 a 4.")?;
        Ok(scale)
    };
    match (command, &rest[..]) {
        ("--skin-check", [dir]) => println!("{}", widgets::shot::check(dir)?),
        ("--skin-shot", [dir, output]) => widgets::shot::shot(dir, output, 1.)?,
        ("--skin-shot", [dir, output, scale]) => {
            widgets::shot::shot(dir, output, parse_scale(scale)?)?
        }
        ("--skin-shot", [dir, output, scale, theme]) => {
            let mode = theme
                .to_str()
                .filter(|m| matches!(*m, "dark" | "light" | "auto"))
                .ok_or("El tema tiene que ser `dark`, `light` o `auto`.")?;
            let vars = std::collections::BTreeMap::from([("theme".into(), mode.into())]);
            widgets::shot::shot_with_vars(dir, output, parse_scale(scale)?, &vars)?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let launch = match env::args().nth(1).as_deref() {
        None => Launch::Panel,
        Some("--tray") => Launch::Tray,
        Some(startup::FLAG) => Launch::Startup,
        // For the installer, which cannot replace a program in use.
        Some("--quit") if instance::quit() => return Ok(()),
        Some("--quit") => return Err("La app no se cerró.".into()),
        Some("--version") => {
            println!("{}", update::VERSION);
            return Ok(());
        }
        Some("--once") => {
            print_readings();
            return Ok(());
        }
        Some(command @ ("--skin-check" | "--skin-shot")) => return skin(command),
        Some(_) => return Err(USAGE.into()),
    };
    desktop::run(app_dir()?.join("config.json"), launch)
}

fn main() -> ExitCode {
    // Built for the desktop, the app starts without a console even when it is
    // launched from one, and its messages would be lost.
    // SAFETY: no pointers involved. It fails when there is no console.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("HW Monitor: {e}");
            ExitCode::FAILURE
        }
    }
}
