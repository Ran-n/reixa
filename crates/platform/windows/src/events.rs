/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.905742
+ Revised: 	2026/12/23 12:45:13.905742
*/

//! Drags of other programs' windows, and the global shortcuts, told as they happen.

use std::cell::RefCell;
use std::sync::mpsc;
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey,
    VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, GetCursorPos, GetMessageW, GetWindowRect,
    MSG, PostThreadMessageW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_HOTKEY, WM_QUIT,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    DragStarted(isize),
    DragEnded(Drag),
    /// The number of the shortcut in the list given to `listen`.
    Shortcut(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drag {
    pub handle: isize,
    pub pointer: (i32, i32),
    pub shift: bool,
    /// Its size changed, so it was resized rather than moved.
    pub resized: bool,
}

/// A global shortcut: the modifiers and a virtual key code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    /// The sum of `CTRL`, `ALT`, `SHIFT` and `WIN` that are held.
    pub held: u32,
    pub key: u32,
}

pub const CTRL: u32 = MOD_CONTROL;
pub const ALT: u32 = MOD_ALT;
pub const SHIFT: u32 = MOD_SHIFT;
pub const WIN: u32 = MOD_WIN;

/// Listens until dropped.
pub struct Listener {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
    /// Shortcuts another program already holds, by number.
    pub refused: Vec<usize>,
}

type Tell = Box<dyn Fn(Event)>;

thread_local! {
    static TELL: RefCell<Option<Tell>> = const { RefCell::new(None) };
    static STARTED: RefCell<Option<(isize, (i32, i32))>> = const { RefCell::new(None) };
}

/// Starts listening on a thread of its own.
///
/// # Errors
/// When the thread can't be started.
pub fn listen(shortcuts: Vec<Keys>, tell: impl Fn(Event) + Send + 'static) -> std::io::Result<Listener> {
    let (ready, started) = mpsc::channel();
    let thread = std::thread::Builder::new().name("reixa-events".into()).spawn(move || {
        TELL.set(Some(Box::new(tell)));
        let refused = shortcuts.iter().enumerate().filter(|(i, k)| !register(*i, **k)).map(|(i, _)| i).collect();
        // SAFETY: the hook calls back on this thread, from the message loop below, and is removed after it.
        unsafe {
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            let (first, last) = (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND);
            let hook = SetWinEventHook(first, last, std::ptr::null_mut(), Some(on_drag), 0, 0, flags);
            let _ = ready.send((GetCurrentThreadId(), refused));
            run_messages();
            UnhookWinEvent(hook);
        }
        for i in 0..shortcuts.len() {
            // SAFETY: a plain call; a number that isn't registered is refused harmlessly.
            unsafe { UnregisterHotKey(std::ptr::null_mut(), i as i32) };
        }
    })?;
    let (thread_id, refused) = started.recv().map_err(std::io::Error::other)?;
    Ok(Listener { thread_id, thread: Some(thread), refused })
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: a plain call; it fails harmlessly when the thread is gone.
        unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn register(number: usize, k: Keys) -> bool {
    // SAFETY: a plain call; without a window the messages come to this thread.
    unsafe { RegisterHotKey(std::ptr::null_mut(), number as i32, k.held | MOD_NOREPEAT, k.key) != 0 }
}

fn run_messages() {
    let mut msg = MSG::default();
    // SAFETY: `msg` is a valid buffer for both calls.
    while unsafe { GetMessageW(&raw mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        if msg.message == WM_HOTKEY {
            say(Event::Shortcut(msg.wParam));
        }
        // SAFETY: as above.
        unsafe { DispatchMessageW(&raw const msg) };
    }
}

fn say(event: Event) {
    TELL.with_borrow(|tell| {
        if let Some(tell) = tell {
            tell(event);
        }
    });
}

unsafe extern "system" fn on_drag(_: HWINEVENTHOOK, event: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    let (handle, size) = (h as isize, size_of_window(h));
    if event == EVENT_SYSTEM_MOVESIZESTART {
        STARTED.set(Some((handle, size)));
        return say(Event::DragStarted(handle));
    }
    let before = STARTED.take().filter(|(started, _)| *started == handle);
    let mut p = POINT::default();
    // SAFETY: `p` is a valid buffer; the key query has no preconditions.
    let shift = unsafe {
        GetCursorPos(&raw mut p);
        GetAsyncKeyState(i32::from(VK_SHIFT)) < 0
    };
    let resized = before.is_none_or(|(_, before)| before != size);
    say(Event::DragEnded(Drag { handle, pointer: (p.x, p.y), shift, resized }));
}

fn size_of_window(h: HWND) -> (i32, i32) {
    let mut r = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: `r` is a valid buffer.
    unsafe { GetWindowRect(h, &raw mut r) };
    (r.right - r.left, r.bottom - r.top)
}
