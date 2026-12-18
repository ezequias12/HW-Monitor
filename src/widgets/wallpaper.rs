//! The desktop background behind the widgets, for the `backdrop` meter.
//!
//! Windows paints each monitor with a colour and, over it, a picture placed in
//! one of six ways. This file reads what Windows uses, works out where that
//! picture goes and how much smaller the background is kept in memory.
//! Drawing it is up to `paint.rs`.
use super::{place::Rect, scene::Rgba};
use std::{fs, path::PathBuf, time::SystemTime};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        },
        UI::Shell::{
            DESKTOP_WALLPAPER_POSITION, DWPOS_CENTER, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH,
            DWPOS_TILE, DesktopWallpaper, IDesktopWallpaper,
        },
    },
    core::{PCWSTR, PWSTR, Result},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

/// Longest side of a background kept in memory, in pixels. It is always
/// blurred, so more detail would not be seen.
pub const LIMIT: u32 = 768;

/// Size of the monitor of the sample, in its pixels.
pub const SAMPLE: (i32, i32) = (1920, 1080);

/// What goes over the colour of a monitor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A picture file, with the time it was last changed: a slideshow may
    /// write a new picture over the same file.
    File(PathBuf, Option<SystemTime>),
    /// Spots of colour drawn by the app, for `--skin-shot` and the gallery.
    Sample { light: bool },
}

/// What Windows paints behind the desktop of one monitor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wall {
    /// In screen pixels.
    pub monitor: Rect,
    /// Holds every monitor. A picture that spans them all needs it.
    pub desktop: Rect,
    /// Behind the picture, and wherever it does not reach.
    pub color: Rgba,
    /// `None` when there is only the colour, which includes having the
    /// transparency effects of Windows turned off.
    pub picture: Option<Source>,
    pub position: Position,
}

impl Wall {
    /// A monitor of `SAMPLE` pixels with spots of colour.
    pub fn sample(light: bool) -> Self {
        let monitor = Rect::new((0, 0), SAMPLE);
        Self {
            monitor,
            desktop: monitor,
            color: if light {
                Rgba([238, 242, 255, 255])
            } else {
                Rgba([11, 16, 32, 255])
            },
            picture: Some(Source::Sample { light }),
            position: Position::Fill,
        }
    }
}

/// What Windows shows behind each of these monitors, in screen pixels and in
/// the same order. Whatever cannot be read leaves only the colour, and black
/// if not even that.
pub fn read(monitors: &[Rect]) -> Vec<Wall> {
    let desktop = monitors.iter().copied().reduce(|a, b| Rect {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    });
    let mut walls: Vec<_> = monitors
        .iter()
        .map(|monitor| Wall {
            monitor: *monitor,
            desktop: desktop.unwrap_or(*monitor),
            color: Rgba([0, 0, 0, 255]),
            picture: None,
            position: Position::Fill,
        })
        .collect();
    if let Err(e) = ask(&mut walls, transparent()) {
        eprintln!("HW Monitor: widgets: no se pudo leer el fondo de pantalla: {e}");
    }
    walls
}

/// Fills in the walls with what `IDesktopWallpaper` says.
fn ask(walls: &mut [Wall], pictures: bool) -> Result<()> {
    // SAFETY: COM may already be started in this thread, with this mode or
    // another one; both are fine. Every string that Windows allocates is
    // freed once, right after it is copied.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let color = desktop.GetBackgroundColor()?.0;
        let position = position(desktop.GetPosition()?);
        let [r, g, b] = [color, color >> 8, color >> 16].map(|v| (v & 0xff) as u8);
        for wall in walls.iter_mut() {
            wall.color = Rgba([r, g, b, 255]);
            wall.position = position;
        }
        if !pictures {
            return Ok(());
        }
        for index in 0..desktop.GetMonitorDevicePathCount()? {
            let Ok(id) = desktop.GetMonitorDevicePathAt(index) else {
                continue;
            };
            let found = (|| {
                let rect = desktop.GetMonitorRECT(PCWSTR(id.0))?;
                let path = owned(desktop.GetWallpaper(PCWSTR(id.0))?);
                Ok::<_, windows::core::Error>((rect, path))
            })();
            CoTaskMemFree(Some(id.0.cast_const().cast()));
            let Ok((rect, path)) = found else { continue };
            let rect = Rect {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            };
            let Some(file) = picture(&path) else { continue };
            let stamp = fs::metadata(&file).and_then(|m| m.modified()).ok();
            if let Some(wall) = walls.iter_mut().max_by_key(|w| overlap(&w.monitor, &rect))
                && overlap(&wall.monitor, &rect) > 0
            {
                wall.picture = Some(Source::File(file, stamp));
            }
        }
        Ok(())
    }
}

