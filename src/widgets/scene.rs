//! What a widget looks like at one moment: a flat list of shapes in logical
//! pixels. It is compared with the previous one to decide whether to repaint.
use super::{
    motion::Motion,
    outline::Outline,
    skin::{Direction, Fit, Gauge, Hand, Ink, Meter, Shape, Skin},
    value::Data,
    wallpaper::Wall,
};
use crate::{
    metrics::Metric,
    settings::Level,
    sources::{music::Cover, spectrum::BANDS},
    view,
};
use std::{path::PathBuf, sync::Arc};

/// Straight alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub [u8; 4]);

pub const MAX_STOPS: usize = 6;

/// Colours that blend into each other across the area of a figure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gradient {
    /// Degrees clockwise: 0 goes to the right and 90 goes down. `None` goes from
    /// the centre to the edges.
    pub angle: Option<f32>,
    /// Position, from 0 to 1, and colour.
    pub stops: [Option<(f32, Rgba)>; MAX_STOPS],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Solid(Rgba),
    Gradient(Gradient),
}

impl From<Rgba> for Paint {
    fn from(color: Rgba) -> Self {
        Self::Solid(color)
    }
}

impl Paint {
    pub fn visible(&self) -> bool {
        match self {
            Self::Solid(color) => color.0[3] > 0,
            Self::Gradient(g) => g.stops.iter().flatten().any(|(_, color)| color.0[3] > 0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub color: Rgba,
    /// How far it fades, in logical pixels.
    pub blur: f32,
    pub offset: [f32; 2],
}

/// What is done to a meter as a whole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// Only what falls in here is drawn, and the radius of its corners.
    pub clip: Option<(Area, f32)>,
    pub blur: f32,
    /// Around whatever is drawn, such as the glyphs of a text.
    pub outline: Option<(Rgba, f32)>,
    pub shadow: Option<Shadow>,
}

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
        fill: Option<Paint>,
        /// Drawn inside the area, so that it is never cut.
        border: Option<(Paint, f32)>,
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
        color: Paint,
        align: Align,
        /// Top, middle or bottom of the line at `area.y`; inside `area.h` when it has one.
        valign: Align,
        /// Continues on the next line instead of being cut at the width.
        wrap: bool,
    },
    /// Open lines in logical pixels, already placed.
    Path {
        /// What a gradient spans.
        area: Area,
        lines: Vec<Vec<[f32; 2]>>,
        color: Paint,
        width: f32,
        /// The ends are round instead of flat. The joins are always round.
        round: bool,
        /// Colour of the space between each line and this height.
        fill: Option<(Paint, f32)>,
    },
    /// Part of the largest circle that fits in the centre of the area. The
    /// stroke is inside.
    Arc {
        area: Area,
        /// Degrees clockwise from the top.
        start: f32,
        /// Negative when it goes counterclockwise.
        sweep: f32,
        width: f32,
        color: Paint,
        round: bool,
    },
    Columns {
        /// What a gradient spans.
        area: Area,
        columns: Vec<Area>,
        radius: f32,
        color: Paint,
    },
    Outline {
        /// What a gradient spans.
        area: Area,
        /// Where the origin of the outline goes.
        at: [f32; 2],
        outline: Arc<Outline>,
        fill: Option<Paint>,
        stroke: Option<(Paint, f32)>,
    },
    /// An image that turns around one of its points.
    Needle {
        /// Where that point goes.
        centre: [f32; 2],
        file: PathBuf,
        /// In pixels of the image. Its centre if it is missing.
        pivot: Option<[f32; 2]>,
        zoom: f32,
        /// Degrees clockwise from how it comes in the file.
        angle: f32,
    },
    /// Without a width and height it has the size of the file.
    Image {
        area: Area,
        file: PathBuf,
        opacity: f32,
        fit: Fit,
        /// From a slideshow: it is made smaller and forgotten soon.
        slide: bool,
    },
    /// An image that comes from a player. Nothing is drawn if it is not valid.
    Cover {
        area: Area,
        cover: Arc<Cover>,
        opacity: f32,
        fit: Fit,
    },
    /// The part of the desktop background that is behind the area, blurred
    /// and with its saturation multiplied.
    Backdrop {
        area: Area,
        radius: f32,
        /// How far the blur spreads, in logical pixels.
        frost: f32,
        saturation: f32,
        /// How wide the edge that bends the background is, in logical pixels.
        refract: f32,
        behind: Behind,
    },
    /// Others, with something done to them as a whole.
    Styled { figures: Vec<Figure>, look: Look },
}

/// What is behind a widget on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Behind {
    pub wall: Arc<Wall>,
    /// Where the top left corner of the widget is, in physical pixels from
    /// the top left corner of the monitor of the wall.
    pub origin: [f32; 2],
}

/// Gives the backdrops of these figures what is behind their widget now, after
/// it moved or the background changed. Returns whether any of them changed.
pub fn shift(figures: &mut [Figure], now: &Behind) -> bool {
    let mut changed = false;
    for figure in figures {
        match figure {
            Figure::Backdrop { behind, .. } if behind != now => {
                behind.clone_from(now);
                changed = true;
            }
            Figure::Styled { figures, .. } => changed |= shift(figures, now),
            _ => {}
        }
    }
    changed
}

/// Colours of the levels, the same as in the panel.
pub const HIGH: Rgba = Rgba([245, 165, 36, 255]);
pub const CRITICAL: Rgba = Rgba([255, 99, 105, 255]);

