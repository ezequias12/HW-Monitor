//! Outlines written like the `d` attribute of an SVG path.
use super::scene::Area;

/// Characters of a path.
pub const MAX_TEXT: usize = 20_000;
const MAX_SEGMENTS: usize = 5000;
/// Farthest coordinate and largest radius. Beyond it single precision would
/// show, and the sizes in pixels could overflow.
const REACH: f64 = 100_000.;
/// An ellipse narrower than this is seen as a line.
const THIN: f64 = 0.001;

/// Every coordinate is absolute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    Move([f32; 2]),
    Line([f32; 2]),
    Quadratic([[f32; 2]; 2]),
    Cubic([[f32; 2]; 3]),
    Arc {
        radii: [f32; 2],
        /// Degrees clockwise that the ellipse is turned.
        turn: f32,
        large: bool,
        clockwise: bool,
        to: [f32; 2],
    },
    /// Goes back to the last `Move`, where whatever follows begins.
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// The first one is a `Move`.
    segments: Vec<Segment>,
    bounds: Area,
}

/// No coordinate is NaN, so that every outline is equal to itself. `Arc` relies
/// on this to compare two references to the same one without looking inside.
impl Eq for Outline {}

impl Outline {
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.chars().count() > MAX_TEXT {
            return Err(format!("el camino supera los {MAX_TEXT} caracteres"));
        }
        read(text).map_err(|why| format!("camino inválido: {why}"))
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Nothing falls outside, but it may be larger than needed: it contains the
    /// control points of the curves and the whole ellipses of the arcs.
    pub fn bounds(&self) -> Area {
        self.bounds
    }
}

/// Numbers that each command takes, `None` if there is no such command.
fn count(command: char) -> Option<usize> {
    Some(match command.to_ascii_uppercase() {
        'M' | 'L' | 'T' => 2,
        'H' | 'V' => 1,
        'S' | 'Q' => 4,
        'C' => 6,
        'A' => 7,
        'Z' => 0,
        _ => return None,
    })
}

fn read(text: &str) -> Result<Outline, String> {
    let mut reader = Reader { rest: text };
    let mut pen = Pen::new();
    reader.spaces();
    while let Some(command) = reader.next() {
        let Some(count) = count(command) else {
            return Err(unexpected(command));
        };
        let mut kind = command.to_ascii_uppercase();
        if pen.segments.is_empty() && kind != 'M' {
            return Err(format!("tiene que empezar con `M`, no con `{command}`"));
        }
        reader.spaces();
        if kind == 'Z' {
            pen.close()?;
            continue;
        }
        loop {
            let mut numbers = [0.; 7];
            for (i, number) in numbers[..count].iter_mut().enumerate() {
                if i > 0 {
                    reader.separator();
                }
                let flag = kind == 'A' && (i == 3 || i == 4);
                let value = if flag { reader.flag() } else { reader.number() };
                *number = value.ok_or_else(|| reader.missing(command))?;
            }
            pen.add(kind, command.is_ascii_lowercase(), numbers)
                .map_err(|why| format!("{why} en `{command}`"))?;
            // Further points after the first one are lines.
            if kind == 'M' {
                kind = 'L';
            }
            // After a comma there has to be something else.
            if !reader.separator() && !reader.at_number() {
                break;
            }
        }
    }
    if pen.segments.is_empty() {
        return Err("está vacío".into());
    }
    let [l, t, r, b] = pen.edges;
    Ok(Outline {
        segments: pen.segments,
        bounds: Area {
            x: l,
            y: t,
            w: r - l,
            h: b - t,
        },
    })
}

fn unexpected(c: char) -> String {
    format!("no se esperaba `{}`", c.escape_debug())
}

struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<char> {
        let mut chars = self.rest.chars();
        let next = chars.next();
        self.rest = chars.as_str();
        next
    }

    fn spaces(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches([' ', '\t', '\r', '\n', '\x0c']);
    }

    /// Skips spaces and up to one comma. True if there was one.
    fn separator(&mut self) -> bool {
        self.spaces();
        let Some(rest) = self.rest.strip_prefix(',') else {
            return false;
        };
        self.rest = rest;
        self.spaces();
        true
    }

    fn at_number(&self) -> bool {
        self.rest
            .starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
    }

    /// The longest number at this point: "10-5" and ".5.5" are two.
    fn number(&mut self) -> Option<f64> {
        let bytes = self.rest.as_bytes();
        let digits = |from: usize| {
            let rest = bytes.get(from..).unwrap_or_default();
            from + rest.iter().take_while(|b| b.is_ascii_digit()).count()
        };
        let sign = |at: usize| at + usize::from(matches!(bytes.get(at), Some(b'+' | b'-')));
        let mut end = digits(sign(0));
        if bytes.get(end) == Some(&b'.') {
            end = digits(end + 1);
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let start = sign(end + 1);
            let exponent = digits(start);
            if exponent > start {
                end = exponent;
            }
        }
        // It also refuses what has no digits.
        let number = self.rest[..end].parse().ok()?;
        self.rest = &self.rest[end..];
        Some(number)
    }

    /// A single digit, which may be next to the following number.
    fn flag(&mut self) -> Option<f64> {
        let flag = match self.rest.as_bytes().first()? {
            b'0' => 0.,
            b'1' => 1.,
            _ => return None,
        };
        self.rest = &self.rest[1..];
        Some(flag)
    }

    /// Why there is no number here.
    fn missing(&self, command: char) -> String {
        match self.rest.chars().next() {
            Some(c) if count(c).is_none() => format!("{} en `{command}`", unexpected(c)),
            _ => format!("faltan números en `{command}`"),
        }
    }
}

struct Pen {
    segments: Vec<Segment>,
    /// Left, top, right and bottom.
    edges: [f32; 4],
    start: [f64; 2],
    at: [f64; 2],
    /// Last control point, if the previous command was a cubic or a quadratic
    /// curve. The smooth ones continue from it.
    cubic: Option<[f64; 2]>,
    quadratic: Option<[f64; 2]>,
}

