//! Keeps every widget at its level of the window order.
//!
//! "Show desktop" does not hide other windows: Explorer lifts the desktop above
//! them. A hidden marker at the bottom of the order tells both states apart,
//! because the desktop is normally the only thing below it. While the desktop is
//! up, its widgets become topmost, the one level it does not reach.
use super::{
    place::Rect,
    window::{self, Monitor, Notice, Window},
};
use crate::settings::Layer;
use std::{io, iter, ptr};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        WindowsAndMessaging::{
            EVENT_SYSTEM_FOREGROUND, FindWindowExW, GW_HWNDNEXT, GWL_STYLE, GetClassNameW,
            GetForegroundWindow, GetShellWindow, GetWindow, GetWindowLongPtrW, GetWindowRect,
            GetWindowThreadProcessId, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, IsWindowVisible,
            IsZoomed, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, WINEVENT_OUTOFCONTEXT,
            WS_CAPTION,
        },
    },
};

pub struct Stack {
    marker: Window,
    hook: HWINEVENTHOOK,
    /// Explorer is showing the desktop over the other windows.
    pub raised: bool,
}

unsafe extern "system" fn foreground(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    window::push(Notice::Foreground);
}

impl Stack {
    pub fn new() -> io::Result<Self> {
        let marker = Window::new("HW Monitor")?;
        order(marker.hwnd(), HWND_BOTTOM);
        // SAFETY: the callback has the expected signature. Out of context means
        // that it runs in this thread, from the message loop.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                ptr::null_mut(),
                Some(foreground),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        Ok(Self {
            marker,
            hook,
            raised: false,
        })
    }

    /// Returns whether the state changed since the last call.
    pub fn refresh(&mut self) -> bool {
        self.compare(desktop())
    }

    fn compare(&mut self, desktop: Option<HWND>) -> bool {
        // Without a desktop, Explorer is restarting and nothing covers us.
        let raised = desktop.is_some_and(|d| !below(self.marker.hwnd()).any(|w| w == d));
        let changed = raised != self.raised;
        self.raised = raised;
        changed
    }

    pub fn place(&self, window: &Window, layer: Layer) {
        let hwnd = window.hwnd();
        match layer {
            Layer::Top => order(hwnd, HWND_TOPMOST),
            Layer::Desktop if self.raised => order(hwnd, HWND_TOPMOST),
            Layer::Normal => order(hwnd, HWND_NOTOPMOST),
            Layer::Desktop | Layer::Bottom => {
                order(hwnd, HWND_NOTOPMOST);
                order(hwnd, HWND_BOTTOM);
            }
        }
    }

    /// For a desktop that was just created: the marker goes back to the bottom.
    pub fn reset(&mut self) {
        order(self.marker.hwnd(), HWND_BOTTOM);
        self.refresh();
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        if !self.hook.is_null() {
            // SAFETY: the handle came from SetWinEventHook and is used once.
            unsafe { UnhookWinEvent(self.hook) };
        }
    }
}

fn order(hwnd: HWND, after: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: the window belongs to this thread.
    unsafe { SetWindowPos(hwnd, after, 0, 0, 0, 0, flags) };
}

/// Windows behind this one, from front to back.
fn below(hwnd: HWND) -> impl Iterator<Item = HWND> {
    let next = |w: &HWND| {
        // SAFETY: no pointers involved. A closed window gives null.
        Some(unsafe { GetWindow(*w, GW_HWNDNEXT) }).filter(|w| !w.is_null())
    };
    // The order may change while it is read, so the walk has a limit.
    iter::successors(next(&hwnd), next).take(5000)
}

/// The top-level window that holds the icons. Since Windows 11 24H2 it is
/// `Progman`; before that it could be a `WorkerW`.
fn desktop() -> Option<HWND> {
    let icons: Vec<u16> = "SHELLDLL_DefView\0".encode_utf16().collect();
    let worker: Vec<u16> = "WorkerW\0".encode_utf16().collect();
    // SAFETY: the names are NUL terminated.
    unsafe {
        let shell = GetShellWindow();
        let holds =
            |w: HWND| !FindWindowExW(w, ptr::null_mut(), icons.as_ptr(), ptr::null()).is_null();
        if shell.is_null() || holds(shell) {
            return Some(shell).filter(|w| !w.is_null());
        }
        let next = |w: HWND| {
            Some(FindWindowExW(
                ptr::null_mut(),
                w,
                worker.as_ptr(),
                ptr::null(),
            ))
            .filter(|w| !w.is_null())
        };
        iter::successors(next(ptr::null_mut()), |w| next(*w))
            .take(100)
            .find(|w| holds(*w))
            .or(Some(shell))
    }
}

/// A window in front that hides the desktop of one monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    /// Name of the monitor.
    pub monitor: String,
    /// The whole monitor, as in full screen. Otherwise only its work area, as a
    /// maximised window does: the taskbar and topmost windows stay in sight.
    pub full: bool,
}

