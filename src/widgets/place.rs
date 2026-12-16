//! Where a widget goes. Pure geometry: positions and sizes are physical pixels,
//! stored offsets are logical ones so that they survive a change of scale.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn new((left, top): (i32, i32), (width, height): (i32, i32)) -> Self {
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Edge or corner of the work area that a widget hangs from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Anchor {
    pub const ALL: [Anchor; 9] = [
        Anchor::TopLeft,
        Anchor::Top,
        Anchor::TopRight,
        Anchor::Left,
        Anchor::Center,
        Anchor::Right,
        Anchor::BottomLeft,
        Anchor::Bottom,
        Anchor::BottomRight,
    ];

    /// Stable name for the saved configuration, so it must not change.
    pub fn key(self) -> &'static str {
        match self {
            Anchor::TopLeft => "top-left",
            Anchor::Top => "top",
            Anchor::TopRight => "top-right",
            Anchor::Left => "left",
            Anchor::Center => "center",
            Anchor::Right => "right",
            Anchor::BottomLeft => "bottom-left",
            Anchor::Bottom => "bottom",
            Anchor::BottomRight => "bottom-right",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|anchor| anchor.key() == key)
    }

    /// How the widget hangs on each axis, as (horizontal, vertical).
    fn align(self) -> (Align, Align) {
        match self {
            Anchor::TopLeft => (Align::Start, Align::Start),
            Anchor::Top => (Align::Center, Align::Start),
            Anchor::TopRight => (Align::End, Align::Start),
            Anchor::Left => (Align::Start, Align::Center),
            Anchor::Center => (Align::Center, Align::Center),
            Anchor::Right => (Align::End, Align::Center),
            Anchor::BottomLeft => (Align::Start, Align::End),
            Anchor::Bottom => (Align::Center, Align::End),
            Anchor::BottomRight => (Align::End, Align::End),
        }
    }
}

/// How a widget hangs on one axis: from the start edge, centered, or from the end edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Align {
    Start,
    Center,
    End,
}

/// Top-left corner, in physical pixels, of a widget of physical size `size` hung from `anchor`.
/// `offset` is logical: it is scaled by `scale` and rounded. On an edge-anchored axis it is the
/// distance inwards from that edge; on a centered axis it moves the center (positive = right/down).
/// The result is clamped into `work`.
pub fn position(
    anchor: Anchor,
    offset: [i32; 2],
    size: (i32, i32),
    work: &Rect,
    scale: f32,
) -> (i32, i32) {
    let (align_x, align_y) = anchor.align();
    let [offset_x, offset_y] = offset.map(|value| to_physical(value, scale));
    let x = start_from_align(align_x, offset_x, size.0, work.left, work.right);
    let y = start_from_align(align_y, offset_y, size.1, work.top, work.bottom);
    clamp((x, y), size, work)
}

/// Inverse of `position`: on each axis the anchor is the third of `work` where the widget's
/// center falls, and the offset is the logical distance from that anchor.
pub fn anchored(pos: (i32, i32), size: (i32, i32), work: &Rect, scale: f32) -> (Anchor, [i32; 2]) {
    let (align_x, offset_x) = align_from_start(pos.0, size.0, work.left, work.right);
    let (align_y, offset_y) = align_from_start(pos.1, size.1, work.top, work.bottom);
    let anchor = Anchor::ALL
        .into_iter()
        .find(|candidate| candidate.align() == (align_x, align_y))
        .expect("every pair of alignments is an anchor");
    (
        anchor,
        [to_logical(offset_x, scale), to_logical(offset_y, scale)],
    )
}

/// Moves the widget inside `work`. An axis where it does not fit goes to the top or left edge.
pub fn clamp(pos: (i32, i32), size: (i32, i32), work: &Rect) -> (i32, i32) {
    (
        fit_axis(pos.0, size.0, work.left, work.right),
        fit_axis(pos.1, size.1, work.top, work.bottom),
    )
}

/// Magnet: on each axis separately, moves the widget to the closest candidate within `reach`.
/// Only neighbours that are close on the other axis count, so a window far away does not pull
/// a widget that lines up with nothing. Both axes are computed from the original position.
pub fn snap(
    pos: (i32, i32),
    size: (i32, i32),
    work: &Rect,
    others: &[Rect],
    reach: i32,
) -> (i32, i32) {
    let (x, y) = pos;
    let (width, height) = size;
    let beside_x = others
        .iter()
        .filter(|other| within_reach((y, y + height), (other.top, other.bottom), reach))
        .map(|other| (other.left, other.right));
    let beside_y = others
        .iter()
        .filter(|other| within_reach((x, x + width), (other.left, other.right), reach))
        .map(|other| (other.top, other.bottom));
    (
        snap_axis(x, width, (work.left, work.right), beside_x, reach),
        snap_axis(y, height, (work.top, work.bottom), beside_y, reach),
    )
}