impl Pen {
    fn new() -> Self {
        Self {
            segments: Vec::new(),
            edges: [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            start: [0.; 2],
            at: [0.; 2],
            cubic: None,
            quadratic: None,
        }
    }

    fn push(&mut self, segment: Segment) -> Result<(), String> {
        if self.segments.len() == MAX_SEGMENTS {
            return Err(format!("supera los {MAX_SEGMENTS} tramos"));
        }
        self.segments.push(segment);
        Ok(())
    }

    fn close(&mut self) -> Result<(), String> {
        (self.cubic, self.quadratic) = (None, None);
        self.at = self.start;
        self.push(Segment::Close)
    }

    fn stretch(&mut self, [x, y]: [f32; 2]) {
        let [l, t, r, b] = self.edges;
        self.edges = [l.min(x), t.min(y), r.max(x), b.max(y)];
    }

    /// Checks a point and makes room for it.
    fn place(&mut self, point: [f64; 2]) -> Result<[f32; 2], String> {
        // Also false for what is not a number.
        if !point.iter().all(|v| v.abs() <= REACH) {
            return Err(far());
        }
        let point = point.map(|v| v as f32);
        self.stretch(point);
        Ok(point)
    }

    /// `kind` is in upper case, and the numbers are as many as it takes.
    fn add(&mut self, kind: char, relative: bool, n: [f64; 7]) -> Result<(), String> {
        let [x, y] = self.at;
        let base = if relative { self.at } else { [0.; 2] };
        let point = |i: usize| [base[0] + n[i], base[1] + n[i + 1]];
        let mirrored = |control: Option<[f64; 2]>| match control {
            Some([cx, cy]) => [2. * x - cx, 2. * y - cy],
            None => [x, y],
        };
        let (cubic, quadratic) = (self.cubic.take(), self.quadratic.take());
        let to;
        let segment = match kind {
            'M' => {
                to = point(0);
                self.start = to;
                Segment::Move(self.place(to)?)
            }
            'L' | 'H' | 'V' => {
                to = match kind {
                    'L' => point(0),
                    'H' => [base[0] + n[0], y],
                    _ => [x, base[1] + n[0]],
                };
                Segment::Line(self.place(to)?)
            }
            'C' | 'S' => {
                let points = if kind == 'C' {
                    [point(0), point(2), point(4)]
                } else {
                    [mirrored(cubic), point(0), point(2)]
                };
                let [a, b, c] = points;
                to = c;
                self.cubic = Some(b);
                Segment::Cubic([self.place(a)?, self.place(b)?, self.place(c)?])
            }
            'Q' | 'T' => {
                let (control, end) = if kind == 'Q' {
                    (point(0), point(2))
                } else {
                    (mirrored(quadratic), point(0))
                };
                to = end;
                self.quadratic = Some(control);
                Segment::Quadratic([self.place(control)?, self.place(end)?])
            }
            _ => {
                to = point(5);
                let end = self.place(to)?;
                // The standard leaves out an arc that goes nowhere.
                if end == self.at.map(|v| v as f32) {
                    return Ok(());
                }
                self.arc([n[0], n[1]], n[2], [n[3] != 0., n[4] != 0.], to, end)?
            }
        };
        self.at = to;
        self.push(segment)
    }

    /// An arc from the current point. The formulas are those of the appendix
    /// about elliptical arcs of the SVG standard.
    fn arc(
        &mut self,
        radii: [f64; 2],
        turn: f64,
        [large, clockwise]: [bool; 2],
        to: [f64; 2],
        end: [f32; 2],
    ) -> Result<Segment, String> {
        if !radii.iter().chain([&turn]).all(|v| v.is_finite()) {
            return Err(far());
        }
        let [mut rx, mut ry] = radii.map(f64::abs);
        if rx == 0. || ry == 0. {
            return Ok(Segment::Line(end));
        }
        let turn = turn % 360.;
        let (sin, cos) = turn.to_radians().sin_cos();
        let [x, y] = self.at;
        let (dx, dy) = ((x - to[0]) / 2., (y - to[1]) / 2.);
        // Half of the way, seen from the axes of the ellipse.
        let (px, py) = (cos * dx + sin * dy, cos * dy - sin * dx);
        let mut far_apart = (px / rx).hypot(py / ry);
        // An ellipse that does not reach both ends is enlarged until it does.
        if far_apart > 1. {
            (rx, ry) = (rx * far_apart, ry * far_apart);
            far_apart = 1.;
        }
        // Also for what is not a number.
        if !(rx <= REACH && ry <= REACH) {
            return Err(far());
        }
        if rx.min(ry) < THIN {
            return Ok(Segment::Line(end));
        }
        let side = if large == clockwise { -1. } else { 1. };
        let away = side * (far_apart.powi(-2) - 1.).max(0.).sqrt();
        let (cx, cy) = (away * rx * py / ry, -away * ry * px / rx);
        let centre = [
            cos * cx - sin * cy + (x + to[0]) / 2.,
            sin * cx + cos * cy + (y + to[1]) / 2.,
        ];
        let reach = [(rx * cos).hypot(ry * sin), (rx * sin).hypot(ry * cos)];
        for side in [-1., 1.] {
            self.stretch([0, 1].map(|i| (centre[i] + reach[i] * side) as f32));
        }
        Ok(Segment::Arc {
            radii: [rx as f32, ry as f32],
            turn: turn as f32,
            large,
            clockwise,
            to: end,
        })
    }
}

fn far() -> String {
    format!("hay valores fuera de ±{REACH}")
}

#[cfg(test)]
mod tests {
    use super::{
        Segment::{Arc, Close, Cubic, Line, Move, Quadratic},
        *,
    };

    fn arc(radii: [f32; 2], large: bool, clockwise: bool, to: [f32; 2]) -> Segment {
        Arc {
            radii,
            turn: 0.,
            large,
            clockwise,
            to,
        }
    }

