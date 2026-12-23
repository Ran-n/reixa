/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:14.092936
+ Revised: 	2026/12/23 13:01:56.601809
*/

//! Other programs' windows: listing them and moving them.

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GUI_INMOVESIZE, GUITHREADINFO, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetGUIThreadInfo, GetWindow,
    GetWindowLongW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetForegroundWindow, SetWindowPos, WS_CAPTION,
    WS_EX_TOOLWINDOW, WS_THICKFRAME,
};
use windows_sys::core::BOOL;

use crate::processes::Processes;
use crate::{Edges, edges, text};

/// Another program's window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowNow {
    pub handle: isize,
    /// The program's file name in lower case.
    pub app: String,
    pub title: String,
    pub running: Vec<String>,
    /// The edges the user sees, without the invisible border.
    pub frame: Edges,
    /// Minimised, maximised or being dragged.
    pub busy: bool,
}

/// Every window the user could put in a grid. Reixa's own are left out.
#[must_use]
pub fn open() -> Vec<WindowNow> {
    let mut handles: Vec<isize> = Vec::new();
    // SAFETY: the callback runs only during this call, while `handles` is alive and not otherwise used.
    unsafe { EnumWindows(Some(add), &raw mut handles as LPARAM) };
    let processes = Processes::now();
    handles.into_iter().filter_map(|h| describe(h, &processes)).collect()
}

unsafe extern "system" fn add(h: HWND, handles: LPARAM) -> BOOL {
    if is_ordinary(h) {
        // SAFETY: `handles` is the Vec `open` passed.
        unsafe { &mut *(handles as *mut Vec<isize>) }.push(h as isize);
    }
    1
}

/// Visible, not owned by another window, not a tool window (Alacritty has an invisible one), and with a frame
/// that can be sized.
fn is_ordinary(h: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: queries on a handle, which fail harmlessly when it is gone; the buffer has the size given.
    unsafe {
        DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        let style = GetWindowLongW(h, GWL_STYLE) as u32;
        let tool = GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0;
        let framed = style & WS_THICKFRAME != 0 || style & WS_CAPTION == WS_CAPTION;
        IsWindowVisible(h) != 0 && cloaked == 0 && !tool && framed && GetWindow(h, GW_OWNER).is_null()
    }
}

fn describe(handle: isize, processes: &Processes) -> Option<WindowNow> {
    let h = handle as HWND;
    let mut pid = 0;
    // SAFETY: queries on a handle, which fail harmlessly when it is gone.
    let (thread, busy) = unsafe { (GetWindowThreadProcessId(h, &raw mut pid), IsIconic(h) != 0 || IsZoomed(h) != 0) };
    if pid == std::process::id() {
        return None;
    }
    Some(WindowNow {
        handle,
        app: processes.name(pid),
        title: title(h),
        running: processes.inside(pid),
        frame: frame(h)?.0,
        busy: busy || is_dragged(thread),
    })
}

fn title(h: HWND) -> String {
    let mut buffer = [0u16; 512];
    // SAFETY: the length given is the buffer's.
    unsafe { GetWindowTextW(h, buffer.as_mut_ptr(), buffer.len() as i32) };
    without_symbol(&text(&buffer))
}

/// Terminals put a spinner or a mark before the title; it changes all the time and isn't part of the name.
#[must_use]
pub fn without_symbol(title: &str) -> String {
    title.trim_start_matches(|c: char| !c.is_alphanumeric() && !"([{<\"'/\\.~@#$".contains(c)).trim_end().to_owned()
}

/// The visible edges, and the outer ones that `SetWindowPos` works with.
fn frame(h: HWND) -> Option<(Edges, Edges)> {
    let (mut seen, mut outer) = (RECT::default(), RECT::default());
    // SAFETY: the buffers are RECTs, as both calls expect.
    unsafe {
        if GetWindowRect(h, &raw mut outer) == 0 {
            return None;
        }
        let size = size_of::<RECT>() as u32;
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut seen).cast(), size) != 0 {
            seen = outer;
        }
    }
    Some((edges(seen), edges(outer)))
}

fn is_dragged(thread: u32) -> bool {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // SAFETY: `info` has its size set.
    unsafe { GetGUIThreadInfo(thread, &raw mut info) != 0 && info.flags & GUI_INMOVESIZE != 0 }
}

/// Puts a window's visible edges at `to`, without focusing it or changing which window is on top.
pub fn place(handle: isize, to: Edges) {
    let h = handle as HWND;
    let Some((seen, outer)) = frame(h) else { return };
    let (left, top) = (to.0 - (seen.0 - outer.0), to.1 - (seen.1 - outer.1));
    let (right, bottom) = (to.2 + (outer.2 - seen.2), to.3 + (outer.3 - seen.3));
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
    // SAFETY: a plain call on a handle; it fails harmlessly when the window is gone.
    unsafe { SetWindowPos(h, std::ptr::null_mut(), left, top, right - left, bottom - top, flags) };
}

/// Brings this program's visible window to the front, after the user asked for it.
pub fn focus_own() {
    unsafe extern "system" fn front(h: HWND, _: LPARAM) -> BOOL {
        let mut pid = 0;
        // SAFETY: queries on a handle, which fail harmlessly when it is gone.
        unsafe { GetWindowThreadProcessId(h, &raw mut pid) };
        if pid == std::process::id() && is_ordinary(h) {
            // SAFETY: a plain call on a window of ours.
            unsafe { SetForegroundWindow(h) };
            return 0;
        }
        1
    }
    // SAFETY: the callback uses nothing but the handle it is given.
    unsafe { EnumWindows(Some(front), 0) };
}
