/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.942812
+ Revised: 	2026/12/23 22:16:48.316636
*/

//! One Reixa per user session; a second start asks the first to show its window, or to quit.

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};

use crate::wide;

const QUIT: u32 = WAIT_OBJECT_0 + 1;

/// Held for as long as this is the running copy.
pub struct Instance {
    show: Signal,
    quit: Signal,
}

/// What a second start wants from the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Window,
    Nothing,
}

/// What another start asked of this copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Show,
    Quit,
}

impl Instance {
    /// This copy's mark, or `None` when another copy runs; that one is then asked to show itself if `show`.
    #[must_use]
    pub fn claim(name: &str, show: Show) -> Option<Self> {
        let (window, taken) = Signal::open(name);
        if taken {
            if show == Show::Window {
                window.send();
            }
            return None;
        }
        Some(Self { show: window, quit: Signal::open(&quit_name(name)).0 })
    }

    /// Waits until another start asks for something. `None` when waiting isn't possible.
    #[must_use]
    pub fn wait_for_request(&self) -> Option<Request> {
        let both = [self.show.0, self.quit.0];
        // SAFETY: both handles are open for as long as `self`, and the count is the array's.
        match unsafe { WaitForMultipleObjects(both.len() as u32, both.as_ptr(), 0, INFINITE) } {
            WAIT_OBJECT_0 => Some(Request::Show),
            QUIT => Some(Request::Quit),
            _ => None,
        }
    }
}

/// Asks the running copy to quit. `false` when none runs.
#[must_use]
pub fn ask_to_quit(name: &str) -> bool {
    let (quit, runs) = Signal::open(&quit_name(name));
    if runs {
        quit.send();
    }
    runs
}

fn quit_name(name: &str) -> String {
    format!("{name}-quit")
}

/// A named event, which is reset by whoever waits for it.
struct Signal(HANDLE);

// SAFETY: an event handle may be used from any thread.
unsafe impl Send for Signal {}
// SAFETY: as above.
unsafe impl Sync for Signal {}

impl Signal {
    /// The event of this session with that name, and whether another program already had it.
    fn open(name: &str) -> (Self, bool) {
        let name = wide(&format!("Local\\{name}"));
        // SAFETY: `name` ends in a zero and outlives the call; the handle is owned by `Self`.
        unsafe {
            let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
            (Self(event), GetLastError() == ERROR_ALREADY_EXISTS)
        }
    }

    fn send(&self) {
        // SAFETY: the handle is open.
        unsafe { SetEvent(self.0) };
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        // SAFETY: the handle is open and not used again.
        unsafe { CloseHandle(self.0) };
    }
}
