//! `--skin-check` and `--skin-shot`: look at a skin without opening the app.
use super::{
    motion::Motion,
    paint::Painter,
    scene::{self, Behind},
    skin::Skin,
    value::{Clock, Data, Power},
    wallpaper::{SAMPLE, Wall},
};
use crate::{
    metrics::{Kind, Metric, Reading, Section},
    settings::Settings,
    sources::{
        Live,
        music::{Cover, Music},
        recycle::Recycle,
        spectrum::Spectrum,
        weather::{Day, Report, Weather},
    },
    state::State,
};
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

/// Fails with the reason when the skin is not valid.
pub fn check(dir: &Path) -> Outcome<String> {
    check_with_vars(dir, &BTreeMap::new())
}

pub fn check_with_vars(dir: &Path, vars: &BTreeMap<String, String>) -> Outcome<String> {
    let (skin, _, _) = render(&mut Painter::new()?, dir, vars, |_| 1.)?;
    Ok(format!(
        "{}: correcta, {} elementos, {} × {}",
        skin.name,
        skin.meters.len(),
        skin.size[0],
        skin.size[1]
    ))
}

/// Draws the skin with sample data on a transparent PNG.
pub fn shot(dir: &Path, output: &Path, scale: f32) -> Outcome<()> {
    shot_with_vars(dir, output, scale, &BTreeMap::new())
}

pub fn shot_with_vars(
    dir: &Path,
    output: &Path,
    scale: f32,
    vars: &BTreeMap<String, String>,
) -> Outcome<()> {
    let (_, (w, h), pixels) = render(&mut Painter::new()?, dir, vars, |_| scale)?;
    image::save_buffer_with_format(
        output,
        &pixels,
        w as u32,
        h as u32,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )?;
    Ok(())
}

/// The skin drawn with sample data, at its size or smaller to fit in `limit`,
/// which is in logical pixels. The image has one pixel per screen pixel at `dpi`.
#[cfg(test)]
pub fn preview(
    painter: &mut Painter,
    dir: &Path,
    limit: (f32, f32),
    dpi: f32,
    vars: &BTreeMap<String, String>,
) -> Outcome<(Skin, slint::Image)> {
    let (skin, buffer) = preview_pixels(painter, dir, limit, dpi, vars)?;
    Ok((skin, slint::Image::from_rgba8(buffer)))
}

/// Like `preview`, with the pixels instead of the image, so it can run on any
/// thread.
pub fn preview_pixels(
    painter: &mut Painter,
    dir: &Path,
    limit: (f32, f32),
    dpi: f32,
    vars: &BTreeMap<String, String>,
) -> Outcome<(Skin, SharedPixelBuffer<Rgba8Pixel>)> {
    let fit = |[w, h]: [f32; 2]| dpi * (limit.0 / w).min(limit.1 / h).min(1.);
    let (skin, (w, h), pixels) = render(painter, dir, vars, fit)?;
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&pixels, w as u32, h as u32);
    Ok((skin, buffer))
}

/// The skin, the size in pixels and the pixels as straight RGBA. `scale` is
/// decided from the size of the skin.
fn render(
    painter: &mut Painter,
    dir: &Path,
    vars: &BTreeMap<String, String>,
    scale: impl Fn([f32; 2]) -> f32,
) -> Outcome<(Skin, (i32, i32), Vec<u8>)> {
    let skin = Skin::load(dir, vars)?;
    let scale = scale(skin.size);
    let size: (i32, i32) = skin.size.map(|v| (v * scale).ceil() as i32).into();
    // Glass shows the middle of a sample background in the colours of its theme.
    let behind = Behind {
        wall: Arc::new(Wall::sample(skin.light)),
        origin: [
            ((SAMPLE.0 - size.0) / 2).max(0) as f32,
            ((SAMPLE.1 - size.1) / 2).max(0) as f32,
        ],
    };
    let state = sample();
    let figures = scene::build(
        &skin,
        &Data {
            state: &state,
            settings: &Settings::default(),
            live: &live(),
            clock: CLOCK,
            power: POWER,
            now: Instant::now(),
        },
        &mut Motion::default(),
        Some(&behind),
    );
    // Otherwise a broken image of another skin would count as one of this.
    painter.forget();
    let mut surface = painter.surface(size)?;
    painter.draw(&mut surface, scale, &figures, &skin.fonts)?;
    if let Some(file) = painter.broken() {
        return Err(format!("no se puede leer la imagen `{}`", file.display()).into());
    }
    let mut pixels = surface.canvas().pixels().to_vec();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let [b, g, r, a] = [pixel[0], pixel[1], pixel[2], pixel[3]].map(u32::from);
        let straight = |v: u32| (v * 255 + a / 2).checked_div(a).unwrap_or(0).min(255) as u8;
        pixel.copy_from_slice(&[straight(r), straight(g), straight(b), a as u8]);
    }
    Ok((skin, size, pixels))
}

const CLOCK: Clock = Clock {
    year: 2026,
    month: 12,
    day: 15,
    weekday: 2,
    hour: 10,
    minute: 9,
    second: 36,
    millisecond: 0,
};