/// The text of a string allocated by Windows, which is then freed.
///
/// # Safety
/// `text` comes from a COM call that hands its ownership over.
unsafe fn owned(text: PWSTR) -> String {
    // SAFETY: the caller hands over a valid string, freed only here.
    unsafe {
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        copy
    }
}

/// The file to read for the picture that Windows names. No name means only
/// the colour; a name without a file, the copy that Windows keeps of the
/// picture in use, as when the original was deleted.
fn picture(name: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    let file = PathBuf::from(name);
    if file.is_file() {
        return Some(file);
    }
    let data = std::env::var_os("APPDATA")?;
    let copy = PathBuf::from(data).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    copy.is_file().then_some(copy)
}

/// Whether the transparency effects of Windows are on.
fn transparent() -> bool {
    let value = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("EnableTransparency"));
    !matches!(value, Ok(0))
}

fn position(value: DESKTOP_WALLPAPER_POSITION) -> Position {
    match value {
        DWPOS_CENTER => Position::Center,
        DWPOS_TILE => Position::Tile,
        DWPOS_STRETCH => Position::Stretch,
        DWPOS_FIT => Position::Fit,
        DWPOS_SPAN => Position::Span,
        _ => Position::Fill,
    }
}

/// Area shared by two rectangles.
fn overlap(a: &Rect, b: &Rect) -> i64 {
    let w = a.right.min(b.right) - a.left.max(b.left);
    let h = a.bottom.min(b.bottom) - a.top.max(b.top);
    i64::from(w.max(0)) * i64::from(h.max(0))
}

/// How Windows places the picture: Settings > Personalization > Background.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    /// At its own size, in the middle. What sticks out is cut.
    Center,
    /// At its own size, repeated from the top left corner of the monitor.
    Tile,
    /// Stretched to the monitor, without keeping its proportions.
    Stretch,
    /// As large as it can be while whole. It may leave bands of colour.
    Fit,
    /// As small as it can be while it covers the monitor. What sticks out is
    /// cut.
    #[default]
    Fill,
    /// One picture over all the monitors, as `Fill` over the whole desktop.
    Span,
}

/// Where the picture goes on a monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// From the top left corner of the monitor, in its pixels. It may stick
    /// out of the monitor.
    pub rect: Rect,
    /// The picture repeats in every direction from `rect`, as tiles of its
    /// size.
    pub repeat: bool,
}