/// What the skin looks like with this data. Backdrops need to know what is
/// `behind` the widget: without it they are left out.
/// The photo of a slideshow for this moment. It depends only on the clock, so
/// every widget with the same folder and pace shows the same one.
fn slide(files: &[PathBuf], every: u32, seconds: u64) -> Option<&PathBuf> {
    let turn = seconds / u64::from(every.max(1));
    files.get(usize::try_from(turn % files.len().max(1) as u64).ok()?)
}

pub fn build(
    skin: &Skin,
    data: &Data,
    motion: &mut Motion,
    behind: Option<&Behind>,
) -> Vec<Figure> {
    let mut figures = Vec::with_capacity(skin.meters.len());
    let meters = skin.meters.iter().enumerate();
    for (index, meter) in meters.filter(|(_, m)| m.shown(data)) {
        let mut part = |gauge: &Gauge, circle| part_of(gauge, data, (index, circle), motion);
        if meter.look == Look::default() {
            shape(meter, data, &mut part, behind, &mut figures);
            continue;
        }
        let mut own = Vec::new();
        shape(meter, data, &mut part, behind, &mut own);
        if !own.is_empty() {
            figures.push(Figure::Styled {
                figures: own,
                look: meter.look,
            });
        }
    }
    figures
}

/// `part` gives the one of a gauge that is full, see `part_of`.
fn shape(
    meter: &Meter,
    data: &Data,
    part: &mut impl FnMut(&Gauge, bool) -> Option<f32>,
    behind: Option<&Behind>,
    figures: &mut Vec<Figure>,
) {
    let area = meter.area;
    match &meter.shape {
        Shape::Text {
            text,
            font,
            color,
            align,
            valign,
            wrap,
        } => {
            let text = text.render(data).replace('\t', "  ");
            if !text.is_empty()
                && let Some(color) = visible(*color, data)
            {
                figures.push(Figure::Text {
                    area,
                    text,
                    font: font.clone(),
                    color,
                    align: *align,
                    valign: *valign,
                    wrap: *wrap,
                });
            }
        }
        Shape::Box {
            fill,
            radius,
            border,
        } => {
            let fill = fill.and_then(|ink| visible(ink, data));
            let border = border
                .filter(|(_, width)| *width > 0.)
                .and_then(|(ink, width)| Some((visible(ink, data)?, width)));
            if fill.is_some() || border.is_some() {
                figures.push(Figure::Box {
                    area,
                    radius: *radius,
                    fill,
                    border,
                    clip: None,
                });
            }
        }
        Shape::Bar {
            source,
            color,
            back,
            radius,
            direction,
        } => {
            let whole = |color, clip| Figure::Box {
                area,
                radius: *radius,
                fill: Some(color),
                border: None,
                clip,
            };
            if let Some(back) = back.and_then(|ink| visible(ink, data)) {
                figures.push(whole(back, None));
            }
            let filled = part(source, false).and_then(|t| filled(area, *direction, t));
            if let Some(clip) = filled
                && let Some(color) = visible(*color, data)
            {
                figures.push(whole(color, (clip != area).then_some(clip)));
            }
        }
        Shape::Line {
            source,
            color,
            width,
            fill,
        } => {
            let color = resolve(*color, data);
            let fill = fill.and_then(|ink| visible(ink, data));
            if fill.is_none() && (!color.visible() || *width <= 0.) {
                return;
            }
            let lines = curve(area, *width, *source, data);
            if !lines.is_empty() {
                figures.push(Figure::Path {
                    area,
                    lines,
                    color,
                    width: *width,
                    round: true,
                    fill: fill.map(|color| (color, area.y + area.h)),
                });
            }
        }
        Shape::Ring {
            source,
            width,
            color,
            back,
            start,
            sweep,
            round,
        } => {
            let arc = |color, sweep| Figure::Arc {
                area,
                start: *start,
                sweep,
                width: *width,
                color,
                round: *round,
            };
            if let Some(back) = back.and_then(|ink| visible(ink, data)) {
                figures.push(arc(back, *sweep));
            }
            // The outer edge is the part that moves the most.
            let radius = area.w.min(area.h) / 2.;
            let filled = part(source, false).map(|t| turned(*sweep, t, radius));
            if let Some(filled) = filled.filter(|sweep| *sweep != 0.)
                && let Some(color) = visible(*color, data)
            {
                figures.push(arc(color, filled));
            }
        }
        Shape::Histogram {
            source,
            bars,
            gap,
            color,
            radius,
        } => {
            if let Some(color) = visible(*color, data) {
                let columns = columns(area, *bars, *gap, *source, data);
                if !columns.is_empty() {
                    figures.push(Figure::Columns {
                        area,
                        columns,
                        radius: *radius,
                        color,
                    });
                }
            }
        }
        Shape::Needle {
            source,
            start,
            sweep,
            hand,
        } => {
            if let Some(t) = part(source, sweep.abs() == 360.) {
                let angle = |radius| start + turned(*sweep, t, radius);
                figures.extend(needle(area, hand, angle, data));
            }
        }
        Shape::Outline {
            outline,
            fill,
            stroke,
        } => {
            let fill = fill.and_then(|ink| visible(ink, data));
            let stroke = stroke
                .filter(|(_, width)| *width > 0.)
                .and_then(|(ink, width)| Some((visible(ink, data)?, width)));
            if fill.is_some() || stroke.is_some() {
                let bounds = outline.bounds();
                figures.push(Figure::Outline {
                    area: if area.w > 0. && area.h > 0. {
                        area
                    } else {
                        Area {
                            x: area.x + bounds.x,
                            y: area.y + bounds.y,
                            ..bounds
                        }
                    },
                    at: [area.x, area.y],
                    outline: outline.clone(),
                    fill,
                    stroke,
                });
            }
        }
        Shape::Image { file, opacity, fit } => figures.push(Figure::Image {
            area,
            file: file.clone(),
            opacity: *opacity,
            fit: *fit,
            slide: false,
        }),
        Shape::Slides {
            files,
            every,
            opacity,
            fit,
            ..
        } => figures.extend(
            slide(files, *every, data.clock.seconds()).map(|file| Figure::Image {
                area,
                file: file.clone(),
                opacity: *opacity,
                fit: *fit,
                slide: true,
            }),
        ),
        Shape::Cover { opacity, fit } => {
            let cover = data.live.music.cover.clone();
            figures.extend(cover.map(|cover| Figure::Cover {
                area,
                cover,
                opacity: *opacity,
                fit: *fit,
            }));
        }
        Shape::Spectrum {
            bars,
            gap,
            color,
            radius,
        } => {
            if let Some(color) = visible(*color, data) {
                figures.push(Figure::Columns {
                    area,
                    columns: spectrum(area, *bars, *gap, &data.live.spectrum.bands),
                    radius: *radius,
                    color,
                });
            }
        }
        Shape::Backdrop {
            radius,
            frost,
            saturation,
            refract,
        } => figures.extend(behind.map(|behind| Figure::Backdrop {
            area,
            radius: *radius,
            frost: *frost,
            saturation: *saturation,
            refract: *refract,
            behind: behind.clone(),
        })),
    }
}