    #[test]
    fn valid_paths_become_absolute_segments() {
        let start = Move([1., 2.]);
        for (text, expected) in [
            ("M1 2", vec![start]),
            (" \n M1,2 ", vec![start]),
            ("m1 2l3 4", vec![start, Line([4., 6.])]),
            ("M1 2 3 4 5 6", vec![start, Line([3., 4.]), Line([5., 6.])]),
            ("m1 2 3 4,5 6", vec![start, Line([4., 6.]), Line([9., 12.])]),
            (
                "M1 2H5h1V8v-1",
                vec![
                    start,
                    Line([5., 2.]),
                    Line([6., 2.]),
                    Line([6., 8.]),
                    Line([6., 7.]),
                ],
            ),
            // Glued numbers.
            ("M10-5", vec![Move([10., -5.])]),
            ("M.5.5-.5+1", vec![Move([0.5, 0.5]), Line([-0.5, 1.])]),
            ("M1e-3 2E1", vec![Move([0.001, 20.])]),
            ("M1.5e1.5", vec![Move([15., 0.5])]),
            ("M1.,2.", vec![start]),
            // Curves, and the ones that continue them.
            (
                "M1 2C1 1 2 2 3 3S5 5 6 6s1 1 2 2",
                vec![
                    start,
                    Cubic([[1., 1.], [2., 2.], [3., 3.]]),
                    Cubic([[4., 4.], [5., 5.], [6., 6.]]),
                    Cubic([[7., 7.], [7., 7.], [8., 8.]]),
                ],
            ),
            (
                "M1 2q1 1 2 0t2 0T9 9",
                vec![
                    start,
                    Quadratic([[2., 3.], [3., 2.]]),
                    Quadratic([[4., 1.], [5., 2.]]),
                    Quadratic([[6., 3.], [9., 9.]]),
                ],
            ),
            // Only a curve of the same kind is continued.
            (
                "M1 2Q3 3 4 4S5 5 6 6T7 7",
                vec![
                    start,
                    Quadratic([[3., 3.], [4., 4.]]),
                    Cubic([[4., 4.], [5., 5.], [6., 6.]]),
                    Quadratic([[6., 6.], [7., 7.]]),
                ],
            ),
            // After closing, the next one begins where the closed one did.
            (
                "M1 2h5zl1 1Zm1 1",
                vec![
                    start,
                    Line([6., 2.]),
                    Close,
                    Line([2., 3.]),
                    Close,
                    Move([2., 3.]),
                ],
            ),
            // Arcs, with glued flags and without separators.
            (
                "M0 0a5 5 0 01 5 5",
                vec![Move([0., 0.]), arc([5., 5.], false, true, [5., 5.])],
            ),
            (
                "M0 0a5 5 0 105 5A5,5,0,0,0,9,9",
                vec![
                    Move([0., 0.]),
                    arc([5., 5.], true, false, [5., 5.]),
                    arc([5., 5.], false, false, [9., 9.]),
                ],
            ),
            // Radii that are negative or too short, flat arcs and empty ones.
            (
                "M0 0a-1 1 0 0 1 10 0",
                vec![Move([0., 0.]), arc([5., 5.], false, true, [10., 0.])],
            ),
            ("M0 0A0 5 0 0 1 9 9", vec![Move([0., 0.]), Line([9., 9.])]),
            (
                "M0 0A1e-9 5 0 0 1 0 9",
                vec![Move([0., 0.]), Line([0., 9.])],
            ),
            ("M1 2A5 5 0 0 1 1 2", vec![start]),
        ] {
            let outline = Outline::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(outline.segments(), expected, "{text}");
        }
    }

    #[test]
    fn invalid_paths_name_the_command_or_the_character() {
        for (text, why) in [
            ("", "está vacío"),
            ("  ", "está vacío"),
            ("L1 2", "tiene que empezar con `M`, no con `L`"),
            ("z", "tiene que empezar con `M`, no con `z`"),
            ("5 5", "no se esperaba `5`"),
            ("M", "faltan números en `M`"),
            ("M1", "faltan números en `M`"),
            ("M1 2,", "faltan números en `M`"),
            ("M1 2 3", "faltan números en `M`"),
            ("M1 2L", "faltan números en `L`"),
            ("M1 2LL", "faltan números en `L`"),
            ("M1 2h", "faltan números en `h`"),
            ("M1 2c1 2 3 4 5z", "faltan números en `c`"),
            ("M1 2a1 1 0 0", "faltan números en `a`"),
            ("M1 2a1 1 0 2 0 5 5", "no se esperaba `2` en `a`"),
            ("M,1 2", "no se esperaba `,` en `M`"),
            ("M1,,2", "no se esperaba `,` en `M`"),
            ("M1 2 . 3", "no se esperaba `.` en `M`"),
            ("M1 2 - 3", "no se esperaba `-` en `M`"),
            ("M1 2 x", "no se esperaba `x`"),
            ("M1 2z5", "no se esperaba `5`"),
            ("M1 ñ", "no se esperaba `ñ` en `M`"),
            ("M1 2\0", "no se esperaba `\\0`"),
            ("M1 NaN", "no se esperaba `N` en `M`"),
            ("M1 2e", "no se esperaba `e`"),
            ("M1 100001", "hay valores fuera de ±100000 en `M`"),
            ("M9e4 0h9e4", "hay valores fuera de ±100000 en `h`"),
            ("M1 1e999", "hay valores fuera de ±100000 en `M`"),
            (
                "M0 0A1 1 1e999 0 0 5 5",
                "hay valores fuera de ±100000 en `A`",
            ),
            (
                "M0 0A1e9 1e9 0 0 0 5 5",
                "hay valores fuera de ±100000 en `A`",
            ),
            // Enlarged until it reaches, it would be endless.
            (
                "M0 0A1e-300 9 0 0 0 5 5",
                "hay valores fuera de ±100000 en `A`",
            ),
        ] {
            assert_eq!(
                Outline::parse(text),
                Err(format!("camino inválido: {why}")),
                "{text:?}"
            );
        }
    }

