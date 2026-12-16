//! From samples of sound to the height of some bars. Only arithmetic.

/// Bands, from low to high.
pub const BANDS: usize = 64;

/// What the bars of a widget show.
#[derive(Clone, Debug, PartialEq)]
pub struct Spectrum {
    /// From 0 to 1.
    pub bands: [f32; BANDS],
    /// From 0 to 1.
    pub loudness: f32,
}

impl Default for Spectrum {
    fn default() -> Self {
        Self {
            bands: [0.; BANDS],
            loudness: 0.,
        }
    }
}

impl Spectrum {
    /// From 0 to 100.
    pub fn level(&self) -> f32 {
        self.loudness * 100.
    }
}

/// Turns sound into a `Spectrum`, a moment at a time.
pub struct Analyzer {}

impl Analyzer {
    /// `rate` is the number of samples per second.
    pub fn new(_rate: u32) -> Self {
        Self {}
    }

    /// One more sample, with both channels mixed, between -1 and 1.
    pub fn push(&mut self, _sample: f32) {}

    /// What to show now, `elapsed` after the previous one. Without `sound` the
    /// latest samples no longer count and the bars only fall.
    pub fn frame(&mut self, _elapsed: std::time::Duration, _sound: bool) -> Spectrum {
        Spectrum::default()
    }
}
