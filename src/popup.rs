//! The hover popup: a borderless window that never takes the focus. It exists
//! only while the pointer is over the tray icon.
use crate::{Popup, settings::Settings, state::State, view::Sections};
use slint::{
    ComponentHandle, PhysicalPosition, PhysicalSize,
    winit_030::winit::{
        platform::windows::{CornerPreference, WindowAttributesExtWindows},
        window::{WindowAttributes, WindowLevel},
    },
};
use std::cell::Cell;
use tray_icon::Rect;
use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::GetCursorPos,
    },
};

const MARGIN: i32 = 8;
/// Same as in `popup.slint`. The panel has a different one.
const TITLE: &str = "HW Monitor popup";

thread_local! {
    static CREATING: Cell<bool> = const { Cell::new(false) };
    static CREATING_TOOL: Cell<bool> = const { Cell::new(false) };
}

/// Creates a window that stays over the others and has no taskbar button,
/// such as the quick options of a widget. It can take the focus.
pub fn tool<T>(make: impl FnOnce() -> T) -> T {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            CREATING_TOOL.set(self.0);
        }
    }
    let _reset = Reset(CREATING_TOOL.replace(true));
    make()
}

/// Installed as the backend's window hook. Slint runs it inside `new`.
pub fn window_attributes(attributes: WindowAttributes) -> WindowAttributes {
    let attributes = attributes.with_corner_preference(CornerPreference::DoNotRound);
    if CREATING.get() {
        attributes
            .with_active(false)
            .with_skip_taskbar(true)
            .with_window_level(WindowLevel::AlwaysOnTop)
    } else if CREATING_TOOL.get() {
        attributes
            .with_skip_taskbar(true)
            .with_window_level(WindowLevel::AlwaysOnTop)
    } else {
        attributes
    }
}

pub struct Hover {
    ui: Popup,
    sections: Sections,
    icon: Rect,
    height: f32,
}

impl Hover {
    pub fn open(
        icon: Rect,
        state: &State,
        settings: &Settings,
        paused: bool,
    ) -> Result<Self, slint::PlatformError> {
        CREATING.set(true);
        let ui = Popup::new();
        CREATING.set(false);
        let ui = ui?;
        let mut sections = Sections::default();
        sections.update(state, settings, |p| p.tray);
        ui.set_sections(sections.model.clone().into());
        let mut hover = Self {
            ui,
            sections,
            icon,
            height: 0.,
        };
        // `show` builds the repeated elements, without which the content height
        // is wrong, but the native window is only created on the next turn of the
        // event loop. Placing it in between makes it appear where it belongs.
        instant::next_window();
        hover.ui.show()?;
        hover.update(state, settings, paused);
        Ok(hover)
    }

    pub fn update(&mut self, state: &State, settings: &Settings, paused: bool) {
        self.ui.set_paused(paused);
        self.sections.update(state, settings, |p| p.tray);
        if self.ui.get_content_height() != self.height {
            self.place();
        }
    }

    #[cfg(test)]
    pub fn height(&self) -> f32 {
        self.height
    }

    fn place(&mut self) {
        let icon = edges(&self.icon);
        let Some((work, scale)) = monitor(POINT {
            x: icon.left,
            y: icon.top,
        }) else {
            return;
        };
        let room = (work.bottom - work.top - 2 * MARGIN) as f32 / scale;
        self.ui.set_per_row(2);
        if self.ui.get_content_height() > room {
            self.ui.set_per_row(4);
        }
        self.height = self.ui.get_content_height();
        let width = self.ui.get_content_width();
        let size = (
            (width * scale).ceil() as i32,
            (self.height * scale).ceil() as i32,
        );
        let (x, y) = position(icon, work, size);
        let window = self.ui.window();
        window.set_size(PhysicalSize::new(size.0 as u32, size.1 as u32));
        window.set_position(PhysicalPosition::new(x, y));
    }
}

impl Drop for Hover {
    fn drop(&mut self) {
        instant::remove();
        let _ = self.ui.hide();
    }
}

