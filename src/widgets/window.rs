//! A borderless window with per-pixel alpha that never takes the focus.
//!
//! Windows calls the window procedure synchronously, even while the app is
//! borrowed, so it only queues notices. They are handled later by the event loop.
use super::{paint::Canvas, place::Rect};
use std::{cell::RefCell, io, ptr, sync::Once};
use tray_icon::menu::{ContextMenu, Menu};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
    Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, EnumDisplayMonitors, GetMonitorInfoW, HDC,
        HMONITOR, MONITORINFO, MONITORINFOEXW,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture},
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, GetForegroundWindow,
            GetWindowLongPtrW, GetWindowRect, IDC_ARROW, IsWindowVisible, LoadCursorW,
            MA_NOACTIVATE, MONITORINFOF_PRIMARY, PBT_APMRESUMEAUTOMATIC, PostMessageW,
            RegisterClassExW, RegisterWindowMessageW, SPI_SETDESKWALLPAPER, SPI_SETWORKAREA,
            SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
            SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA,
            UPDATELAYEREDWINDOWINFO, UpdateLayeredWindowIndirect, WM_APP, WM_CAPTURECHANGED,
            WM_CLOSE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP,
            WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETTINGCHANGE,
            WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
            WS_POPUP,
        },
    },
};

/// Identifies a window without holding on to it.
pub type Id = usize;

/// Points are in screen coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    Press(Id, (i32, i32)),
    Move(Id, (i32, i32)),
    /// The button went up, or something else took the mouse away.
    Release(Id),
    Menu(Id, (i32, i32)),
    /// Monitors, work area or scale changed, or the computer woke up.
    Screens,
    /// Explorer started again and rebuilt the desktop.
    Shell,
    /// The desktop background or the transparency effects may have changed.
    Wallpaper,
    /// Another window came to the front.
    Foreground,
    /// A moment after the previous one, when the window order is final.
    Settled,
}

thread_local! {
    static QUEUE: RefCell<Vec<Notice>> = const { RefCell::new(Vec::new()) };
    /// Waits for `OPEN_MENU`.
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
}

/// Posted by `Window::open_menu`.
const OPEN_MENU: u32 = WM_APP;

pub fn take() -> Vec<Notice> {
    QUEUE.take()
}

pub fn push(notice: Notice) {
    let first = QUEUE.with_borrow_mut(|queue| {
        let first = queue.is_empty();
        let repeated = matches!(
            notice,
            // Every window receives the broadcasts.
            Notice::Screens | Notice::Shell | Notice::Foreground | Notice::Wallpaper
        ) && queue.contains(&notice);
        match (queue.last_mut(), notice) {
            // Only the newest pointer position matters.
            (Some(Notice::Move(id, at)), Notice::Move(new, to)) if *id == new => *at = to,
            _ if repeated => {}
            _ => queue.push(notice),
        }
        first
    });
    if first {
        crate::desktop::widgets();
    }
}