    #[test]
    fn long_paths_are_refused() {
        let lines = |count: usize| Outline::parse(&format!("M0 0{}", "h1".repeat(count)));
        assert_eq!(lines(4999).unwrap().segments().len(), 5000);
        assert_eq!(
            lines(5000).unwrap_err(),
            "camino inválido: supera los 5000 tramos en `h`"
        );
        let closed = format!("M0 0{}", "z".repeat(5000));
        assert!(Outline::parse(&closed).is_err());
        let spaced = |count: usize| Outline::parse(&format!("M0 0{}", " ".repeat(count - 4)));
        assert!(spaced(20_000).is_ok());
        assert_eq!(
            spaced(20_001).unwrap_err(),
            "el camino supera los 20000 caracteres"
        );
    }

    #[test]
    fn garbage_never_panics() {
        const CHARS: &[u8] = b"MmLlHhVvCcSsQqTtAaZz0123456789.-+eE, \n%x";
        let mut seed = 7_u32;
        let mut noise = |list: &[u8], count: usize| -> String {
            (0..count)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    char::from(list[(seed >> 16) as usize % list.len()])
                })
                .collect()
        };
        for text in ["M", "-", ".", "1", "e", "ñ", "M0 0a", "M0 0,"] {
            let long = text.repeat(20_000 / text.chars().count());
            assert!(Outline::parse(&long).is_err(), "{text}");
        }
        assert!(Outline::parse(&noise(CHARS, 20_000)).is_err());
        for _ in 0..2000 {
            let _ = Outline::parse(&format!("M0 0{}", noise(CHARS, 12)));
            // Mostly valid, so that it goes further.
            let arc = noise(b"0123456789 -.", 40);
            if let Ok(outline) = Outline::parse(&format!("M1 1a{arc}")) {
                let Area { x, y, w, h } = outline.bounds();
                assert!([x, y, w, h].iter().all(|v| v.is_finite()), "{arc}");
            }
        }
        let whole = "M1.5-2e1 3,4h5V6c1 2 3 4 5 6s1 2 3 4q1 2 3 4t5 6a1 2 3 01 4 5z";
        for end in 0..=whole.len() {
            let _ = Outline::parse(&whole[..end]);
        }
        assert!(Outline::parse(whole).is_ok());
    }

    #[test]
    fn bounds_contain_the_controls_and_the_ellipses() {
        for (text, expected) in [
            ("M1 2", [1., 2., 0., 0.]),
            ("M1 2L-3 8", [-3., 2., 4., 6.]),
            ("M0 0Q5 9 10 0", [0., 0., 10., 9.]),
            ("M0 0C0 -5 10 -5 10 0", [0., -5., 10., 5.]),
            // Half a circle still counts as a whole one.
            ("M0 5A5 5 0 0 1 10 5", [0., 0., 10., 10.]),
            // The same ends with the centre on either side.
            ("M0 0A5 5 0 0 1 5 5", [-5., 0., 10., 10.]),
            ("M0 0A5 5 0 1 1 5 5", [0., -5., 10., 10.]),
            ("M0 0A5 5 0 0 0 5 5", [0., -5., 10., 10.]),
            // Turned a quarter, the width and the height are swapped.
            ("M0 0A2 5 90 0 1 10 0", [0., -2., 10., 4.]),
        ] {
            let Area { x, y, w, h } = Outline::parse(text).unwrap().bounds();
            for (got, want) in [x, y, w, h].iter().zip(expected) {
                assert!((got - want).abs() < 0.001, "{text}: {got} != {want}");
            }
        }
    }
}
