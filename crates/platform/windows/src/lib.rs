/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.985432
+ Revised: 	2026/12/23 18:39:22.125024
*/

//! What Reixa asks of Windows. Every rectangle is (left, top, right, bottom) in real pixels.
#![cfg(windows)]

pub mod autostart;
pub mod events;
pub mod instance;
pub mod monitors;
pub mod overlay;
mod processes;
pub mod windows;

/// Left, top, right, bottom.
pub type Edges = (i32, i32, i32, i32);

/// Makes every coordinate a real pixel on every monitor. Called once, before any window exists.
pub fn use_real_pixels() {
    use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
    // SAFETY: a plain call; it fails harmlessly when the awareness is already set.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Whether the user lets windows animate, from the accessibility settings.
#[must_use]
pub fn animations_are_on() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
    let mut on = 1_i32;
    // SAFETY: `on` is the 4-byte buffer this question fills; when it fails it stays 1.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    on != 0
}

const fn edges(r: windows_sys::Win32::Foundation::RECT) -> Edges {
    (r.left, r.top, r.right, r.bottom)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}