/// Top-left corner for a new widget: the first gap in columns that go down
/// from the top right corner, at `margin` from the edges and the neighbours.
pub fn free(size: (i32, i32), work: &Rect, taken: &[Rect], margin: i32) -> (i32, i32) {
    let first = (work.right - margin - size.0, work.top + margin);
    let (mut x, mut y) = first;
    while x >= work.left {
        let spot = Rect::new((x, y), size);
        let blocking = taken.iter().find(|other| {
            spot.left < other.right + margin
                && other.left < spot.right + margin
                && spot.top < other.bottom + margin
                && other.top < spot.bottom + margin
        });
        match blocking {
            None if spot.bottom <= work.bottom => return (x, y),
            // Always lower than before, so the column ends.
            Some(other) if other.bottom + margin + size.1 <= work.bottom => {
                y = other.bottom + margin;
            }
            _ => (x, y) = (x - size.0 - margin, first.1),
        }
    }
    clamp(first, size, work)
}

/// Converts a logical offset to physical pixels.
fn to_physical(logical: i32, scale: f32) -> i32 {
    (logical as f32 * scale).round() as i32
}

/// Converts a physical offset to logical pixels, so it can be stored independently of the scale.
fn to_logical(physical: i32, scale: f32) -> i32 {
    (physical as f32 / scale).round() as i32
}

/// Start of the widget on one axis for the given alignment, before clamping to `[lo, hi)`.
fn start_from_align(align: Align, offset: i32, len: i32, lo: i32, hi: i32) -> i32 {
    match align {
        Align::Start => lo + offset,
        Align::Center => centered_start(len, lo, hi) + offset,
        Align::End => hi - len - offset,
    }
}

/// Inverse of `start_from_align`: the alignment is the third of `[lo, hi)` where the center falls.
fn align_from_start(start: i32, len: i32, lo: i32, hi: i32) -> (Align, i32) {
    // `third` is 6 * (center - lo), so the thirds of the area are 2 * span and 4 * span.
    // Working with doubled coordinates keeps the center exact when `len` is odd.
    let span = hi - lo;
    let third = 3 * (2 * start + len - 2 * lo);
    if third < 2 * span {
        (Align::Start, start - lo)
    } else if third < 4 * span {
        (Align::Center, start - centered_start(len, lo, hi))
    } else {
        (Align::End, hi - len - start)
    }
}

/// Start of a box of `len` centered in `[lo, hi)`. Both directions use it, so the round trip
/// between `position` and `anchored` stays exact.
fn centered_start(len: i32, lo: i32, hi: i32) -> i32 {
    (lo + hi - len) / 2
}

/// Keeps `[start, start + len)` inside `[lo, hi)`. If it does not fit, it aligns to `lo`.
fn fit_axis(start: i32, len: i32, lo: i32, hi: i32) -> i32 {
    if len > hi - lo {
        lo
    } else {
        start.clamp(lo, hi - len)
    }
}

/// True when the ranges `a` and `b` overlap or are at most `reach` apart.
fn within_reach(a: (i32, i32), b: (i32, i32), reach: i32) -> bool {
    // Negative when the ranges overlap, so one comparison covers touching and overlapping.
    let gap = (b.0 - a.1).max(a.0 - b.1);
    gap <= reach
}