fn resolve(ink: Ink, data: &Data) -> Paint {
    let (metric, normal) = match ink {
        Ink::Fixed(color) => return color.into(),
        Ink::Blend(gradient) => return Paint::Gradient(gradient),
        Ink::Level(metric, normal) => (metric, normal),
    };
    let reading = &data.state.readings[metric];
    let Rgba([r, g, b, _]) = match data.settings.thresholds.level(metric, reading) {
        Level::High => HIGH,
        Level::Critical => CRITICAL,
        Level::None | Level::Normal => return normal.into(),
    };
    // A soft fill stays soft. A fully transparent one is different: it means
    // "only show the warning", which would never be seen with its alpha.
    let alpha = match normal.0[3] {
        0 => 255,
        alpha => alpha,
    };
    Rgba([r, g, b, alpha]).into()
}

/// The colour, unless it is fully transparent.
fn visible(ink: Ink, data: &Data) -> Option<Paint> {
    Some(resolve(ink, data)).filter(Paint::visible)
}

/// Where a datum falls between its limits, from 0 to 1. The meter is told by its
/// position and whether it goes all the way around.
fn part_of(
    gauge: &Gauge,
    data: &Data,
    (index, circle): (usize, bool),
    motion: &mut Motion,
) -> Option<f32> {
    let Some(value) = gauge.source.value(data) else {
        motion.lose(index);
        return None;
    };
    let t = ((value - gauge.min) / (gauge.max - gauge.min)).clamp(0., 1.) as f32;
    Some(if gauge.smooth {
        motion.follow(index, t, circle)
    } else {
        t
    })
}

/// This part of a turn, in degrees. It is rounded like `filled`, to half a pixel
/// at this distance from the centre.
fn turned(sweep: f32, t: f32, radius: f32) -> f32 {
    let step = (0.5 / radius.max(1.)).to_degrees();
    let angle = (sweep * t / step).round() * step;
    // The rounding may also go further than the end.
    if t >= 1. || angle.abs() >= sweep.abs() {
        return sweep;
    }
    angle
}

/// `angle` gives the one of a needle that reaches this far.
fn needle(area: Area, hand: &Hand, angle: impl Fn(f32) -> f32, data: &Data) -> Option<Figure> {
    let centre = [area.x + area.w / 2., area.y + area.h / 2.];
    match hand {
        Hand::Line {
            length,
            tail,
            width,
            color,
            round,
        } => {
            let length = length.unwrap_or(area.w.min(area.h) / 2.);
            if *width <= 0. || length + tail <= 0. {
                return None;
            }
            let (sin, cos) = angle(length.max(*tail)).to_radians().sin_cos();
            let at = |far: f32| [centre[0] + sin * far, centre[1] - cos * far];
            Some(Figure::Path {
                area,
                lines: vec![vec![at(-tail), at(length)]],
                color: visible(*color, data)?,
                width: *width,
                round: *round,
                fill: None,
            })
        }
        Hand::Image { file, pivot, zoom } => Some(Figure::Needle {
            centre,
            file: file.clone(),
            pivot: *pivot,
            zoom: *zoom,
            // The size of the image is not known here. It is meant to stay
            // within the area, and this is at least that far.
            angle: angle(area.w.max(area.h)),
        }),
    }
}

/// The part of a bar that is full, `t` being between 0 and 1. The whole area
/// when it is complete and nothing when it is empty.
fn filled(area: Area, direction: Direction, t: f32) -> Option<Area> {
    let whole = match direction {
        Direction::Right | Direction::Left => area.w,
        Direction::Up | Direction::Down => area.h,
    };
    // Half pixels, so that changes nobody can see do not cause a repaint.
    let length = (whole * t * 2.).round() / 2.;
    // `t` is checked too because the rounding may shorten a complete bar.
    if t >= 1. || (length > 0. && length >= whole) {
        return Some(area);
    }
    (length > 0.).then_some(match direction {
        Direction::Right => Area { w: length, ..area },
        Direction::Left => Area {
            x: area.x + area.w - length,
            w: length,
            ..area
        },
        Direction::Up => Area {
            y: area.y + area.h - length,
            h: length,
            ..area
        },
        Direction::Down => Area { h: length, ..area },
    })
}

