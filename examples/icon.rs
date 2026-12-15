//! Regenerates `assets/icon.ico` and `assets/icon.svg` from `src/icon.rs`.
#[allow(dead_code)]
#[path = "../src/icon.rs"]
mod icon;

use image::{
    ExtendedColorType,
    codecs::ico::{IcoEncoder, IcoFrame},
};
use std::{error::Error, fmt::Write, fs, fs::File};

fn svg(layers: &[icon::Layer]) -> String {
    let mut out = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 16 16\" shape-rendering=\"crispEdges\">\n",
    );
    for ([l, t, r, b], [red, green, blue, _]) in layers {
        let _ = writeln!(
            out,
            "  <rect x=\"{l}\" y=\"{t}\" width=\"{}\" height=\"{}\" fill=\"#{red:02x}{green:02x}{blue:02x}\"/>",
            r - l,
            b - t
        );
    }
    out + "</svg>\n"
}

fn main() -> Result<(), Box<dyn Error>> {
    let layers = icon::badge();
    let frames = [16, 24, 32, 48, 256]
        .map(|s| IcoFrame::as_png(&icon::render(&layers, s), s, s, ExtendedColorType::Rgba8))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    IcoEncoder::new(File::create("assets/icon.ico")?).encode_images(&frames)?;
    fs::write("assets/icon.svg", svg(&layers))?;
    Ok(())
}