/// Moves `start` to the closest candidate within `reach`, or keeps it if none is that close.
/// Candidates are the edges of the work area and, for each neighbour, the four ways to line up
/// with it: same edge, or flush against it from outside.
fn snap_axis(
    start: i32,
    len: i32,
    (lo, hi): (i32, i32),
    neighbours: impl Iterator<Item = (i32, i32)>,
    reach: i32,
) -> i32 {
    [lo, hi - len]
        .into_iter()
        .chain(neighbours.flat_map(|(n_lo, n_hi)| [n_lo, n_hi - len, n_hi, n_lo - len]))
        .map(|candidate| (candidate, (candidate - start).abs()))
        .filter(|&(_, distance)| distance <= reach)
        .min_by_key(|&(_, distance)| distance)
        .map_or(start, |(candidate, _)| candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    const SIZE: (i32, i32) = (300, 140);

    #[test]
    fn every_anchor_key_parses_back_to_the_same_anchor() {
        for anchor in Anchor::ALL {
            assert_eq!(Anchor::parse(anchor.key()), Some(anchor));
        }
    }

    #[test]
    fn new_widgets_fill_columns_from_the_top_right() {
        let mut taken = Vec::new();
        let mut add = || {
            let at = free(SIZE, &WORK, &taken, 20);
            taken.push(Rect::new(at, SIZE));
            at
        };
        assert_eq!(add(), (1600, 20));
        assert_eq!(add(), (1600, 180));
        for _ in 0..4 {
            add();
        }
        // Six of them fill the first column.
        assert_eq!(add(), (1280, 20));
        // Without any room left it goes to the corner.
        assert_eq!(free(SIZE, &WORK, &[WORK], 20), (1600, 20));
        assert_eq!(free((3000, 2000), &WORK, &[], 20), (0, 0));
    }

    #[test]
    fn unknown_anchor_keys_do_not_parse() {
        assert_eq!(Anchor::parse("x"), None);
        assert_eq!(Anchor::parse(""), None);
    }

    #[test]
    fn top_right_offset_is_measured_inwards_from_the_right_and_top_edges() {
        assert_eq!(
            position(Anchor::TopRight, [24, 24], SIZE, &WORK, 1.0),
            (1596, 24)
        );
    }

    #[test]
    fn logical_offsets_are_scaled_before_they_are_applied() {
        assert_eq!(
            position(Anchor::BottomLeft, [24, 24], SIZE, &WORK, 1.5),
            (36, 864)
        );
    }

    #[test]
    fn center_anchor_moves_right_and_down_with_positive_offsets() {
        assert_eq!(
            position(Anchor::Center, [0, 0], SIZE, &WORK, 1.0),
            (810, 450)
        );
        assert_eq!(
            position(Anchor::Center, [10, -10], SIZE, &WORK, 1.0),
            (820, 440)
        );
    }

    #[test]
    fn right_anchor_on_a_monitor_left_of_the_primary_stays_on_that_monitor() {
        let left_monitor = Rect {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        assert_eq!(
            position(Anchor::TopRight, [24, 24], SIZE, &left_monitor, 1.0),
            (-324, 24)
        );
    }

    #[test]
    fn offsets_that_leave_the_work_area_are_clamped_back_inside() {
        assert_eq!(
            position(Anchor::TopLeft, [5000, 5000], SIZE, &WORK, 1.0),
            (1620, 900)
        );
    }

    #[test]
    fn widget_bigger_than_the_work_area_aligns_to_its_top_left() {
        assert_eq!(clamp((50, 50), (3000, 2000), &WORK), (0, 0));
    }

    #[test]
    fn anchored_picks_the_anchor_of_the_third_where_the_center_lies() {
        assert_eq!(
            anchored((1596, 24), SIZE, &WORK, 1.0),
            (Anchor::TopRight, [24, 24])
        );
        assert_eq!(
            anchored((810, 450), SIZE, &WORK, 1.0),
            (Anchor::Center, [0, 0])
        );
    }

    #[test]
    fn anchored_then_position_gives_back_the_same_pixel_at_scale_one() {
        for x in (0..=1620).step_by(27) {
            for y in (0..=900).step_by(30) {
                let (anchor, offset) = anchored((x, y), SIZE, &WORK, 1.0);
                assert_eq!(
                    position(anchor, offset, SIZE, &WORK, 1.0),
                    (x, y),
                    "at ({x}, {y}) with {anchor:?}"
                );
            }
        }
    }

    #[test]
    fn anchored_then_position_is_off_by_at_most_one_pixel_at_fractional_scales() {
        for scale in [1.25, 1.5] {
            for x in (0..=1620).step_by(27) {
                for y in (0..=900).step_by(30) {
                    let (anchor, offset) = anchored((x, y), SIZE, &WORK, scale);
                    let (px, py) = position(anchor, offset, SIZE, &WORK, scale);
                    assert!(
                        (px - x).abs() <= 1 && (py - y).abs() <= 1,
                        "at ({x}, {y}) with {anchor:?} and scale {scale}: got ({px}, {py})"
                    );
                }
            }
        }
    }

    #[test]
    fn snap_pulls_a_widget_onto_the_work_area_edges_within_reach() {
        assert_eq!(snap((8, 500), SIZE, &WORK, &[], 10), (0, 500));
        assert_eq!(snap((1615, 895), SIZE, &WORK, &[], 10), (1620, 900));
    }

    #[test]
    fn snap_leaves_a_widget_alone_when_no_edge_is_within_reach() {
        assert_eq!(snap((11, 500), SIZE, &WORK, &[], 10), (11, 500));
    }

    #[test]
    fn snap_docks_beside_a_neighbour_and_aligns_with_its_top_edge() {
        let other = Rect::new((400, 300), (300, 140));
        assert_eq!(snap((704, 305), SIZE, &WORK, &[other], 10), (700, 300));
    }

    #[test]
    fn snap_docks_under_a_neighbour_and_aligns_with_its_left_edge() {
        let other = Rect::new((400, 300), (300, 140));
        assert_eq!(snap((395, 446), SIZE, &WORK, &[other], 10), (400, 440));
    }

    #[test]
    fn snap_ignores_a_neighbour_that_is_far_away_on_the_other_axis() {
        let other = Rect::new((400, 300), (300, 140));
        assert_eq!(snap((704, 800), SIZE, &WORK, &[other], 10), (704, 800));
    }
}
