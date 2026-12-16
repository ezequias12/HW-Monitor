//! What a widget looks like at one moment: a flat list of shapes in logical
//! pixels. It is compared with the previous one to decide whether to repaint.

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
        fill: Rgba,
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
}
