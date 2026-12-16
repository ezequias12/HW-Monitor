//! Desktop widgets: small layered windows drawn with Direct2D.
#[allow(dead_code)] // Until skins use all of it.
pub mod paint;
pub mod place;
#[allow(dead_code)] // Until skins use all of it.
pub mod scene;
#[allow(dead_code)] // Until widgets load skins.
pub mod skin;
pub mod stack;
#[allow(dead_code)] // Until widgets load skins.
pub mod value;
pub mod window;

use crate::{
    metrics::Metric,
    settings::{Layer, Settings, Widget},
    state::State,
};
use paint::Painter;
use place::Rect;
use scene::{Align, Area, Figure, Font, Rgba};
use stack::Stack;
use std::{error::Error, time::Duration};
use window::{Monitor, Notice, Window};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};

/// Distance at which edges attract, in logical pixels.
const REACH: f32 = 10.;
/// Movement that turns a click into a drag, in physical pixels.
const SLACK: i32 = 4;

struct Open {
    config: Widget,
    window: Window,
    area: Rect,
    /// Where it is shown, which differs from the configured monitor while that
    /// one is disconnected.
    monitor: String,
    /// Physical pixels per logical one, with the user's own scale included.
    scale: f32,
    figures: Vec<Figure>,
    /// The window no longer matches `figures`.
    stale: bool,
}

struct Drag {
    index: usize,
    /// Pointer position when the button went down.
    from: (i32, i32),
    /// Widget position at that moment.
    origin: (i32, i32),
    moving: bool,
}

/// Everything here exists only while there are widgets open.
#[derive(Default)]
pub struct Widgets {
    open: Vec<Open>,
    painter: Option<Painter>,
    stack: Option<Stack>,
    monitors: Vec<Monitor>,
    /// Monitor with a program in full screen.
    covered: Option<String>,
    drag: Option<Drag>,
}

impl Widgets {
    /// Opens, closes and moves windows until they match the configuration.
    pub fn sync(&mut self, configs: &[Widget]) {
        if self.open.iter().map(|o| &o.config).eq(configs) {
            return;
        }
        self.drag = None;
        if configs.is_empty() {
            *self = Self::default();
            return;
        }
        if self.stack.is_none() {
            self.stack = Stack::new().inspect_err(report).ok();
            self.monitors = window::monitors();
            self.covered = stack::covered(&self.monitors);
        }
        let mut old: Vec<_> = self.open.drain(..).map(Some).collect();
        for (i, config) in configs.iter().enumerate() {
            let kept = old
                .get_mut(i)
                .and_then(|slot| slot.take_if(|o| o.config.skin == config.skin));
            let open = match kept {
                Some(mut open) => {
                    open.config = config.clone();
                    open
                }
                None => match Window::new(&config.skin) {
                    Ok(window) => Open {
                        config: config.clone(),
                        window,
                        area: Rect::default(),
                        monitor: String::new(),
                        scale: 1.,
                        figures: Vec::new(),
                        stale: true,
                    },
                    Err(e) => {
                        report(&e);
                        continue;
                    }
                },
            };
            self.open.push(open);
        }
        self.arrange();
    }

    pub fn configs(&self) -> Vec<Widget> {
        self.open.iter().map(|o| o.config.clone()).collect()
    }

    /// Puts every widget where its configuration says.
    fn arrange(&mut self) {
        for open in &mut self.open {
            let Some(monitor) = find(&self.monitors, &open.config.monitor) else {
                continue;
            };
            open.monitor.clone_from(&monitor.name);
            open.scale = monitor.scale * f32::from(open.config.scale) / 100.;
            let size = SIZE.map(|v| (v * open.scale).ceil() as i32);
            let position = place::position(
                open.config.anchor,
                open.config.offset,
                size.into(),
                &monitor.work,
                monitor.scale,
            );
            open.area = Rect::new(position, size.into());
            open.stale = true;
            open.window.set_click_through(open.config.click_through);
            if let Some(stack) = &self.stack {
                stack.place(&open.window, open.config.layer);
            }
        }
        self.paint();
    }