/// Where Windows puts a picture of `picture` pixels on `monitor`. `desktop`
/// holds every monitor, and only `Span` uses it. Both are in screen pixels.
///
/// Scaled sizes are rounded to the nearest pixel, and the space left over is
/// halved rounding down. `None` if the picture, the monitor or, for `Span`,
/// the desktop is empty.
pub fn placed(
    position: Position,
    picture: (u32, u32),
    monitor: &Rect,
    desktop: &Rect,
) -> Option<Placement> {
    if picture.0 == 0 || picture.1 == 0 {
        return None;
    }
    let monitor_width = monitor.width();
    let monitor_height = monitor.height();
    if monitor_width <= 0 || monitor_height <= 0 {
        return None;
    }

    let clamp = |value: i64| value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let make_rect = |left: i64, top: i64, width: i64, height: i64| Rect {
        left: clamp(left),
        top: clamp(top),
        right: clamp(left.saturating_add(width)),
        bottom: clamp(top.saturating_add(height)),
    };
    let scaled_size = |width: i32, height: i32, fill: bool| {
        let scale_x = f64::from(width) / f64::from(picture.0);
        let scale_y = f64::from(height) / f64::from(picture.1);
        let scale = if fill {
            scale_x.max(scale_y)
        } else {
            scale_x.min(scale_y)
        };
        (
            (f64::from(picture.0) * scale).round() as i64,
            (f64::from(picture.1) * scale).round() as i64,
        )
    };

    match position {
        Position::Center => {
            let width = i64::from(picture.0);
            let height = i64::from(picture.1);
            let left = (i64::from(monitor_width) - width).div_euclid(2);
            let top = (i64::from(monitor_height) - height).div_euclid(2);
            Some(Placement {
                rect: make_rect(left, top, width, height),
                repeat: false,
            })
        }
        Position::Tile => Some(Placement {
            rect: make_rect(0, 0, i64::from(picture.0), i64::from(picture.1)),
            repeat: true,
        }),
        Position::Stretch => Some(Placement {
            rect: make_rect(0, 0, i64::from(monitor_width), i64::from(monitor_height)),
            repeat: false,
        }),
        Position::Fit | Position::Fill => {
            let (width, height) =
                scaled_size(monitor_width, monitor_height, position == Position::Fill);
            let left = (i64::from(monitor_width) - width).div_euclid(2);
            let top = (i64::from(monitor_height) - height).div_euclid(2);
            Some(Placement {
                rect: make_rect(left, top, width, height),
                repeat: false,
            })
        }
        Position::Span => {
            let desktop_width = desktop.width();
            let desktop_height = desktop.height();
            if desktop_width <= 0 || desktop_height <= 0 {
                return None;
            }
            let (width, height) = scaled_size(desktop_width, desktop_height, true);
            let screen_left =
                i64::from(desktop.left) + (i64::from(desktop_width) - width).div_euclid(2);
            let screen_top =
                i64::from(desktop.top) + (i64::from(desktop_height) - height).div_euclid(2);
            Some(Placement {
                rect: make_rect(
                    screen_left - i64::from(monitor.left),
                    screen_top - i64::from(monitor.top),
                    width,
                    height,
                ),
                repeat: false,
            })
        }
    }
}

/// Size of the background of a monitor of `size` pixels once kept in memory:
/// the same proportions, with the longest side at `limit` at most. Never
/// larger than the monitor, and at least 1 on each side. `None` if the monitor
/// is empty.
pub fn reduced(size: (i32, i32), limit: u32) -> Option<(u32, u32)> {
    if size.0 <= 0 || size.1 <= 0 {
        return None;
    }
    let longest = f64::from(size.0.max(size.1));
    let scale = (f64::from(limit) / longest).min(1.0);
    let width = (f64::from(size.0) * scale).round() as u32;
    let height = (f64::from(size.1) * scale).round() as u32;
    Some((width.max(1), height.max(1)))
}

