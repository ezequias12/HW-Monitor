//! From samples of sound to the height of some bars. Only arithmetic.
use std::{array, f32::consts::TAU, time::Duration};

/// Bands, from low to high.
pub const BANDS: usize = 64;

/// What the bars of a widget show.
#[derive(Clone, Debug, PartialEq)]
pub struct Spectrum {
    /// From 0 to 1.
    pub bands: [f32; BANDS],
    /// From 0 to 1.
    pub loudness: f32,
    /// Volume of the device, from 0 to 1. Known even while nothing sounds,
    /// unknown without a device.
    pub volume: Option<f32>,
    pub muted: bool,
}

impl Default for Spectrum {
    fn default() -> Self {
        Self {
            bands: [0.; BANDS],
            loudness: 0.,
            volume: None,
            muted: false,
        }
    }
}

impl Spectrum {
    /// From 0 to 100.
    pub fn level(&self) -> f32 {
        self.loudness * 100.
    }
}

/// Samples of each analysis, a power of two. At 48 kHz it is 85 ms, enough to
/// tell the low notes apart.
const WINDOW: usize = 4096;
/// Samples whose loudness is measured.
const RECENT: usize = 2048;
/// Frequencies of the first and last band, in Hz.
const LOW: f32 = 40.;
const HIGH: f32 = 16_000.;
/// Decibels that a band and the loudness need to be seen, and to be full. The
/// sound of a band is only a part of the total.
const BAND_RANGE: (f32, f32) = (-66., -14.);
const LOUD_RANGE: (f32, f32) = (-54., -6.);
/// How much a bar may fall in a second.
const FALL: f32 = 1.8;
/// The part of a rise that is left to the next frame, so that they are not
/// nervous.
const DRAG: f32 = 0.25;

/// Turns sound into a `Spectrum`, a moment at a time.
pub struct Analyzer {
    /// The latest samples, in a circle.
    samples: Vec<f32>,
    next: usize,
    /// Fades both ends, which otherwise sound like a click.
    fade: Vec<f32>,
    /// Edges of the bands, in bins of the transform.
    edges: [f32; BANDS + 1],
    shown: Spectrum,
}

impl Analyzer {
    /// `rate` is the number of samples per second.
    pub fn new(rate: u32) -> Self {
        let bins = WINDOW as f32 / rate.max(1) as f32;
        let edge = |i: usize| {
            let hertz = LOW * (HIGH / LOW).powf(i as f32 / BANDS as f32);
            (hertz * bins).min(WINDOW as f32 / 2.)
        };
        let fade = |i: usize| 0.5 - 0.5 * (TAU * i as f32 / WINDOW as f32).cos();
        Self {
            samples: vec![0.; WINDOW],
            next: 0,
            fade: (0..WINDOW).map(fade).collect(),
            edges: array::from_fn(edge),
            shown: Spectrum::default(),
        }
    }

    /// One more sample, with both channels mixed, between -1 and 1.
    pub fn push(&mut self, sample: f32) {
        self.samples[self.next] = sample;
        self.next = (self.next + 1) % WINDOW;
    }

    /// What to show now, `elapsed` after the previous one. Without `sound` the
    /// latest samples no longer count and the bars only fall.
    pub fn frame(&mut self, elapsed: Duration, sound: bool) -> Spectrum {
        let fresh = if sound {
            self.analyze()
        } else {
            self.samples.fill(0.);
            Spectrum::default()
        };
        let fall = FALL * elapsed.as_secs_f32();
        let step = |old: f32, new: f32| {
            if new > old {
                new - (new - old) * DRAG
            } else {
                (old - fall).max(new)
            }
        };
        for (shown, new) in self.shown.bands.iter_mut().zip(fresh.bands) {
            *shown = step(*shown, new);
        }
        self.shown.loudness = step(self.shown.loudness, fresh.loudness);
        self.shown.clone()
    }

