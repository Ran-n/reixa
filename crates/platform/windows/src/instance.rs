/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.942812
+ Revised: 	2026/12/23 12:45:13.942812
*/

//! One Reixa per user session; a second start asks the first to show its window.

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};

use crate::wide;

/// Held for as long as this is the running copy.
pub struct Instance(HANDLE);

// SAFETY: an event handle may be used from any thread.
unsafe impl Send for Instance {}
// SAFETY: as above.
unsafe impl Sync for Instance {}

impl Instance {
    /// This copy's mark, or `None` when another copy runs; that one is then asked to show itself if `show`.
    #[must_use]
    pub fn claim(name: &str, show: Show) -> Option<Self> {
        let name = wide(&format!("Local\\{name}"));
        // SAFETY: `name` ends in a zero and outlives the call; the handle is owned by `Self`.
        let (event, taken) = unsafe {
            let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
            (Self(event), GetLastError() == ERROR_ALREADY_EXISTS)
        };
        if taken && show == Show::Window {
            // SAFETY: the handle is open.
            unsafe { SetEvent(event.0) };
        }
        (!taken).then_some(event)
    }

    /// Waits until another start asks for the window. `false` when waiting isn't possible.
    #[must_use]
    pub fn wait_for_request(&self) -> bool {
        // SAFETY: the handle is open for as long as `self`.
        unsafe { WaitForSingleObject(self.0, INFINITE) == WAIT_OBJECT_0 }
    }
}

/// What a second start wants from the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Window,
    Nothing,
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: the handle is open and not used again.
        unsafe { CloseHandle(self.0) };
    }
}