const POWER: Power = Power {
    present: true,
    percent: Some(82),
    charging: false,
    plugged: false,
    remaining_secs: Some(4 * 3600 + 15 * 60),
};

/// Something that plays and a cloudy day.
fn live() -> Live {
    let mut spectrum = Spectrum {
        loudness: 0.62,
        volume: Some(0.28),
        ..Spectrum::default()
    };
    for (i, band) in spectrum.bands.iter_mut().enumerate() {
        let t = i as f32;
        let wave = 0.55 + 0.3 * (t / 2.3).sin() + 0.15 * (t * 1.9).cos();
        *band = (wave * (1. - t / 110.)).clamp(0.02, 1.);
    }
    let day = |max, min, rain, code, weekday| Day {
        max,
        min,
        rain,
        code,
        weekday,
    };
    Live {
        music: Music {
            title: "Canción de ejemplo".into(),
            artist: "Artista".into(),
            album: "Álbum".into(),
            playing: true,
            position: 83.,
            length: 227.,
            cover: Some(Arc::new(Cover {
                id: 0,
                data: include_bytes!("../../assets/cover.png").into(),
            })),
        },
        spectrum,
        weather: Weather {
            report: Some(Report {
                city: "Córdoba".into(),
                temp: 24.3,
                feels: 25.1,
                humidity: 58.,
                wind: 14.,
                code: 2,
                day: true,
                days: [
                    day(29., 17., 10., 2, 2),
                    day(31., 19., 5., 0, 3),
                    day(26., 18., 80., 95, 4),
                    day(22., 14., 45., 61, 5),
                ],
                time: "10:00".into(),
            }),
            problem: String::new(),
        },
        recycle: Recycle {
            items: Some(35),
            bytes: Some(490_600_000),
        },
    }
}