/// The 5 × 4 matrix of the colour matrix effect of Direct2D, row by row, that
/// multiplies the saturation by `amount`: 0 is grey, 1 leaves the colours as
/// they are and 2 takes them twice as far from grey. The grey of a colour is
/// its luminance with the weights of Rec. 709: 0.2126 red, 0.7152 green and
/// 0.0722 blue. Alpha is kept and nothing is added.
///
/// Direct2D multiplies the row `[r, g, b, a, 1]` by the matrix: row 1 says how
/// much red goes into each channel of the result, row 2 green, row 3 blue,
/// row 4 alpha, and row 5 is a constant that is added.
pub fn saturation(amount: f32) -> [f32; 20] {
    let weights = [0.2126, 0.7152, 0.0722];
    let mut matrix = [0.0; 20];
    for input in 0..3 {
        for output in 0..3 {
            matrix[input * 4 + output] =
                weights[input] * (1.0 - amount) + if input == output { amount } else { 0.0 };
        }
    }
    matrix[15] = 1.0;
    matrix
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    fn on_monitor(position: Position, picture: (u32, u32)) -> Option<Placement> {
        placed(position, picture, &MONITOR, &MONITOR)
    }

    fn whole(rect: Rect) -> Option<Placement> {
        Some(Placement {
            rect,
            repeat: false,
        })
    }

    #[test]
    fn center_keeps_the_size_and_halves_the_space_rounding_down() {
        let center = |picture| on_monitor(Position::Center, picture);
        assert_eq!(
            center((1000, 500)),
            whole(Rect::new((460, 290), (1000, 500)))
        );
        // Larger than the monitor: it sticks out on every side.
        assert_eq!(
            center((2000, 1200)),
            whole(Rect::new((-40, -60), (2000, 1200)))
        );
        // -81 / 2 and -1 / 2 round down.
        assert_eq!(
            center((2001, 1081)),
            whole(Rect::new((-41, -1), (2001, 1081)))
        );
    }

    #[test]
    fn tile_starts_at_the_corner_and_repeats() {
        let tile = Placement {
            rect: Rect::new((0, 0), (800, 600)),
            repeat: true,
        };
        assert_eq!(on_monitor(Position::Tile, (800, 600)), Some(tile));
    }

    #[test]
    fn stretch_covers_the_monitor_exactly() {
        let stretched = on_monitor(Position::Stretch, (640, 480));
        assert_eq!(stretched, whole(Rect::new((0, 0), (1920, 1080))));
    }

    #[test]
    fn fit_shows_the_whole_picture() {
        let fit = |picture| on_monitor(Position::Fit, picture);
        // Square: as tall as the monitor, with bands on the sides.
        assert_eq!(fit((1000, 1000)), whole(Rect::new((420, 0), (1080, 1080))));
        // Very wide: as wide as the monitor, with bands above and below.
        assert_eq!(fit((4000, 1000)), whole(Rect::new((0, 300), (1920, 480))));
        // The proportions of the monitor: exactly the monitor.
        assert_eq!(fit((3840, 2160)), whole(Rect::new((0, 0), (1920, 1080))));
        // 768 × 1920 / 1366 is 1079.47, rounded to 1079.
        assert_eq!(fit((1366, 768)), whole(Rect::new((0, 0), (1920, 1079))));
    }

    #[test]
    fn fill_covers_the_monitor_and_cuts_the_rest() {
        let fill = |picture| on_monitor(Position::Fill, picture);
        assert_eq!(
            fill((1000, 1000)),
            whole(Rect::new((0, -420), (1920, 1920)))
        );
        assert_eq!(
            fill((4000, 1000)),
            whole(Rect::new((-1200, 0), (4320, 1080)))
        );
        // 1366 × 1080 / 768 is 1920.94, rounded to 1921: -1 / 2 rounds down.
        assert_eq!(fill((1366, 768)), whole(Rect::new((-1, 0), (1921, 1080))));
    }

    #[test]
    fn span_fills_the_desktop_and_each_monitor_shows_its_part() {
        // Two monitors side by side.
        let desktop = Rect::new((0, 0), (3840, 1080));
        let right = Rect::new((1920, 0), (1920, 1080));
        let span = |monitor: &Rect| placed(Position::Span, (3840, 1080), monitor, &desktop);
        assert_eq!(span(&MONITOR), whole(Rect::new((0, 0), (3840, 1080))));
        assert_eq!(span(&right), whole(Rect::new((-1920, 0), (3840, 1080))));
        // A desktop that starts at negative coordinates, with a shorter monitor
        // on the left. 1600 × 540 grows by 2 to cover 3200 × 1080.
        let desktop = Rect::new((-1280, 0), (3200, 1080));
        let left = Rect::new((-1280, 0), (1280, 1024));
        let span = |monitor: &Rect| placed(Position::Span, (1600, 540), monitor, &desktop);
        assert_eq!(span(&left), whole(Rect::new((0, 0), (3200, 1080))));
        assert_eq!(span(&MONITOR), whole(Rect::new((-1280, 0), (3200, 1080))));
    }

    #[test]
    fn monitors_away_from_the_origin_count_from_their_own_corner() {
        let second = Rect::new((1920, -200), (1280, 1024));
        let at = |position| placed(position, (1000, 500), &second, &second);
        assert_eq!(
            at(Position::Center),
            whole(Rect::new((140, 262), (1000, 500)))
        );
        assert_eq!(at(Position::Fit), whole(Rect::new((0, 192), (1280, 640))));
        assert_eq!(
            at(Position::Stretch),
            whole(Rect::new((0, 0), (1280, 1024)))
        );
    }

    #[test]
    fn empty_pictures_monitors_and_desktops_place_nothing() {
        assert_eq!(on_monitor(Position::Fill, (0, 500)), None);
        assert_eq!(on_monitor(Position::Center, (500, 0)), None);
        assert_eq!(on_monitor(Position::Tile, (0, 0)), None);
        let empty = Rect::new((0, 0), (0, 1080));
        assert_eq!(placed(Position::Stretch, (640, 480), &empty, &empty), None);
        assert_eq!(placed(Position::Tile, (640, 480), &empty, &empty), None);
        let nowhere = Rect::new((0, 0), (0, 0));
        assert_eq!(placed(Position::Span, (640, 480), &MONITOR, &nowhere), None);
    }

    #[test]
    fn backgrounds_are_kept_small_with_their_proportions() {
        assert_eq!(reduced((1920, 1080), LIMIT), Some((768, 432)));
        assert_eq!(reduced((3840, 2160), LIMIT), Some((768, 432)));
        assert_eq!(reduced((1080, 1920), LIMIT), Some((432, 768)));
        assert_eq!(reduced((2560, 1080), LIMIT), Some((768, 324)));
        // Never larger than the monitor.
        assert_eq!(reduced((640, 480), LIMIT), Some((640, 480)));
        // At least one pixel on each side.
        assert_eq!(reduced((100_000, 10), LIMIT), Some((768, 1)));
        assert_eq!(reduced((0, 1080), LIMIT), None);
        assert_eq!(reduced((1920, -5), LIMIT), None);
    }

    fn close(a: [f32; 20], b: [f32; 20]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn a_saturation_of_one_changes_nothing() {
        #[rustfmt::skip]
        let identity = [
            1., 0., 0., 0.,
            0., 1., 0., 0.,
            0., 0., 1., 0.,
            0., 0., 0., 1.,
            0., 0., 0., 0.,
        ];
        assert!(close(saturation(1.), identity));
    }

    #[test]
    fn a_saturation_of_zero_leaves_the_luminance() {
        #[rustfmt::skip]
        let grey = [
            0.2126, 0.2126, 0.2126, 0.,
            0.7152, 0.7152, 0.7152, 0.,
            0.0722, 0.0722, 0.0722, 0.,
            0.,     0.,     0.,     1.,
            0.,     0.,     0.,     0.,
        ];
        assert!(close(saturation(0.), grey));
    }

    #[test]
    fn a_saturation_of_two_goes_twice_as_far_from_grey() {
        #[rustfmt::skip]
        let vivid = [
             1.7874, -0.2126, -0.2126, 0.,
            -0.7152,  1.2848, -0.7152, 0.,
            -0.0722, -0.0722,  1.9278, 0.,
             0.,      0.,      0.,     1.,
             0.,      0.,      0.,     0.,
        ];
        assert!(close(saturation(2.), vivid));
    }

    #[test]
    fn greys_stay_grey_at_any_saturation() {
        for amount in [0., 0.5, 1., 1.8, 3.] {
            let m = saturation(amount);
            for channel in 0..3 {
                let sum = m[channel] + m[4 + channel] + m[8 + channel];
                assert!((sum - 1.).abs() < 1e-5, "{amount}: {sum}");
            }
        }
    }

    #[test]
    fn a_background_without_a_name_is_only_its_colour() {
        assert_eq!(picture(""), None);
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("fondo.jpg");
        fs::write(&file, b"x").unwrap();
        assert_eq!(picture(file.to_str().unwrap()), Some(file));
    }
}