/// Windows fades and slides new windows. A popup has to appear at once, and the
/// switch must be set between creation and display, which the toolkit does in one
/// step. A hook on this thread catches that moment and then removes itself.
mod instant {
    use std::{cell::Cell, ptr::null_mut};
    use windows_sys::Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute},
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{
            CWPSTRUCT, CallNextHookEx, GetWindowTextW, HHOOK, SetWindowsHookExW,
            UnhookWindowsHookEx, WH_CALLWNDPROC, WM_SHOWWINDOW,
        },
    };

    thread_local! {
        static HOOK: Cell<HHOOK> = const { Cell::new(null_mut()) };
    }

    pub fn next_window() {
        remove();
        // SAFETY: the callback has the expected signature and stays in this thread.
        HOOK.set(unsafe {
            SetWindowsHookExW(
                WH_CALLWNDPROC,
                Some(watch),
                null_mut(),
                GetCurrentThreadId(),
            )
        });
    }

    pub fn remove() {
        let hook = HOOK.replace(null_mut());
        if !hook.is_null() {
            // SAFETY: the handle came from SetWindowsHookExW and is used once.
            unsafe { UnhookWindowsHookEx(hook) };
        }
    }

    unsafe extern "system" fn watch(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        // SAFETY: for this hook and a non-negative code, l points to a CWPSTRUCT.
        unsafe {
            if code >= 0 {
                let message = &*(l as *const CWPSTRUCT);
                if message.message == WM_SHOWWINDOW && message.wParam != 0 && is_popup(message.hwnd)
                {
                    let on = 1i32;
                    DwmSetWindowAttribute(
                        message.hwnd,
                        DWMWA_TRANSITIONS_FORCEDISABLED as u32,
                        (&raw const on).cast(),
                        size_of::<i32>() as u32,
                    );
                    remove();
                }
            }
            CallNextHookEx(null_mut(), code, w, l)
        }
    }

    /// The panel may open while the hook waits.
    fn is_popup(window: windows_sys::Win32::Foundation::HWND) -> bool {
        let mut title = [0u16; 32];
        // SAFETY: the buffer and its length match.
        let n = unsafe { GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
        String::from_utf16_lossy(&title[..n.max(0) as usize]) == super::TITLE
    }
}

fn edges(r: &Rect) -> RECT {
    let (left, top) = (r.position.x as i32, r.position.y as i32);
    RECT {
        left,
        top,
        right: left + r.size.width as i32,
        bottom: top + r.size.height as i32,
    }
}

pub fn pointer_over(icon: &Rect) -> bool {
    let mut p = POINT { x: 0, y: 0 };
    let r = edges(icon);
    // SAFETY: writes one POINT.
    (unsafe { GetCursorPos(&mut p) } != 0)
        && (r.left..r.right).contains(&p.x)
        && (r.top..r.bottom).contains(&p.y)
}

/// Work area and scale of the monitor under the pointer.
pub fn pointer_monitor() -> Option<(RECT, f32)> {
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: writes one POINT. On failure the origin is a valid choice.
    unsafe { GetCursorPos(&mut p) };
    monitor(p)
}

/// Work area and scale of the monitor that holds a point.
fn monitor(point: POINT) -> Option<(RECT, f32)> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut dpi, mut dpi_y) = (96, 96);
    // SAFETY: a nearest monitor always exists and the outputs are valid.
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
    }
    Some((info.rcWork, dpi as f32 / 96.))
}

/// Centred above the icon, or below it when the taskbar is at the top, always
/// inside the work area.
fn position(icon: RECT, work: RECT, (width, height): (i32, i32)) -> (i32, i32) {
    let x = (icon.left + icon.right - width) / 2;
    let above = icon.top.min(work.bottom) - height - MARGIN;
    let y = if above >= work.top {
        above
    } else {
        icon.bottom.max(work.top) + MARGIN
    };
    (
        x.min(work.right - width - MARGIN).max(work.left + MARGIN),
        y.min(work.bottom - height - MARGIN).max(work.top),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn popup_stays_inside_the_work_area_for_every_taskbar_edge() {
        let size = (300, 400);
        // Bottom, next to the right edge.
        let p = position(rect(1880, 1050, 1904, 1074), rect(0, 0, 1920, 1040), size);
        assert_eq!(p, (1612, 632));
        // Top.
        let p = position(rect(900, 8, 924, 32), rect(0, 40, 1920, 1080), size);
        assert_eq!(p, (762, 48));
        // Left.
        let p = position(rect(10, 1000, 34, 1024), rect(60, 0, 1920, 1080), size);
        assert_eq!(p, (68, 592));
        // Overflow flyout above the taskbar.
        let p = position(rect(1700, 900, 1724, 924), rect(0, 0, 1920, 1040), size);
        assert_eq!(p, (1562, 492));
    }
}
