//! Makes bars, rings and needles glide to each new value instead of jumping.
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

const LENGTH: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug)]
struct Glide {
    from: f32,
    to: f32,
    since: Instant,
}

impl Glide {
    /// Where it is, and whether it has arrived.
    fn at(&self, now: Instant) -> (f32, bool) {
        let t = now.saturating_duration_since(self.since).as_secs_f32() / LENGTH.as_secs_f32();
        if t >= 1. || self.from == self.to {
            return (self.to, true);
        }
        // Fast at the beginning, so that the new value is soon readable.
        let eased = 1. - (1. - t).powi(3);
        (self.from + (self.to - self.from) * eased, false)
    }
}

/// The values of one widget, by the position of their meter.
#[derive(Debug, Default)]
pub struct Motion {
    glides: HashMap<usize, Glide>,
    /// Moment of the drawing in progress. Without one nothing glides.
    now: Option<Instant>,
    moving: bool,
}

impl Motion {
    /// Call it before each drawing.
    pub fn begin(&mut self, now: Instant) {
        self.now = Some(now);
        self.moving = false;
    }

    /// Something has not arrived yet, so another drawing is needed soon.
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// What to show for this value, from 0 to 1. In a whole `circle` both ends
    /// are the same point and the shortest way may go through it.
    pub fn follow(&mut self, meter: usize, to: f32, circle: bool) -> f32 {
        let Some(now) = self.now else { return to };
        let glide = self.glides.entry(meter).or_insert(Glide {
            from: to,
            to,
            since: now,
        });
        if glide.to != to {
            let mut from = glide.at(now).0;
            if circle && (to - from).abs() > 0.5 {
                from += (to - from).signum();
            }
            *glide = Glide {
                from,
                to,
                since: now,
            };
        }
        let (value, arrived) = glide.at(now);
        if arrived {
            return to;
        }
        self.moving = true;
        if circle { value.rem_euclid(1.) } else { value }
    }

    /// There is no value: the next one appears at once.
    pub fn lose(&mut self, meter: usize) {
        self.glides.remove(&meter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_glide_and_arrive() {
        let start = Instant::now();
        let mut motion = Motion::default();
        assert_eq!(motion.follow(0, 0.2, false), 0.2);
        let mut at = |ms: u64, to: f32, circle| {
            motion.begin(start + Duration::from_millis(ms));
            (motion.follow(0, to, circle), motion.moving())
        };
        assert_eq!(at(0, 0.2, false), (0.2, false));
        assert_eq!(at(1000, 0.8, false), (0.2, true));
        let (half, moving) = at(1200, 0.8, false);
        assert!(half > 0.5 && half < 0.8 && moving);
        // A new value takes over from where it was.
        let (turned, _) = at(1200, 0.1, false);
        assert!((turned - half).abs() < 1e-5);
        assert_eq!(at(1600, 0.1, false), (0.1, false));
        // From 59 to 0 seconds it goes forward.
        at(3000, 0.95, true);
        at(4000, 0.95, true);
        at(5000, 0.05, true);
        let (value, _) = at(5050, 0.05, true);
        assert!(value > 0.95 || value < 0.05, "{value}");
        assert_eq!(at(5400, 0.05, true), (0.05, false));
    }
}