/// The last minute of a metric, scaled to the area.
fn curve(area: Area, width: f32, metric: Metric, data: &Data) -> Vec<Vec<[f32; 2]>> {
    // Half of the stroke falls outside the points: keep it within the area.
    let margin = width.min(area.h) / 2.;
    let height = area.h - margin * 2.;
    let mut lines: Vec<Vec<[f32; 2]>> = Vec::new();
    for point in view::points(
        &data.state.history[metric],
        metric.kind(),
        data.settings.interval_ms,
        data.now,
    ) {
        let place = [
            area.x + point.x / 600. * area.w,
            area.y + margin + point.y / 100. * height,
        ];
        match lines.last_mut() {
            Some(line) if point.joined => line.push(place),
            _ => lines.push(vec![place]),
        }
    }
    lines.retain(|line| line.len() > 1);
    lines
}

/// The last minute of a metric in intervals of the same length, aligned to the
/// bottom. The ones without samples are left out.
fn columns(area: Area, bars: u16, gap: f32, metric: Metric, data: &Data) -> Vec<Area> {
    let count = f32::from(bars);
    let mut tops: Vec<Option<f32>> = vec![None; bars.into()];
    for point in view::points(
        &data.state.history[metric],
        metric.kind(),
        data.settings.interval_ms,
        data.now,
    ) {
        // The edge between two intervals belongs to the older one, so that
        // regular samples are shared out evenly.
        let i = (point.x * count / 600.).ceil() as usize;
        let top = &mut tops[i.clamp(1, bars.into()) - 1];
        *top = Some(top.map_or(point.y, |y| y.min(point.y)));
    }
    let column = column(area, bars, gap);
    let tops = tops.into_iter().enumerate();
    tops.filter_map(|(i, top)| Some(column(i, (100. - top?) / 100.)))
        .collect()
}

/// Gives the area of each one of these bars from the part of it that is full.
fn column(area: Area, bars: u16, gap: f32) -> impl Fn(usize, f32) -> Area {
    let count = f32::from(bars);
    // With a gap that takes everything the columns would disappear.
    let gap = gap.min((area.w - count / 2.).max(0.) / (count - 1.));
    let width = (area.w - gap * (count - 1.)) / count;
    move |i, part| {
        // Even a zero is seen, which tells it apart from a missing sample.
        let height = (part * area.h).max(1.).min(area.h);
        Area {
            x: area.x + i as f32 * (width + gap),
            y: area.y + area.h - height,
            w: width,
            h: height,
        }
    }
}

