#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

slint::include_modules!();

mod desktop;
mod files;
mod icon;
mod instance;
mod metrics;
mod popup;
mod sensors;
mod settings;
mod startup;
mod state;
mod tray;
mod view;
#[allow(dead_code)] // Until the app opens them.
mod widgets;
mod worker;

use desktop::Launch;
use metrics::{Metric, Reading, Table};
use std::{env, io, path::PathBuf, process::ExitCode, thread, time::Duration};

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

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let launch = match env::args().nth(1).as_deref() {
        None => Launch::Panel,
        Some("--tray") => Launch::Tray,
        Some(startup::FLAG) => Launch::Startup,
        Some("--once") => {
            print_readings();
            return Ok(());
        }
        Some(_) => return Err("Uso: hw-monitor.exe [--tray | --once]".into()),
    };
    desktop::run(app_dir()?.join("config.json"), launch)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("HW Monitor: {e}");
            ExitCode::FAILURE
        }
    }
}
