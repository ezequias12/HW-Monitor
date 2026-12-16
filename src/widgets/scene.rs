//! What a widget looks like at one moment: a flat list of shapes in logical
//! pixels. It is compared with the previous one to decide whether to repaint.
use super::skin::Fit;
use std::path::PathBuf;

/// Straight alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub [u8; 4]);

/// Position and size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    pub family: String,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Figure {
    Box {
        area: Area,
        radius: f32,
        fill: Option<Rgba>,
        /// Drawn inside the area, so that it is never cut.
        border: Option<(Rgba, f32)>,
        /// Only what falls in here is drawn. Bars use it to keep the round
        /// corners of the whole bar.
        clip: Option<Area>,
    },
    /// Without a width the text is a single line that starts, is centred or
    /// ends at `area.x`. With one it is cut with an ellipsis.
    Text {
        area: Area,
        text: String,
        font: Font,
        color: Rgba,
        align: Align,
    },
    /// Open lines in logical pixels, already placed.
    Path {
        lines: Vec<Vec<[f32; 2]>>,
        color: Rgba,
        width: f32,
        /// Colour of the space between each line and this height.
        fill: Option<(Rgba, f32)>,
    },
    /// Without a width and height it has the size of the file.
    Image {
        area: Area,
        file: PathBuf,
        opacity: f32,
        fit: Fit,
    },
}

/// Colours of the levels, the same as in the panel.
pub const HIGH: Rgba = Rgba([245, 165, 36, 255]);
pub const CRITICAL: Rgba = Rgba([255, 99, 105, 255]);
