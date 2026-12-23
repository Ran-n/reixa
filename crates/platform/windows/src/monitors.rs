/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:14.027219
+ Revised: 	2026/12/23 12:45:14.027219
*/

//! The connected monitors.

use windows_sys::Win32::Foundation::{LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows_sys::core::BOOL;

use crate::{Edges, edges, text};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorInfo {
    /// The system's name, such as `\\.\DISPLAY2`.
    pub name: String,
    pub bounds: Edges,
    /// Without the taskbar.
    pub area: Edges,
    pub primary: bool,
}

/// Every connected monitor, from left to right.
#[must_use]
pub fn connected() -> Vec<MonitorInfo> {
    let mut found: Vec<MonitorInfo> = Vec::new();
    // SAFETY: the callback runs only during this call, while `found` is alive and not otherwise used.
    unsafe {
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(add), &raw mut found as LPARAM);
    }
    found.sort_by_key(|m| (m.bounds.0, m.bounds.1));
    found
}

unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, found: LPARAM) -> BOOL {
    // SAFETY: `found` is the Vec `connected` passed; an all-zero MONITORINFOEXW is valid.
    let (found, mut info) = unsafe { (&mut *(found as *mut Vec<MonitorInfo>), std::mem::zeroed::<MONITORINFOEXW>()) };
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `info` is a MONITORINFOEXW, as its cbSize says.
    if unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()) } != 0 {
        found.push(MonitorInfo {
            name: text(&info.szDevice),
            bounds: edges(info.monitorInfo.rcMonitor),
            area: edges(info.monitorInfo.rcWork),
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        });
    }
    1
}
