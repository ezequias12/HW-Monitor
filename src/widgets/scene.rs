//! What a widget looks like at one moment: a flat list of shapes in logical
//! pixels. It is compared with the previous one to decide whether to repaint.
use super::{
    skin::{Direction, Fit, Ink, Meter, Shape, Skin},
    value::Data,
};
use crate::{metrics::Metric, settings::Level, view};
use std::path::PathBuf;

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
        /// Colour of the space between each line and this height.
        fill: Option<(Paint, f32)>,
    },
    /// Without a width and height it has the size of the file.
    Image {
        area: Area,
        file: PathBuf,
        opacity: f32,
        fit: Fit,
    },
    /// Others, with something done to them as a whole.
    Styled { figures: Vec<Figure>, look: Look },
}

/// Colours of the levels, the same as in the panel.
pub const HIGH: Rgba = Rgba([245, 165, 36, 255]);
pub const CRITICAL: Rgba = Rgba([255, 99, 105, 255]);

/// What the skin looks like with this data.
pub fn build(skin: &Skin, data: &Data) -> Vec<Figure> {
    let mut figures = Vec::with_capacity(skin.meters.len());
    for meter in skin.meters.iter().filter(|m| m.shown(data)) {
        if meter.look == Look::default() {
            shape(meter, data, &mut figures);
            continue;
        }
        let mut own = Vec::new();
        shape(meter, data, &mut own);
        if !own.is_empty() {
            figures.push(Figure::Styled {
                figures: own,
                look: meter.look,
            });
        }
    }
    figures
}

fn shape(meter: &Meter, data: &Data, figures: &mut Vec<Figure>) {
    let area = meter.area;
    match &meter.shape {
        Shape::Text {
            text,
            font,
            color,
            align,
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
            let part = |color, clip| Figure::Box {
                area,
                radius: *radius,
                fill: Some(color),
                border: None,
                clip,
            };
            if let Some(back) = back.and_then(|ink| visible(ink, data)) {
                figures.push(part(back, None));
            }
            let filled = source.source.value(data).and_then(|v| {
                let t = (v - source.min) / (source.max - source.min);
                filled(area, *direction, t.clamp(0., 1.) as f32)
            });
            if let Some(clip) = filled
                && let Some(color) = visible(*color, data)
            {
                figures.push(part(color, (clip != area).then_some(clip)));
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
                    fill: fill.map(|color| (color, area.y + area.h)),
                });
            }
        }
        Shape::Image { file, opacity, fit } => figures.push(Figure::Image {
            area,
            file: file.clone(),
            opacity: *opacity,
            fit: *fit,
        }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        metrics::Reading,
        settings::Settings,
        state::{History, State},
        widgets::{
            expr::Expr,
            skin::{Gauge, Meter},
            value::{Clock, Key, Template},
        },
    };
    use std::time::{Duration, Instant};

    const WHITE: Rgba = Rgba([255; 4]);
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
                clock,
                now,
            },
        )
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
            wrap: false,
        }
    }

    fn bar(direction: Direction) -> Shape {
        Shape::Bar {
            source: Gauge {
                source: Key::Metric(Metric::CpuLoad).into(),
                min: 0.,
                max: 100.,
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
            }
        );
        assert_eq!(draw(&state), first);
        state.readings[Metric::CpuTemp] = Reading::Value(80.);
        assert_eq!(draw(&state), first);
        state.readings[Metric::CpuLoad] = Reading::Value(60.);
        assert_ne!(draw(&state), first);
    }
}
