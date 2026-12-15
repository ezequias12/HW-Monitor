//! The app icon: a chip whose die is a bar chart. Drawn from rectangles on a
//! 16 x 16 grid, so it is sharp at every size and needs no SVG renderer.
//! `examples/icon.rs` writes the same shapes to `assets/`.

pub type Rgba = [u8; 4];
pub type Layer = ([f32; 4], Rgba);

pub const DARK: Rgba = [10, 10, 10, 255];
pub const LIGHT: Rgba = [237, 237, 237, 255];
const CLEAR: Rgba = [0; 4];

/// Left, top, right, bottom.
const BODY: [f32; 4] = [2., 2., 14., 14.];
const BARS: [[f32; 4]; 3] = [[4., 8., 6., 12.], [7., 4., 9., 12.], [10., 6., 12., 12.]];

fn pins() -> impl Iterator<Item = [f32; 4]> {
    [5., 10.].into_iter().flat_map(|p| {
        [
            [p, 0., p + 1., 2.],
            [p, 14., p + 1., 16.],
            [0., p, 2., p + 1.],
            [14., p, 16., p + 1.],
        ]
    })
}

/// One ink on a transparent background, for the tray.
pub fn glyph(ink: Rgba) -> Vec<Layer> {
    pins()
        .map(|r| (r, ink))
        .chain([(BODY, ink)])
        .chain(BARS.map(|r| (r, CLEAR)))
        .collect()
}

/// Fixed colours with an outline, for places that cannot follow the theme.
#[allow(dead_code)] // Used by examples/icon.rs.
pub fn badge() -> Vec<Layer> {
    pins()
        .map(|r| (r, DARK))
        .chain([(BODY, DARK), ([3., 3., 13., 13.], LIGHT)])
        .chain(BARS.map(|r| (r, DARK)))
        .collect()
}

/// Rasterizes with exact area coverage. Later layers replace earlier ones.
pub fn render(layers: &[Layer], size: u32) -> Vec<u8> {
    let scale = size as f32 / 16.;
    let overlap = |a0: f32, a1: f32, at: u32| {
        ((a1 * scale).min(at as f32 + 1.) - (a0 * scale).max(at as f32)).clamp(0., 1.)
    };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            // Premultiplied while blending.
            let mut pixel = [0f32; 4];
            for ([l, t, r, b], color) in layers {
                let cover = overlap(*l, *r, x) * overlap(*t, *b, y);
                let alpha = color[3] as f32 / 255.;
                for (i, channel) in pixel.iter_mut().enumerate() {
                    let target = if i == 3 {
                        alpha
                    } else {
                        color[i] as f32 / 255. * alpha
                    };
                    *channel += (target - *channel) * cover;
                }
            }
            let alpha = pixel[3].max(1e-6);
            out.extend([0, 1, 2].map(|i| (pixel[i] / alpha * 255.).round() as u8));
            out.push((pixel[3] * 255.).round() as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_glyph_is_crisp_and_keeps_the_bars_open() {
        let px = render(&glyph(LIGHT), 16);
        let at = |x: usize, y: usize| &px[(y * 16 + x) * 4..(y * 16 + x) * 4 + 4];
        assert_eq!(at(2, 2), LIGHT);
        assert_eq!(at(7, 8)[3], 0);
        assert_eq!(at(0, 0)[3], 0);
        for size in [20, 24, 32, 48, 256] {
            assert_eq!(render(&badge(), size).len() as u32, size * size * 4);
        }
    }
}