/// Sent to every top-level window when Explorer creates the taskbar.
fn taskbar_created() -> u32 {
    thread_local! {
        static ID: u32 = {
            let name = wide("TaskbarCreated");
            // SAFETY: the name is NUL terminated.
            unsafe { RegisterWindowMessageW(name.as_ptr()) }
        };
    }
    ID.with(|id| *id)
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let id = hwnd as Id;
    // The pointer is relative to the window where the message was created.
    let pointer = || {
        let origin = rect(hwnd);
        let (x, y) = (l as i16, (l >> 16) as i16);
        (origin.left + i32::from(x), origin.top + i32::from(y))
    };
    match message {
        WM_LBUTTONDOWN => {
            push(Notice::Press(id, pointer()));
            // SAFETY: the window belongs to this thread.
            unsafe { SetCapture(hwnd) };
        }
        // SAFETY: no pointers involved.
        WM_MOUSEMOVE if unsafe { GetCapture() } == hwnd => push(Notice::Move(id, pointer())),
        WM_LBUTTONUP => {
            // Also sends WM_CAPTURECHANGED, which ends the drag.
            // SAFETY: no pointers involved.
            unsafe { ReleaseCapture() };
        }
        WM_CAPTURECHANGED => push(Notice::Release(id)),
        WM_RBUTTONUP => push(Notice::Menu(id, pointer())),
        // Posted, so it arrives from the event loop, when nothing is borrowed.
        // The menu has its own loop, which keeps the app going meanwhile.
        OPEN_MENU => {
            if let Some(menu) = MENU.take() {
                // SAFETY: the window belongs to this thread. If it is destroyed
                // meanwhile, Windows closes the menu.
                unsafe {
                    let before = GetForegroundWindow();
                    menu.show_context_menu_for_hwnd(hwnd as isize, None);
                    // The menu needs the focus, but the widget does not keep it.
                    if GetForegroundWindow() == hwnd && !before.is_null() {
                        SetForegroundWindow(before);
                    }
                }
            }
        }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        // Only the app closes its widgets.
        WM_CLOSE => {}
        WM_DISPLAYCHANGE | WM_DPICHANGED => push(Notice::Screens),
        WM_SETTINGCHANGE if w == SPI_SETWORKAREA as usize => push(Notice::Screens),
        WM_SETTINGCHANGE if w == SPI_SETDESKWALLPAPER as usize => push(Notice::Wallpaper),
        // The colours and the transparency effects of Windows.
        // SAFETY: Windows sends either nothing or a NUL terminated string.
        WM_SETTINGCHANGE if unsafe { named(l, "ImmersiveColorSet") } => push(Notice::Wallpaper),
        WM_POWERBROADCAST if w == PBT_APMRESUMEAUTOMATIC as usize => push(Notice::Screens),
        _ if message == taskbar_created() => push(Notice::Shell),
        // SAFETY: the arguments are the ones Windows sent.
        _ => return unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
    0
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Whether the text of a message is `name`.
///
/// # Safety
/// `text` is zero or points to a NUL terminated UTF-16 string.
unsafe fn named(text: LPARAM, name: &str) -> bool {
    let text = text as *const u16;
    if text.is_null() {
        return false;
    }
    let mut at = 0;
    // SAFETY: reading stops at the first unit that differs, and the NUL at the
    // end of a shorter string differs from every unit of `name`.
    unsafe {
        for expected in name.encode_utf16() {
            if *text.add(at) != expected {
                return false;
            }
            at += 1;
        }
        *text.add(at) == 0
    }
}

fn rect(hwnd: HWND) -> Rect {
    let mut r = RECT::default();
    // SAFETY: writes one RECT. On failure it stays empty.
    unsafe { GetWindowRect(hwnd, &mut r) };
    Rect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

pub struct Window(HWND);

impl Window {
    /// Created hidden and without content.
    pub fn new(title: &str) -> io::Result<Self> {
        static CLASS: Once = Once::new();
        let class = wide("HWMonitor.Widget");
        let title = wide(title);
        // SAFETY: the strings are NUL terminated and outlive the calls, and the
        // procedure has the expected signature.
        let hwnd = unsafe {
            let instance = GetModuleHandleW(ptr::null());
            CLASS.call_once(|| {
                RegisterClassExW(&WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(procedure),
                    hInstance: instance,
                    hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                    lpszClassName: class.as_ptr(),
                    ..Default::default()
                });
            });
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(hwnd))
    }

    pub fn id(&self) -> Id {
        self.0 as Id
    }

    pub fn hwnd(&self) -> HWND {
        self.0
    }

    /// Replaces content, size and position in one step. `dirty` is the part of
    /// the canvas that changed since the last time, or `None` to take it whole.
    pub fn present(
        &self,
        canvas: &Canvas,
        area: &Rect,
        opacity: u8,
        dirty: Option<Rect>,
    ) -> io::Result<()> {
        let dirty = dirty.map(|r| RECT {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        });
        let position = POINT {
            x: area.left,
            y: area.top,
        };
        let size = SIZE {
            cx: area.width(),
            cy: area.height(),
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (u32::from(opacity.min(100)) * 255 / 100) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let origin = POINT { x: 0, y: 0 };
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: ptr::null_mut(),
            pptDst: &position,
            psize: &size,
            hdcSrc: canvas.dc(),
            pptSrc: &origin,
            crKey: 0,
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: dirty.as_ref().map_or(ptr::null(), ptr::from_ref),
        };
        // SAFETY: the canvas is alive and at least as large as the area, and
        // everything that `info` points to outlives the call.
        let done = unsafe { UpdateLayeredWindowIndirect(self.0, &info) };
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Shows a menu at the pointer, once the current work is done.
    pub fn open_menu(&self, menu: Menu) {
        MENU.set(Some(menu));
        // SAFETY: no pointers involved.
        unsafe { PostMessageW(self.0, OPEN_MENU, 0, 0) };
    }

    pub fn move_to(&self, (x, y): (i32, i32)) {
        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        // SAFETY: the window belongs to this thread.
        unsafe { SetWindowPos(self.0, ptr::null_mut(), x, y, 0, 0, flags) };
    }

    pub fn show(&self, visible: bool) {
        // SAFETY: the window belongs to this thread.
        unsafe {
            if (IsWindowVisible(self.0) != 0) != visible {
                ShowWindow(self.0, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        }
    }

    /// Lets every click reach whatever is behind.
    pub fn set_click_through(&self, on: bool) {
        // SAFETY: the window belongs to this thread.
        unsafe {
            let style = GetWindowLongPtrW(self.0, GWL_EXSTYLE);
            let flag = WS_EX_TRANSPARENT as isize;
            let next = if on { style | flag } else { style & !flag };
            if next != style {
                SetWindowLongPtrW(self.0, GWL_EXSTYLE, next);
            }
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: created by this thread and destroyed once.
        unsafe { DestroyWindow(self.0) };
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    /// Device name, such as `\\.\DISPLAY1`.
    pub name: String,
    pub primary: bool,
    pub full: Rect,
    /// Without the taskbar.
    pub work: Rect,
    pub scale: f32,
}

/// The primary one goes first.
pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn add(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        list: LPARAM,
    ) -> windows_sys::core::BOOL {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let (mut dpi, mut dpi_y) = (96, 96);
        // SAFETY: the size says that this is the extended structure, and `list`
        // is the vector passed below, which nothing else uses meanwhile.
        unsafe {
            let base = (&raw mut info).cast::<MONITORINFO>();
            if GetMonitorInfoW(monitor, base) != 0 {
                GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
                let edges = |r: RECT| Rect {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                };
                let end = info.szDevice.iter().position(|c| *c == 0);
                (*(list as *mut Vec<Monitor>)).push(Monitor {
                    name: String::from_utf16_lossy(&info.szDevice[..end.unwrap_or(0)]),
                    primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                    full: edges(info.monitorInfo.rcMonitor),
                    work: edges(info.monitorInfo.rcWork),
                    scale: dpi as f32 / 96.,
                });
            }
        }
        1
    }
    let mut list: Vec<Monitor> = Vec::new();
    // SAFETY: the callback only runs during this call, so `list` is alive.
    unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(add),
            &raw mut list as LPARAM,
        )
    };
    list.sort_by_key(|m| !m.primary);
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;

    fn send(window: &Window, message: u32, (x, y): (i32, i32)) {
        // SAFETY: these messages carry no pointers.
        unsafe { SendMessageW(window.hwnd(), message, 0, ((y << 16) | x) as LPARAM) };
    }

    #[test]
    fn messages_are_queued_without_touching_the_app_and_moves_are_merged() {
        let window = Window::new("test").unwrap();
        window.move_to((100, 50));
        take();
        let id = window.id();
        crate::desktop::while_borrowed(|| {
            send(&window, WM_LBUTTONDOWN, (5, 6));
            send(&window, WM_MOUSEMOVE, (7, 8));
            send(&window, WM_MOUSEMOVE, (9, 8));
            send(&window, WM_LBUTTONUP, (9, 8));
            send(&window, WM_RBUTTONUP, (1, 1));
            send(&window, WM_DISPLAYCHANGE, (0, 0));
            send(&window, WM_DISPLAYCHANGE, (0, 0));
        });
        assert_eq!(
            take(),
            [
                Notice::Press(id, (105, 56)),
                Notice::Move(id, (109, 58)),
                Notice::Release(id),
                Notice::Menu(id, (101, 51)),
                Notice::Screens,
            ]
        );
    }

    #[test]
    fn the_primary_monitor_goes_first() {
        let list = monitors();
        assert!(list[0].primary);
        assert!(list[0].work.width() > 0 && list[0].scale >= 1.);
        assert!(list[0].name.starts_with(r"\\.\"), "{}", list[0].name);
    }
}
