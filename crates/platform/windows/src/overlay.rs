/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:24.007094
+ Revised: 	2026/12/23 15:49:19.186655
*/

//! See-through cells shown over the desktop while the user drags a window over a grid. They never take
//! focus or clicks.

use std::cell::Cell;
use std::sync::Once;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::CreateSolidBrush;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, LWA_ALPHA, RegisterClassW, SW_SHOWNOACTIVATE,
    SetLayeredWindowAttributes, ShowWindow, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::{Edges, wide};

const CLASS: &str = "ReixaCell";
/// Blue, as 0x00BBGGRR.
const COLOUR: u32 = 0x00d6_4732;
const GAP: i32 = 6;
const FAINT: u8 = 70;
const STRONG: u8 = 150;

/// The cells on the screen; they go when this is dropped. Used on the thread that made it.
pub struct Overlay {
    cells: Vec<(HWND, Edges)>,
    lit: Cell<Option<usize>>,
}

impl Overlay {
    #[must_use]
    pub fn show(cells: &[Edges]) -> Self {
        register_class();
        let cells = cells.iter().filter_map(|e| Some((cell(*e)?, *e))).collect();
        let overlay = Self { cells, lit: Cell::new(None) };
        overlay.follow_pointer();
        overlay
    }

    /// Lights up the cell under the pointer.
    pub fn follow_pointer(&self) {
        let p = pointer();
        let now = self.cells.iter().position(|(_, e)| holds(e, p));
        let before = self.lit.replace(now);
        if before != now {
            before.into_iter().for_each(|i| set_strength(self.cells[i].0, FAINT));
            now.into_iter().for_each(|i| set_strength(self.cells[i].0, STRONG));
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        for (h, _) in &self.cells {
            // SAFETY: the window was made on this thread and is destroyed once.
            unsafe { DestroyWindow(*h) };
        }
    }
}

/// Whether the pointer is on one of the cells.
#[must_use]
pub fn is_pointed_at(cells: &[Edges]) -> bool {
    let p = pointer();
    cells.iter().any(|e| holds(e, p))
}

fn pointer() -> POINT {
    let mut p = POINT::default();
    // SAFETY: `p` is a valid buffer.
    unsafe { GetCursorPos(&raw mut p) };
    p
}

const fn holds(e: &Edges, p: POINT) -> bool {
    p.x >= e.0 && p.x < e.2 && p.y >= e.1 && p.y < e.3
}

fn register_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let name = wide(CLASS);
        // SAFETY: `name` lives through the call, which copies it; the brush lives as long as the program.
        unsafe {
            let brush = CreateSolidBrush(COLOUR);
            let class = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                lpszClassName: name.as_ptr(),
                hbrBackground: brush,
                ..Default::default()
            };
            RegisterClassW(&raw const class);
        }
    });
}

fn cell(e: Edges) -> Option<HWND> {
    let name = wide(CLASS);
    let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    let (x, y, w, t) = (e.0 + GAP, e.1 + GAP, e.2 - e.0 - 2 * GAP, e.3 - e.1 - 2 * GAP);
    let none = std::ptr::null_mut();
    // SAFETY: the class is registered, and the names live through the calls.
    unsafe {
        let title = [0u16];
        let null = std::ptr::null();
        let h = CreateWindowExW(style, name.as_ptr(), title.as_ptr(), WS_POPUP, x, y, w, t, none, none, none, null);
        if h.is_null() {
            return None;
        }
        set_strength(h, FAINT);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        Some(h)
    }
}

fn set_strength(h: HWND, alpha: u8) {
    // SAFETY: a plain call on a window of ours.
    unsafe { SetLayeredWindowAttributes(h, 0, alpha, LWA_ALPHA) };
}