/// Each bar shows the loudest of its bands.
fn spectrum(area: Area, bars: u16, gap: f32, bands: &[f32; BANDS]) -> Vec<Area> {
    let count = usize::from(bars);
    let column = column(area, bars, gap);
    (0..count)
        .map(|i| {
            let own = &bands[i * BANDS / count..((i + 1) * BANDS).div_ceil(count)];
            // A tenth of a pixel is not worth a new drawing.
            let part = own.iter().copied().fold(0., f32::max);
            column(i, (part * area.h * 2.).round() / 2. / area.h)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        metrics::Reading,
        settings::Settings,
        sources::Live,
        state::{History, State},
        widgets::{
            expr::Expr,
            value::{Clock, Key, Template},
        },
    };
    use std::time::{Duration, Instant};

    const WHITE: Rgba = Rgba([255; 4]);

    #[test]
    fn each_bar_shows_the_loudest_of_its_bands() {
        let area = Area {
            x: 0.,
            y: 0.,
            w: 40.,
            h: 10.,
        };
        let mut bands = [0.; BANDS];
        (bands[0], bands[31], bands[63]) = (0.2, 1., 0.5);
        let heights = |bars| -> Vec<f32> {
            let columns = spectrum(area, bars, 0., &bands);
            columns.iter().map(|c| c.h).collect()
        };
        assert_eq!(heights(2), [10., 5.]);
        assert_eq!(heights(4), [2., 10., 1., 5.]);
        assert_eq!(heights(64)[31..33], [10., 1.]);
        // Every band is in some bar even if they cannot be shared evenly.
        assert_eq!(heights(3), [2., 10., 5.]);
    }
    const BACK: Rgba = Rgba([40, 40, 40, 255]);
    const CLEAR: Rgba = Rgba([0; 4]);
    const AREA: Area = Area {
        x: 10.,
        y: 20.,
        w: 100.,
        h: 10.,
    };

    fn skin(shapes: Vec<Shape>) -> Skin {
        Skin {
            name: "Test".into(),
            author: String::new(),
            license: String::new(),
            description: String::new(),
            category: String::new(),
            source: String::new(),
            tokens: false,
            themed: false,
            light: false,
            size: [200., 100.],
            vars: Vec::new(),
            meters: shapes
                .into_iter()
                .map(|shape| Meter {
                    area: AREA,
                    shape,
                    click: None,
                    show: None,
                    look: Look::default(),
                })
                .collect(),
            fonts: Vec::new(),
        }
    }

    fn build_at(state: &State, now: Instant, shapes: Vec<Shape>) -> Vec<Figure> {
        build_skin(state, now, &skin(shapes))
    }

    fn build_skin(state: &State, now: Instant, skin: &Skin) -> Vec<Figure> {
        build_behind(state, now, skin, None)
    }

    fn build_behind(
        state: &State,
        now: Instant,
        skin: &Skin,
        behind: Option<&Behind>,
    ) -> Vec<Figure> {
        let clock = Clock {
            year: 2026,
            month: 12,
            day: 15,
            weekday: 2,
            hour: 14,
            minute: 5,
            second: 9,
            millisecond: 0,
        };
        build(
            skin,
            &Data {
                state,
                settings: &Settings::default(),
                live: &Live::default(),
                clock,
                power: crate::widgets::value::Power::default(),
                now,
            },
            &mut Motion::default(),
            behind,
        )
    }

    #[test]
    fn backdrops_show_what_is_behind_and_follow_the_widget() {
        let glass = Shape::Backdrop {
            radius: 28.,
            frost: 30.,
            saturation: 1.8,
            refract: 12.,
        };
        // Without knowing what is behind there is nothing to draw.
        assert!(show(&State::new(), glass.clone()).is_empty());
        let behind = Behind {
            wall: Arc::new(Wall::sample(false)),
            origin: [100., 50.],
        };
        let skin = skin(vec![
            glass,
            Shape::Box {
                fill: Some(Ink::Fixed(WHITE)),
                radius: 0.,
                border: None,
            },
        ]);
        let mut figures = build_behind(&State::new(), Instant::now(), &skin, Some(&behind));
        let backdrop = Figure::Backdrop {
            area: AREA,
            radius: 28.,
            frost: 30.,
            saturation: 1.8,
            refract: 12.,
            behind: behind.clone(),
        };
        assert_eq!(figures[0], backdrop);
        assert_eq!(figures.len(), 2);
        // Moving the widget moves only what is behind it, inside styles too.
        let mut styled = vec![Figure::Styled {
            figures: figures.clone(),
            look: Look::default(),
        }];
        let moved = Behind {
            origin: [140., 60.],
            ..behind
        };
        assert!(shift(&mut figures, &moved));
        assert!(!shift(&mut figures, &moved));
        let Figure::Backdrop { behind: now, .. } = &figures[0] else {
            panic!("{figures:?}");
        };
        assert_eq!(*now, moved);
        // Another background is also taken.
        let lit = Behind {
            wall: Arc::new(Wall::sample(true)),
            ..moved.clone()
        };
        let mut lit_figures = figures.clone();
        assert!(shift(&mut lit_figures, &lit));
        assert!(shift(&mut styled, &moved));
        assert_eq!(
            styled[0],
            Figure::Styled {
                figures,
                look: Look::default(),
            }
        );
    }

    fn show(state: &State, shape: Shape) -> Vec<Figure> {
        build_at(state, Instant::now(), vec![shape])
    }

    fn loaded(load: f64) -> State {
        let mut state = State::new();
        state.readings[Metric::CpuLoad] = Reading::Value(load);
        state
    }

    fn filled_box(fill: Ink) -> Shape {
        Shape::Box {
            fill: Some(fill),
            radius: 3.,
            border: None,
        }
    }

    fn text(template: &str, color: Rgba) -> Shape {
        Shape::Text {
            text: Template::parse(template).unwrap(),
            font: Font {
                family: "Geist Mono".into(),
                size: 13.,
                weight: 400,
                italic: false,
            },
            color: Ink::Fixed(color),
            align: Align::Start,
            valign: Align::Start,
            wrap: false,
        }
    }

    fn bar(direction: Direction) -> Shape {
        Shape::Bar {
            source: Gauge {
                source: Key::Metric(Metric::CpuLoad).into(),
                min: 0.,
                max: 100.,
                smooth: false,
            },
            color: Ink::Fixed(WHITE),
            back: Some(Ink::Fixed(BACK)),
            radius: 5.,
            direction,
        }
    }

    /// One piece of a bar.
    fn part(color: Rgba, clip: Option<Area>) -> Figure {
        Figure::Box {
            area: AREA,
            radius: 5.,
            fill: Some(color.into()),
            border: None,
            clip,
        }
    }

    fn line(color: Rgba, fill: Option<Rgba>) -> Shape {
        Shape::Line {
            source: Metric::CpuLoad,
            color: Ink::Fixed(color),
            width: 2.,
            fill: fill.map(Ink::Fixed),
        }
    }

    /// Samples as seconds of age and value.
    fn recorded(now: Instant, samples: &[(u64, f32)]) -> State {
        let mut state = State::new();
        state.history[Metric::CpuLoad] = samples
            .iter()
            .map(|&(age, v)| (now - Duration::from_secs(age), v))
            .collect::<History>();
        state
    }

    fn assert_point([x, y]: [f32; 2], expected: [f32; 2]) {
        assert!((x - expected[0]).abs() < 0.01, "x {x} != {}", expected[0]);
        assert!((y - expected[1]).abs() < 0.01, "y {y} != {}", expected[1]);
    }

    #[test]
    fn level_colours_follow_the_thresholds_and_keep_the_alpha() {
        let soft = |Rgba([r, g, b, _])| Rgba([r, g, b, 0x80]);
        for (load, normal, expected) in [
            (50., WHITE, WHITE),
            (75., WHITE, HIGH),
            (95., WHITE, CRITICAL),
            (50., soft(WHITE), soft(WHITE)),
            (95., soft(WHITE), soft(CRITICAL)),
            (95., CLEAR, CRITICAL),
        ] {
            let figures = show(
                &loaded(load),
                filled_box(Ink::Level(Metric::CpuLoad, normal)),
            );
            let [Figure::Box { fill, .. }] = &figures[..] else {
                panic!("{figures:?}");
            };
            assert_eq!(*fill, Some(expected.into()), "{load}");
        }
        let missing = filled_box(Ink::Level(Metric::CpuLoad, WHITE));
        assert_eq!(
            show(&State::new(), missing),
            show(&State::new(), filled_box(Ink::Fixed(WHITE)))
        );
    }

    #[test]
    fn invisible_shapes_give_no_figure() {
        let state = loaded(50.);
        assert_eq!(show(&state, filled_box(Ink::Fixed(CLEAR))), []);
        let level = filled_box(Ink::Level(Metric::CpuLoad, CLEAR));
        assert_eq!(show(&state, level), []);
        assert_eq!(show(&state, text("a", CLEAR)), []);
        let outline = |color, width| Shape::Box {
            fill: None,
            radius: 0.,
            border: Some((Ink::Fixed(color), width)),
        };
        assert_eq!(show(&state, outline(CLEAR, 1.)), []);
        assert_eq!(show(&state, outline(WHITE, 0.)), []);
        assert_eq!(show(&state, outline(WHITE, 1.)).len(), 1);
    }

    #[test]
    fn bars_fill_in_their_direction() {
        for (direction, clip) in [
            (Direction::Right, Area { w: 25., ..AREA }),
            (
                Direction::Left,
                Area {
                    x: 85.,
                    w: 25.,
                    ..AREA
                },
            ),
            (
                Direction::Up,
                Area {
                    y: 27.5,
                    h: 2.5,
                    ..AREA
                },
            ),
            (Direction::Down, Area { h: 2.5, ..AREA }),
        ] {
            assert_eq!(
                show(&loaded(25.), bar(direction)),
                [part(BACK, None), part(WHITE, Some(clip))],
                "{direction:?}"
            );
        }
    }

    #[test]
    fn empty_and_full_bars_are_not_clipped() {
        let right = || bar(Direction::Right);
        for state in [State::new(), loaded(0.), loaded(-5.)] {
            assert_eq!(show(&state, right()), [part(BACK, None)]);
        }
        for state in [loaded(100.), loaded(140.)] {
            assert_eq!(show(&state, right()), [part(BACK, None), part(WHITE, None)]);
        }
    }

    #[test]
    fn bars_follow_a_calculation() {
        let calculated = |text| {
            let mut shape = bar(Direction::Right);
            if let Shape::Bar { source, .. } = &mut shape {
                source.source = Expr::parse(text).unwrap();
            }
            shape
        };
        assert_eq!(
            show(&loaded(25.), calculated("cpu.load * 2")),
            show(&loaded(50.), bar(Direction::Right))
        );
        assert_eq!(
            show(&loaded(25.), calculated("cpu.load / 0")),
            [part(BACK, None)]
        );
    }

    #[test]
    fn meters_are_drawn_only_while_their_condition_holds() {
        let mut skin = skin(vec![text("a", WHITE), text("b", WHITE)]);
        skin.meters[0].show = Some(Expr::parse("cpu.load > 80").unwrap());
        let count = |state: &State, skin: &Skin| build_skin(state, Instant::now(), skin).len();
        for (state, expected) in [(loaded(90.), 2), (loaded(80.), 1), (State::new(), 1)] {
            assert_eq!(count(&state, &skin), expected);
            // The same for the ones that are drawn apart.
            let mut blurred = skin.clone();
            blurred.meters[0].look.blur = 2.;
            assert_eq!(count(&state, &blurred), expected);
        }
        skin.meters[0].show = Some(Expr::parse("-cpu.load").unwrap());
        assert_eq!(count(&loaded(5.), &skin), 2);
    }

    #[test]
    fn bars_ignore_changes_below_half_a_pixel() {
        let at = |load| show(&loaded(load), bar(Direction::Right));
        assert_eq!(at(25.), at(25.1));
        assert_ne!(at(25.), at(25.5));
        // A length that is not a multiple of half a pixel is still complete.
        let odd = Area { w: 10.2, ..AREA };
        assert_eq!(filled(odd, Direction::Right, 1.), Some(odd));
        assert_eq!(filled(odd, Direction::Right, 0.001), None);
    }

    #[test]
    fn lines_break_on_gaps_and_drop_single_points() {
        let now = Instant::now();
        let state = recorded(now, &[(60, 0.), (59, 50.), (30, 50.), (1, 50.), (0, 100.)]);
        let figures = build_at(&state, now, vec![line(WHITE, Some(BACK))]);
        let [
            Figure::Path {
                lines, width, fill, ..
            },
        ] = &figures[..]
        else {
            panic!("{figures:?}");
        };
        assert_eq!(*width, 2.);
        assert_eq!(*fill, Some((BACK.into(), 30.)));
        // The one from 30 seconds ago is alone.
        assert_eq!(lines.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2]);
        // Half of the stroke, one pixel, is left above and below.
        assert_point(lines[0][0], [10., 29.]);
        assert_point(lines[0][1], [10. + 100. / 60., 25.]);
        assert_point(lines[1][1], [110., 21.]);
    }

    #[test]
    fn lines_without_pieces_or_colour_give_no_figure() {
        let now = Instant::now();
        let draw = |state: &State, shape| build_at(state, now, vec![shape]);
        assert_eq!(draw(&State::new(), line(WHITE, None)), []);
        assert_eq!(draw(&recorded(now, &[(0, 5.)]), line(WHITE, None)), []);
        let state = recorded(now, &[(1, 5.), (0, 5.)]);
        assert_eq!(draw(&state, line(CLEAR, None)), []);
        assert_eq!(draw(&state, line(CLEAR, Some(BACK))).len(), 1);
    }

    fn load() -> Gauge {
        Gauge {
            source: Key::Metric(Metric::CpuLoad).into(),
            min: 0.,
            max: 100.,
            smooth: false,
        }
    }

    fn ring(start: f32, sweep: f32) -> Shape {
        Shape::Ring {
            source: load(),
            width: 2.,
            color: Ink::Fixed(WHITE),
            back: Some(Ink::Fixed(BACK)),
            start,
            sweep,
            round: true,
        }
    }

    /// Start and sweep of each arc.
    fn arcs(state: &State, shape: Shape) -> Vec<(f32, f32)> {
        let arc = |figure: &Figure| match figure {
            Figure::Arc { start, sweep, .. } => (*start, *sweep),
            other => panic!("expected an arc: {other:?}"),
        };
        show(state, shape).iter().map(arc).collect()
    }

    #[test]
    fn rings_fill_from_their_start() {
        for (start, sweep) in [(0., 360.), (-135., 270.), (90., -180.)] {
            let back = (start, sweep);
            let drawn = |state: State| arcs(&state, ring(start, sweep));
            for state in [State::new(), loaded(0.), loaded(-5.)] {
                assert_eq!(drawn(state), [back]);
            }
            for state in [loaded(100.), loaded(140.)] {
                assert_eq!(drawn(state), [back, back]);
            }
            let half = drawn(loaded(50.));
            assert_eq!((half.len(), half[1].0), (2, start));
            // With a radius of 5, half a pixel is less than 6 degrees.
            assert!((half[1].1 - sweep / 2.).abs() < 3., "{half:?}");
        }
        let mut plain = ring(0., 360.);
        if let Shape::Ring { back, .. } = &mut plain {
            *back = None;
        }
        assert_eq!(show(&State::new(), plain), []);
    }

    #[test]
    fn angles_ignore_changes_below_half_a_pixel() {
        // Half a pixel is 0.57 degrees.
        assert_eq!(turned(360., 0.25, 50.), turned(360., 0.2501, 50.));
        assert_ne!(turned(360., 0.25, 50.), turned(360., 0.252, 50.));
        assert_eq!(turned(-360., 0.0005, 50.), 0.);
        for sweep in [-360., -1., 0.1, 77.7] {
            assert_eq!(turned(sweep, 1., 33.), sweep);
            assert_eq!(turned(sweep, 0., 33.), 0.);
            for i in 0..100 {
                let angle = turned(sweep, i as f32 / 100., 33.);
                assert!(angle.abs() <= sweep.abs() && angle * sweep >= 0.);
            }
        }
        let at = |load| show(&loaded(load), ring(0., 360.));
        assert_eq!(at(25.), at(25.1));
        assert_ne!(at(25.), at(30.));
    }

    fn histogram(bars: u16, gap: f32, color: Rgba) -> Shape {
        Shape::Histogram {
            source: Metric::CpuLoad,
            bars,
            gap,
            color: Ink::Fixed(color),
            radius: 1.,
        }
    }

    #[test]
    fn histograms_have_a_column_for_each_interval_with_samples() {
        let now = Instant::now();
        let draw = |samples: &[(u64, f32)], shape| {
            let state = recorded(now, samples);
            match &build_at(&state, now, vec![shape])[..] {
                [] => Vec::new(),
                [Figure::Columns { area, columns, .. }] => {
                    assert_eq!(*area, AREA);
                    columns.clone()
                }
                other => panic!("{other:?}"),
            }
        };
        // Position, width and height of columns that end at the bottom.
        let near = |got: &[Area], expected: &[[f32; 3]]| {
            assert_eq!(got.len(), expected.len(), "{got:?}");
            for (a, &[x, w, h]) in got.iter().zip(expected) {
                assert_point([a.x, a.y], [x, 30. - h]);
                assert_point([a.w, a.h], [w, h]);
            }
        };
        // Six intervals of ten seconds. The oldest sample enters the first one.
        let samples = [
            (60, 0.),
            (25, 20.),
            (21, 50.),
            (20, 10.),
            (9, 100.),
            (0, 5.),
        ];
        let (width, pitch) = (80. / 6., 104. / 6.);
        near(
            &draw(&samples, histogram(6, 4., WHITE)),
            &[
                [10., width, 1.],
                [10. + 3. * pitch, width, 5.],
                [10. + 5. * pitch, width, 10.],
            ],
        );
        // The gap gives way so that the columns are seen.
        near(
            &draw(&[(60, 100.), (0, 100.)], histogram(2, 500., WHITE)),
            &[[10., 0.5, 10.], [109.5, 0.5, 10.]],
        );
        assert_eq!(draw(&[], histogram(6, 1., WHITE)), []);
        assert_eq!(draw(&[(61, 5.)], histogram(6, 1., WHITE)), []);
        assert_eq!(draw(&samples, histogram(6, 1., CLEAR)), []);
        // One sample for each second, one column for each sample.
        let samples: Vec<_> = (0..60).rev().map(|age| (age, 50.)).collect();
        assert_eq!(draw(&samples, histogram(60, 1., WHITE)).len(), 60);
    }

    fn hand(length: Option<f32>, tail: f32, width: f32) -> Shape {
        Shape::Needle {
            source: load(),
            start: -90.,
            sweep: 180.,
            hand: Hand::Line {
                length,
                tail,
                width,
                color: Ink::Fixed(WHITE),
                round: false,
            },
        }
    }

    #[test]
    fn needles_turn_around_the_centre_and_stop_at_the_ends() {
        for (load, tail, tip) in [
            (0., [63., 25.], [40., 25.]),
            (-50., [63., 25.], [40., 25.]),
            (50., [60., 28.], [60., 5.]),
            (100., [57., 25.], [80., 25.]),
            (500., [57., 25.], [80., 25.]),
        ] {
            let figures = show(&loaded(load), hand(Some(20.), 3., 2.));
            let [Figure::Path { lines, round, .. }] = &figures[..] else {
                panic!("{figures:?}");
            };
            assert!(!round);
            let [from, to] = lines[0][..] else {
                panic!("{lines:?}");
            };
            // The rounding moves them up to a quarter of a pixel.
            for (got, want) in [(from, tail), (to, tip)] {
                let far = (got[0] - want[0]).hypot(got[1] - want[1]);
                assert!(far < 0.26, "{load}: {got:?} != {want:?}");
            }
        }
        let figures = show(&loaded(100.), hand(None, 0., 2.));
        let [Figure::Path { lines, .. }] = &figures[..] else {
            panic!("{figures:?}");
        };
        assert_point(lines[0][1], [65., 25.]);
        assert_eq!(show(&State::new(), hand(None, 0., 2.)), []);
        assert_eq!(show(&loaded(5.), hand(None, 0., 0.)), []);
        assert_eq!(show(&loaded(5.), hand(Some(0.), 0., 2.)), []);
    }

    #[test]
    fn image_needles_give_their_angle() {
        let shape = || Shape::Needle {
            source: load(),
            start: 10.,
            sweep: -100.,
            hand: Hand::Image {
                file: "a.png".into(),
                pivot: None,
                zoom: 2.,
            },
        };
        assert_eq!(
            show(&loaded(100.), shape()),
            [Figure::Needle {
                centre: [60., 25.],
                file: "a.png".into(),
                pivot: None,
                zoom: 2.,
                angle: -90.,
            }]
        );
        assert_eq!(show(&State::new(), shape()), []);
    }

    #[test]
    fn outlines_span_their_size_or_their_bounds() {
        let path = Arc::new(Outline::parse("M1 2h5v6z").unwrap());
        let shape = |fill, width| Shape::Outline {
            outline: path.clone(),
            fill,
            stroke: Some((Ink::Fixed(WHITE), width)),
        };
        let state = State::new();
        let mut skin = skin(vec![shape(None, 1.)]);
        let bounds = Area {
            x: 11.,
            y: 22.,
            w: 5.,
            h: 6.,
        };
        for ([w, h], spanned) in [([100., 10.], AREA), ([0., 0.], bounds)] {
            skin.meters[0].area = Area { w, h, ..AREA };
            let figures = build_skin(&state, Instant::now(), &skin);
            let [
                Figure::Outline {
                    area, at, outline, ..
                },
            ] = &figures[..]
            else {
                panic!("{figures:?}");
            };
            assert_eq!((*at, *area), ([10., 20.], spanned));
            assert!(Arc::ptr_eq(outline, &path));
        }
        assert_eq!(show(&state, shape(None, 0.)), []);
        assert_eq!(show(&state, shape(Some(Ink::Fixed(CLEAR)), 0.)), []);
        assert_eq!(show(&state, shape(Some(Ink::Fixed(WHITE)), 0.)).len(), 1);
    }

    #[test]
    fn texts_replace_tabs_and_empty_ones_give_no_figure() {
        let state = State::new();
        assert_eq!(show(&state, text("", WHITE)), []);
        assert_eq!(show(&state, text("{cpu.load:unit}", WHITE)), []);
        let figures = show(&state, text("a\tb", WHITE));
        let [Figure::Text { text, .. }] = &figures[..] else {
            panic!("{figures:?}");
        };
        assert_eq!(text, "a  b");
    }

    #[test]
    fn slideshows_follow_the_clock() {
        let files: Vec<PathBuf> = ["a.png", "b.png", "c.png"].map(PathBuf::from).into();
        let at = |seconds| slide(&files, 10, seconds).map(|f| f.to_str().unwrap());
        assert_eq!(
            [at(0), at(9), at(10), at(25), at(30)],
            [
                Some("a.png"),
                Some("a.png"),
                Some("b.png"),
                Some("c.png"),
                Some("a.png")
            ]
        );
        assert_eq!(slide(&[], 10, 25), None);
        let show = |files: Vec<PathBuf>| {
            let shape = Shape::Slides {
                folder: "fotos".into(),
                files,
                every: 7,
                opacity: 0.5,
                fit: Fit::Cover,
            };
            build_at(&State::new(), Instant::now(), vec![shape])
        };
        // 63932940309 seconds at the test clock, so the turn is 9133277187.
        assert_eq!(
            show(files.clone()),
            [Figure::Image {
                area: AREA,
                file: "a.png".into(),
                opacity: 0.5,
                fit: Fit::Cover,
                slide: true,
            }]
        );
        assert!(show(Vec::new()).is_empty());
    }

    #[test]
    fn only_the_data_in_use_changes_the_result() {
        let now = Instant::now();
        let mut state = recorded(now, &[(1, 5.), (0, 25.)]);
        state.readings[Metric::CpuLoad] = Reading::Value(25.);
        let image = || Shape::Image {
            file: "a.png".into(),
            opacity: 0.5,
            fit: Fit::Cover,
        };
        let draw = |state: &State| {
            let shapes = vec![
                image(),
                filled_box(Ink::Level(Metric::CpuLoad, WHITE)),
                bar(Direction::Right),
                line(WHITE, None),
                text("{cpu.load}", WHITE),
            ];
            build_at(state, now, shapes)
        };
        let first = draw(&state);
        assert_eq!(first.len(), 6);
        assert_eq!(
            first[0],
            Figure::Image {
                area: AREA,
                file: "a.png".into(),
                opacity: 0.5,
                fit: Fit::Cover,
                slide: false,
            }
        );
        assert_eq!(draw(&state), first);
        state.readings[Metric::CpuTemp] = Reading::Value(80.);
        assert_eq!(draw(&state), first);
        state.readings[Metric::CpuLoad] = Reading::Value(60.);
        assert_ne!(draw(&state), first);
    }
}