    /// Recomputes every widget and repaints those that look different.
    pub fn update(&mut self, state: &State, settings: &Settings) {
        if self.open.is_empty() {
            return;
        }
        self.restack();
        for open in &mut self.open {
            let figures = figures(state, settings);
            if figures != open.figures {
                open.figures = figures;
                open.stale = true;
            }
        }
        self.paint();
    }

    fn paint(&mut self) {
        for open in &mut self.open {
            let hidden =
                open.config.layer == Layer::Top && self.covered.as_ref() == Some(&open.monitor);
            if hidden || open.figures.is_empty() {
                open.window.show(false);
                continue;
            }
            if open.stale {
                match draw(&mut self.painter, open) {
                    Ok(()) => open.stale = false,
                    Err(e) => {
                        report(&e);
                        // Start again from scratch on the next sample.
                        self.painter = None;
                        continue;
                    }
                }
            }
            open.window.show(true);
        }
    }

    /// Follows "show desktop" and full-screen programs.
    fn restack(&mut self) {
        let Some(stack) = &mut self.stack else { return };
        if stack.refresh() {
            for open in &self.open {
                if open.config.layer == Layer::Desktop {
                    stack.place(&open.window, Layer::Desktop);
                }
            }
        }
        let covered = stack::covered(&self.monitors);
        if covered != self.covered {
            self.covered = covered;
            self.paint();
        }
    }

    /// Handles the queued notices. Returns whether a configuration changed.
    pub fn handle(&mut self) -> bool {
        let mut changed = false;
        for notice in window::take() {
            match notice {
                Notice::Press(id, at) => self.press(id, at),
                Notice::Move(id, at) => self.pull(id, at),
                Notice::Release(id) => changed |= self.release(id),
                Notice::Menu(..) => {}
                Notice::Screens => {
                    self.monitors = window::monitors();
                    self.arrange();
                }
                Notice::Shell => {
                    if let Some(stack) = &mut self.stack {
                        stack.reset();
                    }
                    self.monitors = window::monitors();
                    self.arrange();
                }
                Notice::Foreground => {
                    self.restack();
                    // Explorer is still animating when it sends the event.
                    slint::Timer::single_shot(Duration::from_millis(250), || {
                        window::push(Notice::Settled)
                    });
                }
                Notice::Settled => self.restack(),
            }
        }
        changed
    }

    fn index(&self, id: window::Id) -> Option<usize> {
        self.open.iter().position(|o| o.window.id() == id)
    }

    fn press(&mut self, id: window::Id, from: (i32, i32)) {
        if let Some(index) = self.index(id)
            && !self.open[index].config.locked
        {
            let area = self.open[index].area;
            self.drag = Some(Drag {
                index,
                from,
                origin: (area.left, area.top),
                moving: false,
            });
        }
    }

    fn pull(&mut self, id: window::Id, at: (i32, i32)) {
        let Some(drag) = &mut self.drag else { return };
        let open = &self.open[drag.index];
        if open.window.id() != id {
            return;
        }
        let moved = (at.0 - drag.from.0, at.1 - drag.from.1);
        drag.moving |= moved.0.abs().max(moved.1.abs()) >= SLACK;
        if !drag.moving {
            return;
        }
        let size = (open.area.width(), open.area.height());
        let mut to = (drag.origin.0 + moved.0, drag.origin.1 + moved.1);
        // SAFETY: no pointers involved. The sign bit means that it is down.
        let free = unsafe { GetAsyncKeyState(VK_CONTROL.into()) } < 0;
        if !free && let Some(monitor) = at_point(&self.monitors, at) {
            let others: Vec<_> = (0..self.open.len())
                .filter(|i| *i != drag.index)
                .map(|i| self.open[i].area)
                .collect();
            let reach = (REACH * monitor.scale) as i32;
            to = place::snap(to, size, &monitor.work, &others, reach);
        }
        let open = &mut self.open[drag.index];
        open.area = Rect::new(to, size);
        open.window.move_to(to);
    }

