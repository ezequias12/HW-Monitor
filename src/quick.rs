//! The options of one widget in a small window next to it, opened from the
//! widget's menu.
use crate::{
    QuickOptions, gallery, popup,
    settings::Widget,
    widgets::{place::Rect, skin::Skin, window},
};
use slint::{
    ComponentHandle, Model, PhysicalPosition, PhysicalSize,
    winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent},
};
use std::{cell::Cell, rc::Rc};

/// Width of the quick options window, in logical pixels.
const WIDTH: f32 = 360.;
/// Distance between the widget and the quick options window, in logical pixels.
const GAP: f32 = 8.;
/// Share of the monitor work area's height the window may take before scrolling.
const MAX_HEIGHT: f32 = 0.85;

pub struct Quick {
    ui: QuickOptions,
    /// The widget it belongs to. Its row changes when another widget closes.
    pub window: window::Id,
    rows: gallery::Rows,
    /// Physical pixels of the window, to resize it only when needed.
    size: (i32, i32),
    near: Rect,
    work: Rect,
    scale: f32,
    /// Cleared before hiding on drop so a synchronous focus loss does not post a close.
    focused: Rc<Cell<bool>>,
}

impl Quick {
    /// `near` is the widget and `work` the work area of its monitor, both in
    /// physical pixels; `scale` is that monitor's physical pixels per logical one.
    /// `view` is the widget as it is now.
    pub fn open(
        window: window::Id,
        near: Rect,
        work: Rect,
        scale: f32,
        view: (&Widget, Option<&Skin>, Option<&str>),
    ) -> Result<Self, slint::PlatformError> {
        let ui = popup::tool(QuickOptions::new)?;
        let focused = Rc::new(Cell::new(false));
        let seen = focused.clone();
        ui.window().on_winit_window_event(move |_, event| {
            if let WindowEvent::Focused(has) = event {
                if *has {
                    seen.set(true);
                } else if seen.get() {
                    crate::desktop::post("quick-close");
                }
            }
            EventResult::Propagate
        });
        ui.window().on_close_requested(|| {
            crate::desktop::post("quick-close");
            slint::CloseRequestResponse::KeepWindowShown
        });
        let mut quick = Self {
            ui,
            window,
            rows: gallery::Rows::default(),
            size: (0, 0),
            near,
            work,
            scale,
            focused,
        };
        // The rows of the variables only count in the height once the window
        // is shown, and only if they were there before: measured afterwards.
        let (widget, skin, error) = view;
        quick.update(widget, skin, error);
        quick.ui.show()?;
        quick.place();
        quick.ui.window().with_winit_window(|w| w.focus_window());
        Ok(quick)
    }

    pub fn ui(&self) -> &QuickOptions {
        &self.ui
    }

    /// Shows the widget as it is now. Rows change in place, so a field keeps
    /// the focus while something else changes. Resizes the window if its
    /// content height changed, keeping it next to the widget.
    pub fn update(&mut self, widget: &Widget, skin: Option<&Skin>, error: Option<&str>) {
        self.rows.update(std::iter::once((widget, skin, error)));
        if let Some(item) = self.rows.model.row_data(0) {
            self.ui.set_item(item);
        }
        self.place();
    }

    fn place(&mut self) {
        let max_height = (self.work.height() as f32 * MAX_HEIGHT) as i32;
        let width = (WIDTH * self.scale).ceil() as i32;
        let content = (self.ui.get_content_height() * self.scale).ceil() as i32;
        let height = content.min(max_height).max(1);
        let size = (width, height);
        if size == self.size {
            return;
        }
        self.size = size;
        let gap = (GAP * self.scale) as i32;
        let (x, y) = position(&self.near, &self.work, size, gap);
        let window = self.ui.window();
        window.set_size(PhysicalSize::new(size.0 as u32, size.1 as u32));
        window.set_position(PhysicalPosition::new(x, y));
    }
}

impl Drop for Quick {
    fn drop(&mut self) {
        self.focused.set(false);
        let _ = self.ui.hide();
    }
}

/// Top left corner of a window of `size` next to `widget`, `gap` apart, all in
/// physical pixels: at the widget's right if it fits in `work`, otherwise at
/// its left, otherwise against the right edge of `work`. The top is the
/// widget's top, moved up so that the bottom stays inside `work`, but never
/// above `work.top`.
fn position(widget: &Rect, work: &Rect, size: (i32, i32), gap: i32) -> (i32, i32) {
    let right = widget.right + gap;
    let left = widget.left - gap - size.0;
    let x = if right + size.0 <= work.right {
        right
    } else if left >= work.left {
        left
    } else {
        work.right - size.0
    };
    let y = widget.top.min(work.bottom - size.1).max(work.top);
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };
    const SIZE: (i32, i32) = (360, 500);
    const GAP: i32 = 8;

    #[test]
    fn quick_options_open_next_to_their_widget_and_stay_inside_work_area() {
        let widget = Rect {
            left: 100,
            top: 100,
            right: 400,
            bottom: 300,
        };
        assert_eq!(position(&widget, &WORK, SIZE, GAP), (408, 100));

        let right_edge = Rect {
            left: 1500,
            top: 100,
            right: 1880,
            bottom: 300,
        };
        assert_eq!(position(&right_edge, &WORK, SIZE, GAP), (1132, 100));

        let full_width = Rect {
            left: 0,
            top: 100,
            right: 1920,
            bottom: 300,
        };
        assert_eq!(position(&full_width, &WORK, SIZE, GAP), (1560, 100));

        let near_bottom = Rect {
            left: 100,
            top: 800,
            right: 400,
            bottom: 1000,
        };
        assert_eq!(position(&near_bottom, &WORK, SIZE, GAP), (408, 532));

        assert_eq!(position(&widget, &WORK, (360, 1200), GAP), (408, 0));

        let second_work = Rect {
            left: 1920,
            top: 0,
            right: 3840,
            bottom: 1040,
        };
        let second_widget = Rect {
            left: 2000,
            top: 50,
            right: 2200,
            bottom: 150,
        };
        assert_eq!(
            position(&second_widget, &second_work, SIZE, GAP),
            (2208, 50)
        );
    }
}