    fn analyze(&self) -> Spectrum {
        // From the oldest to the newest.
        let sample = |i: usize| self.samples[(self.next + i) % WINDOW];
        let mut real: Vec<f32> = (0..WINDOW).map(|i| sample(i) * self.fade[i]).collect();
        let mut imaginary = vec![0.; WINDOW];
        transform(&mut real, &mut imaginary);
        // A tone as loud as possible gives 1 between all of its bins.
        let full = (WINDOW as f32 / 4.).powi(2) * 1.5;
        let power: Vec<f32> = (0..=WINDOW / 2)
            .map(|i| (real[i].powi(2) + imaginary[i].powi(2)) / full)
            .collect();
        let recent = (WINDOW - RECENT..WINDOW).map(|i| sample(i).powi(2));
        Spectrum {
            bands: array::from_fn(|i| {
                scale(
                    between(&power, self.edges[i], self.edges[i + 1]),
                    BAND_RANGE,
                )
            }),
            // The same scale: the loudest tone is 1.
            loudness: scale(recent.sum::<f32>() * 2. / RECENT as f32, LOUD_RANGE),
            ..Spectrum::default()
        }
    }
}

/// Part of the range, in decibels, where this power is.
fn scale(power: f32, (low, high): (f32, f32)) -> f32 {
    let decibels = 10. * power.max(1e-12).log10();
    ((decibels - low) / (high - low)).clamp(0., 1.)
}

/// Adds up the bins from one edge to the other. Each bin covers half a unit to
/// each side, and the low bands are narrower than one.
fn between(power: &[f32], from: f32, to: f32) -> f32 {
    let (first, last) = ((from + 0.5) as usize, (to + 0.5) as usize);
    let bins = power.iter().enumerate().take(last + 1).skip(first);
    bins.map(|(i, power)| {
        let (start, end) = (i as f32 - 0.5, i as f32 + 0.5);
        power * (to.min(end) - from.max(start)).max(0.)
    })
    .sum()
}

/// Fourier transform in place. The length is a power of two.
fn transform(real: &mut [f32], imaginary: &mut [f32]) {
    let count = real.len();
    let mut j = 0;
    for i in 1..count {
        let mut bit = count >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            real.swap(i, j);
            imaginary.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= count {
        let half = size / 2;
        for k in 0..half {
            let (sin, cos) = (-TAU * k as f32 / size as f32).sin_cos();
            for a in (k..count).step_by(size) {
                let b = a + half;
                let re = real[b] * cos - imaginary[b] * sin;
                let im = real[b] * sin + imaginary[b] * cos;
                (real[b], imaginary[b]) = (real[a] - re, imaginary[a] - im);
                (real[a], imaginary[a]) = (real[a] + re, imaginary[a] + im);
            }
        }
        size *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(33);

    /// After a second of this tone.
    fn heard(hertz: f32, loud: f32) -> (Analyzer, Spectrum) {
        let mut analyzer = Analyzer::new(48_000);
        let mut last = Spectrum::default();
        for i in 0..48_000 {
            analyzer.push(loud * (TAU * hertz * i as f32 / 48_000.).sin());
            if i % 1600 == 1599 {
                last = analyzer.frame(FRAME, true);
            }
        }
        (analyzer, last)
    }

    fn band(hertz: f32) -> usize {
        ((hertz / LOW).ln() / (HIGH / LOW).ln() * BANDS as f32) as usize
    }

    #[test]
    fn a_tone_stands_out_in_its_band() {
        for hertz in [110., 440., 2_000., 9_000.] {
            let (_, spectrum) = heard(hertz, 0.1);
            let bands = spectrum.bands;
            let loudest = (0..BANDS).max_by(|a, b| bands[*a].total_cmp(&bands[*b]));
            assert!(loudest.unwrap().abs_diff(band(hertz)) <= 1, "{hertz} Hz");
            let far = (0..BANDS).filter(|i| i.abs_diff(band(hertz)) > 12);
            assert!(far.map(|i| bands[i]).all(|v| v < 0.05), "{hertz} Hz");
        }
    }

    #[test]
    fn a_louder_sound_is_higher() {
        let (_, soft) = heard(1_000., 0.01);
        let (_, loud) = heard(1_000., 1.);
        assert!(soft.level() > 0. && soft.level() < 50.);
        assert!(loud.level() > 99.);
        let at = band(1_000.);
        assert!(soft.bands[at] < loud.bands[at]);
    }

    #[test]
    fn silence_takes_the_bars_to_exactly_zero() {
        let (mut analyzer, loud) = heard(440., 1.);
        let next = analyzer.frame(FRAME, false);
        assert!(next.level() > 0. && next.level() < loud.level());
        for _ in 0..20 {
            analyzer.frame(FRAME, false);
        }
        assert_eq!(analyzer.frame(FRAME, false), Spectrum::default());
        // Silence that does arrive as samples is the same.
        assert_eq!(heard(440., 0.).1, Spectrum::default());
    }
}