    fn release(&mut self, id: window::Id) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        let open = &mut self.open[drag.index];
        if open.window.id() != id || !drag.moving {
            return false;
        }
        let area = open.area;
        let centre = ((area.left + area.right) / 2, (area.top + area.bottom) / 2);
        let Some(monitor) = at_point(&self.monitors, centre) else {
            return false;
        };
        let (anchor, offset) = place::anchored(
            (area.left, area.top),
            (area.width(), area.height()),
            &monitor.work,
            monitor.scale,
        );
        open.config.anchor = anchor;
        open.config.offset = offset;
        // The primary monitor is stored as such: its name may change.
        open.config.monitor = if monitor.primary {
            String::new()
        } else {
            monitor.name.clone()
        };
        self.arrange();
        true
    }
}

fn draw(painter: &mut Option<Painter>, open: &Open) -> Result<(), Box<dyn Error>> {
    let painter = match painter {
        Some(painter) => painter,
        None => painter.insert(Painter::new()?),
    };
    let size = (open.area.width(), open.area.height());
    let canvas = painter.draw(size, open.scale, &open.figures, &[])?;
    open.window
        .present(canvas, &open.area, open.config.opacity)?;
    Ok(())
}

fn report(e: &(impl std::fmt::Display + ?Sized)) {
    eprintln!("HW Monitor: widgets: {e}");
}

/// The monitor with this name, or the primary one.
fn find<'a>(monitors: &'a [Monitor], name: &str) -> Option<&'a Monitor> {
    monitors
        .iter()
        .find(|m| !name.is_empty() && m.name == name)
        .or(monitors.first())
}

/// The monitor that holds a point, or the closest one.
fn at_point(monitors: &[Monitor], (x, y): (i32, i32)) -> Option<&Monitor> {
    let outside = |low: i32, v: i32, high: i32| i64::from((low - v).max(v - high + 1).max(0));
    monitors.iter().min_by_key(|m| {
        outside(m.full.left, x, m.full.right).pow(2) + outside(m.full.top, y, m.full.bottom).pow(2)
    })
}

const SIZE: [f32; 2] = [260., 96.];

/// Placeholder until skins exist.
fn figures(state: &State, settings: &Settings) -> Vec<Figure> {
    let [w, h] = SIZE;
    let text = |x: f32, y: f32, text: String, size: f32, color| Figure::Text {
        area: Area { x, y, w: 0., h: 0. },
        text,
        font: Font {
            family: "Geist Mono".into(),
            size,
            weight: 400,
            italic: false,
        },
        color: Rgba(color),
        align: Align::Start,
    };
    let show = |m: Metric| {
        let (value, unit, _) = crate::view::text(m, &state.readings[m], settings.fahrenheit);
        format!("{value} {unit}")
    };
    vec![
        Figure::Box {
            area: Area { x: 0., y: 0., w, h },
            radius: 14.,
            fill: Some(Rgba([11, 11, 11, 204])),
            border: None,
            clip: None,
        },
        text(16., 12., "CPU".into(), 13., [255, 255, 255, 153]),
        text(16., 34., show(Metric::CpuLoad), 34., [255; 4]),
        text(150., 52., show(Metric::CpuTemp), 16., [255, 255, 255, 153]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str, left: i32, primary: bool) -> Monitor {
        Monitor {
            name: name.into(),
            primary,
            full: Rect::new((left, 0), (1920, 1080)),
            work: Rect::new((left, 0), (1920, 1040)),
            scale: 1.,
        }
    }

    #[test]
    fn a_missing_monitor_falls_back_to_the_primary_one() {
        let list = [monitor("A", 0, true), monitor("B", 1920, false)];
        assert_eq!(find(&list, "B").unwrap().name, "B");
        assert_eq!(find(&list, "C").unwrap().name, "A");
        assert_eq!(find(&list, "").unwrap().name, "A");
        assert_eq!(at_point(&list, (2000, 5)).unwrap().name, "B");
        assert_eq!(at_point(&list, (1919, 5)).unwrap().name, "A");
        assert_eq!(at_point(&list, (-50, -50)).unwrap().name, "A");
    }
}