/// Believable readings and a minute of history, always the same.
fn sample() -> State {
    const GIB: f64 = 1024. * 1024. * 1024.;
    const MIB: f64 = 1024. * 1024.;
    let mut state = State::new();
    state.names = vec![
        (Section::Cpu, "Intel Core i3-10100".into()),
        (Section::Dgpu, "GeForce GTX 1650 SUPER".into()),
        (Section::Igpu, "Intel UHD Graphics 630".into()),
    ];
    let now = Instant::now();
    for (i, &metric) in Metric::ALL.iter().enumerate() {
        let used = |used: f64, total: f64| Reading::Used {
            used: used * GIB,
            total: total * GIB,
        };
        state.readings[metric] = match metric {
            // One of each level.
            Metric::CpuLoad => Reading::Value(42.),
            Metric::DgpuLoad => Reading::Value(93.),
            Metric::DgpuTemp => Reading::Value(74.),
            Metric::CpuClock => Reading::Value(4100.),
            Metric::DgpuClock => Reading::Value(1755.),
            Metric::DgpuMemoryClock => Reading::Value(6000.),
            Metric::DgpuMemory => used(2.6, 4.),
            Metric::IgpuMemory => used(0.4, 8.),
            Metric::Ram => used(9.3, 15.9),
            Metric::Commit => used(13.2, 24.),
            Metric::DiskUsed => used(356., 476.),
            Metric::DgpuLimit => Reading::Text("Ninguno".into()),
            Metric::DiskFree => Reading::Text("C:\t120 GB\nD:\t248 GB".into()),
            Metric::TopCpu => Reading::Text("chrome\t12 %\ncode\t5 %\nexplorer\t1 %".into()),
            Metric::TopGpu => Reading::Text("chrome\t9 %\ndwm\t4 %\ncode\t1 %".into()),
            Metric::TopRam => {
                Reading::Text("chrome\t1,9 GB\ncode\t1,1 GB\nexplorer\t0,2 GB".into())
            }
            Metric::Uptime => Reading::Text("3 d 4 h".into()),
            _ => Reading::Value(match metric.kind() {
                Kind::Percent => 35.,
                Kind::Celsius => 51.,
                Kind::Megahertz => 900.,
                Kind::Watts => 28.4,
                _ => (4. + i as f64 % 5.) * MIB,
            }),
        };
        let Some(last) = state.readings[metric].number() else {
            continue;
        };
        for second in 0..=60u32 {
            let t = f64::from(60 - second);
            let wave = 1. + 0.28 * (t / 4. + i as f64).sin() + 0.16 * (t / 1.7).cos() - 0.16;
            let value = if second == 60 { last } else { last * wave };
            let at = now.checked_sub(Duration::from_secs((60 - second).into()));
            state.history[metric].push_back((at.unwrap_or(now), value as f32));
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The skins of the app are drawn whole at the usual scales, in both dark
    /// and light modes when the pack provides themes.
    #[test]
    fn bundled_skins_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("skins");
        let mut painter = Painter::new().unwrap();
        let entries: Vec<_> = crate::widgets::catalog(&root)
            .into_iter()
            .filter(|e| e.pack != "local" && !e.pack.starts_with("local/"))
            .collect();
        assert!(
            entries.len() >= 9,
            "expected bundled skins, got {}",
            entries.len()
        );
        for entry in entries {
            let dir = root.join(&entry.folder);
            check(&dir).unwrap_or_else(|e| panic!("{}: {e}", entry.folder));
            let (skin, size, pixels) =
                render(&mut painter, &dir, &BTreeMap::new(), |_| 1.5).unwrap();
            assert_eq!(size.0, (skin.size[0] * 1.5).ceil() as i32);
            assert!(pixels.chunks(4).any(|p| p[3] > 0), "{}", entry.folder);
            if skin.themed {
                for mode in ["dark", "light"] {
                    let vars = BTreeMap::from([("theme".into(), mode.into())]);
                    let (_, _, themed_pixels) = render(&mut painter, &dir, &vars, |_| 1.).unwrap();
                    assert!(
                        themed_pixels.chunks(4).any(|p| p[3] > 0),
                        "{} ({mode})",
                        entry.folder
                    );
                }
            }
        }
    }

    #[test]
    fn an_unreadable_image_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.png"), "no es una imagen").unwrap();
        std::fs::write(
            dir.path().join("skin.toml"),
            "[skin]\nformat = 1\nname = \"x\"\nsize = [10, 10]\n[[meter]]\ntype = \"image\"\nfile = \"a.png\"\n",
        )
        .unwrap();
        let error = check(dir.path()).unwrap_err().to_string();
        assert!(error.contains("a.png"), "{error}");
        assert!(check(&dir.path().join("otra")).is_err());
    }

    #[test]
    fn previews_shrink_to_the_limit_but_never_grow() {
        let dir = tempfile::tempdir().unwrap();
        let mut painter = Painter::new().unwrap();
        let mut size = |skin: &str| {
            let text = format!(
                "[skin]\nformat = 1\nname = \"x\"\nsize = {skin}\n[[meter]]\ntype = \"text\"\ntext = \"x\"\n"
            );
            std::fs::write(dir.path().join("skin.toml"), text).unwrap();
            let (_, image) = preview(
                &mut painter,
                dir.path(),
                (150., 130.),
                1.5,
                &BTreeMap::new(),
            )
            .unwrap();
            (image.size().width, image.size().height)
        };
        assert_eq!(size("[300, 100]"), (225, 75));
        assert_eq!(size("[50, 20]"), (75, 30));
    }

    /// Every widget in the Fluent pack uses shared tokens without loose visual
    /// values (raw hex colors, literal fonts, radii, font sizes or weights).
    #[test]
    fn fluent_pack_uses_shared_tokens_without_loose_values() {
        tokens_only("fluent", 12, &[]);
    }

    /// The same for Cristal, whose widgets are all made of glass.
    #[test]
    fn cristal_pack_is_glass_made_of_shared_tokens() {
        let skins = tokens_only("cristal", 12, &["frost", "saturation", "width", "refract"]);
        for (folder, skin) in skins {
            assert!(skin.glass(), "{folder} must have a backdrop");
        }
    }

    /// Checks the skins of a pack, with `keys` also bound to tokens, and returns
    /// them by folder.
    fn tokens_only(pack: &str, least: usize, keys: &[&str]) -> Vec<(String, Skin)> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("skins");
        let entries: Vec<_> = crate::widgets::catalog(&root)
            .into_iter()
            .filter(|e| e.pack == pack)
            .collect();
        assert!(
            entries.len() >= least,
            "expected at least {least} widgets in {pack}, got {}",
            entries.len()
        );
        let mut skins = Vec::new();
        for entry in entries {
            let dir = root.join(&entry.folder);
            let skin = Skin::load(&dir, &BTreeMap::new())
                .unwrap_or_else(|e| panic!("{}: {e}", entry.folder));
            assert!(skin.tokens, "{} must set tokens = true", entry.folder);
            assert!(
                skin.themed,
                "{} must support dark/light themes",
                entry.folder
            );
            assert!(!skin.author.is_empty(), "{} missing author", entry.folder);
            assert!(!skin.license.is_empty(), "{} missing license", entry.folder);
            assert!(
                !skin.category.is_empty(),
                "{} missing category",
                entry.folder
            );

            let raw = std::fs::read_to_string(dir.join(super::super::skin::FILE)).unwrap();
            for (idx, line) in raw.lines().enumerate() {
                let code = line.split('#').next().unwrap_or("").trim();
                if code.is_empty() {
                    continue;
                }
                assert!(
                    !code.contains("\"#"),
                    "{}:{}: loose hex color found: {code}",
                    entry.folder,
                    idx + 1
                );
                let shared = [
                    "font",
                    "font_size",
                    "weight",
                    "radius",
                    "border_width",
                    "shadow_blur",
                ];
                for key in shared.iter().chain(keys) {
                    if let Some(rest) = code.strip_prefix(key)
                        && let Some(val) = rest.trim_start().strip_prefix('=')
                    {
                        let val = val.trim();
                        assert!(
                            val.contains('$'),
                            "{}:{}: `{key}` must reference a shared token: {code}",
                            entry.folder,
                            idx + 1
                        );
                    }
                }
            }
            skins.push((entry.folder, skin));
        }
        skins
    }
}