/// What the window in front of another program hides, if anything.
pub fn cover(monitors: &[Monitor]) -> Option<Cover> {
    let mut edges = RECT::default();
    let mut class = [0u16; 64];
    let (mut process, mut cloaked) = (0, 0u32);
    // SAFETY: the outputs are valid and their sizes match.
    let (name, maximized) = unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || GetWindowRect(hwnd, &mut edges) == 0 {
            return None;
        }
        // A title bar tells a maximised window from a full-screen one that
        // keeps the maximised state.
        let maximized =
            IsZoomed(hwnd) != 0 && GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_CAPTION as isize != 0;
        GetWindowThreadProcessId(hwnd, &mut process);
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        (
            String::from_utf16_lossy(&class[..n.max(0) as usize]),
            maximized,
        )
    };
    if process == std::process::id() || cloaked != 0 || is_shell(&name) {
        return None;
    }
    let edges = Rect {
        left: edges.left,
        top: edges.top,
        right: edges.right,
        bottom: edges.bottom,
    };
    classify(&edges, maximized, monitors)
}

/// A maximised window covers the work area of its monitor. Anything else has
/// to cover the whole monitor: with a taskbar that hides itself, a maximised
/// window reaches every edge too, but it still leaves topmost windows in sight.
fn classify(window: &Rect, maximized: bool, monitors: &[Monitor]) -> Option<Cover> {
    monitors.iter().find_map(|m| {
        let full = !maximized && covers(window, &m.full);
        (full || maximized && covers(window, &m.work)).then(|| Cover {
            monitor: m.name.clone(),
            full,
        })
    })
}

/// The desktop, the task view and the window switcher also fill the screen.
fn is_shell(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW") || class.starts_with("XamlExplorerHost")
}

/// A maximised window leaves room for the taskbar, so reaching every edge of the
/// monitor is what tells full screen apart.
fn covers(window: &Rect, monitor: &Rect) -> bool {
    window.left <= monitor.left
        && window.top <= monitor.top
        && window.right >= monitor.right
        && window.bottom >= monitor.bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bottom_window_stays_over_the_desktop() {
        // A session without Explorer, such as a build server, has no desktop.
        let Some(desktop) = desktop() else { return };
        let mut stack = Stack::new().unwrap();
        assert!(!stack.refresh());
        let window = Window::new("test").unwrap();
        for layer in [Layer::Desktop, Layer::Top, Layer::Bottom] {
            stack.place(&window, layer);
            assert!(below(window.hwnd()).any(|w| w == desktop), "{layer:?}");
        }
        stack.place(&window, Layer::Top);
        assert!(below(window.hwnd()).any(|w| w == stack.marker.hwnd()));
    }

    #[test]
    fn desktop_widgets_rise_over_a_lifted_desktop_and_come_back() {
        let mut stack = Stack::new().unwrap();
        let widget = Window::new("widget").unwrap();
        // Plays the part of the desktop, which tests must not touch.
        let desktop = Window::new("desktop").unwrap();
        stack.place(&widget, Layer::Desktop);
        order(desktop.hwnd(), HWND_BOTTOM);
        assert!(!stack.compare(Some(desktop.hwnd())));

        order(desktop.hwnd(), HWND_TOPMOST);
        order(desktop.hwnd(), HWND_NOTOPMOST);
        assert!(stack.compare(Some(desktop.hwnd())));
        assert!(below(desktop.hwnd()).any(|w| w == widget.hwnd()));
        stack.place(&widget, Layer::Desktop);
        assert!(below(widget.hwnd()).any(|w| w == desktop.hwnd()));
        assert!(!stack.compare(Some(desktop.hwnd())));
    }

    #[test]
    fn only_windows_that_reach_every_edge_cover_a_monitor() {
        let monitor = Rect::new((0, 0), (1920, 1080));
        assert!(covers(&monitor, &monitor));
        // Maximised, with the taskbar visible.
        assert!(!covers(&Rect::new((-8, -8), (1936, 1056)), &monitor));
        assert!(!covers(&Rect::new((1920, 0), (1920, 1080)), &monitor));
        assert!(is_shell("Progman") && !is_shell("Chrome_WidgetWin_1"));
    }

    #[test]
    fn maximised_windows_cover_the_work_area_and_full_screen_the_monitor() {
        let monitor = |name: &str, x, taskbar| Monitor {
            name: name.into(),
            primary: x == 0,
            full: Rect::new((x, 0), (1920, 1080)),
            work: Rect::new((x, 0), (1920, 1080 - taskbar)),
            scale: 1.,
        };
        let monitors = [monitor("A", 0, 48), monitor("B", 1920, 0)];
        let cover = |monitor: &str, full| {
            Some(Cover {
                monitor: monitor.into(),
                full,
            })
        };
        let maximised = Rect::new((-8, -8), (1936, 1048));
        assert_eq!(classify(&maximised, true, &monitors), cover("A", false));
        // The same size without being maximised: a window that was resized.
        assert_eq!(classify(&maximised, false, &monitors), None);
        let screen = Rect::new((0, 0), (1920, 1080));
        assert_eq!(classify(&screen, false, &monitors), cover("A", true));
        // A taskbar that hides itself leaves the work area as big as the screen.
        let wide = Rect::new((1912, -8), (1936, 1096));
        assert_eq!(classify(&wide, true, &monitors), cover("B", false));
        assert_eq!(
            classify(&Rect::new((1920, 0), (1920, 1080)), false, &monitors),
            cover("B", true)
        );
        let small = Rect::new((100, 100), (800, 600));
        assert_eq!(classify(&small, true, &monitors), None);
        assert_eq!(classify(&small, false, &monitors), None);
    }
}
