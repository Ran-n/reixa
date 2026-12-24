/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.905742
+ Revised: 	2026/12/24 17:44:25.675849
*/

//! Drags of other programs' windows, and the global shortcuts, told as they happen.

use std::cell::RefCell;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey,
    VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, GetCursorPos, GetMessageW, GetWindowRect,
    IsWindow, KillTimer, MSG, PostThreadMessageW, SPI_GETDRAGFULLWINDOWS, SetTimer, SystemParametersInfoW,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_HOTKEY, WM_QUIT, WM_TIMER,
};

use windows_sys::core::BOOL;

use crate::Edges;
use crate::overlay::{self, Overlay};

/// How often the highlighted cells follow the pointer and the Shift key, in milliseconds.
const FOLLOW: u32 = 30;

/// What a drag shows; the owner keeps it up to date.
#[derive(Clone, Debug, Default)]
pub struct Targets {
    pub cells: Vec<Edges>,
    pub key: HeldKey,
}

/// The key that lets a dragged window join.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeldKey {
    #[default]
    Shift,
    Ctrl,
    Alt,
    /// It always joins.
    None,
}

impl HeldKey {
    /// The key that, held as well, makes the window change places with the one in the cell. Not Ctrl for Alt: AltGr
    /// counts as both.
    #[must_use]
    pub const fn to_swap(self) -> Self {
        match self {
            Self::Ctrl | Self::Alt => Self::Shift,
            Self::Shift | Self::None => Self::Ctrl,
        }
    }

    /// What a window let go of now would do.
    #[must_use]
    pub fn landing(self, is_down: impl Fn(Self) -> bool) -> Landing {
        match (is_down(self), is_down(self.to_swap())) {
            (false, _) => Landing::Plain,
            (true, false) => Landing::Join,
            (true, true) => Landing::Swap,
        }
    }

    fn is_down(self) -> bool {
        let key = match self {
            Self::Shift => VK_SHIFT,
            Self::Ctrl => VK_CONTROL,
            Self::Alt => VK_MENU,
            Self::None => return true,
        };
        // SAFETY: the query has no preconditions.
        unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
    }
}

/// What letting go of a dragged window asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// Just to be moved.
    Plain,
    /// The cell under the pointer, on top of whoever is there.
    Join,
    /// The cell under the pointer, changing places with the window there.
    Swap,
}

pub type SharedTargets = Arc<Mutex<Targets>>;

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
    pub landing: Landing,
    /// It went somewhere else; `false` for a resize or a mere click on the title bar.
    pub moved: bool,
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

/// The drag going on.
#[derive(Clone, Copy)]
struct Started {
    handle: isize,
    before: Edges,
    /// It was seen away from where it began, even if it is back by the time the drag ends.
    moved: bool,
    /// Where the pointer took the window, when Windows drags only its outline: the window itself then stays where it
    /// is until the drag ends.
    outline_from: Option<(i32, i32)>,
}

impl Started {
    fn new(h: HWND) -> Self {
        let outline_from = drags_outline().then(pointer);
        Self { handle: h as isize, before: outer(h), moved: false, outline_from }
    }

    /// Whether the window, or its outline, is being taken somewhere.
    fn is_on_its_way(&self) -> bool {
        self.moved || self.outline_from.is_some_and(|from| was_carried(self.before, from, pointer()))
    }

    fn look(&mut self) {
        self.moved |= was_moved(self.before, outer(self.handle as HWND));
    }
}

type Tell = Box<dyn Fn(Event)>;

thread_local! {
    static TELL: RefCell<Option<Tell>> = const { RefCell::new(None) };
    static TARGETS: RefCell<SharedTargets> = RefCell::default();
    static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) };
    static STARTED: RefCell<Option<Started>> = const { RefCell::new(None) };
}

/// Starts listening on a thread of its own.
///
/// # Errors
/// When the thread can't be started.
pub fn listen(
    shortcuts: Vec<Keys>,
    targets: SharedTargets,
    tell: impl Fn(Event) + Send + 'static,
) -> std::io::Result<Listener> {
    let (ready, started) = mpsc::channel();
    let thread = std::thread::Builder::new().name("reixa-events".into()).spawn(move || {
        TELL.set(Some(Box::new(tell)));
        TARGETS.set(targets);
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
        if msg.message == WM_TIMER {
            follow_drag();
        }
        // SAFETY: as above.
        unsafe { DispatchMessageW(&raw const msg) };
    }
}

/// Shows the cells while a window that would join is moved over one of them.
fn follow_drag() {
    let targets = TARGETS.with_borrow(|t| t.lock().unwrap_or_else(PoisonError::into_inner).clone());
    let moving = STARTED.with_borrow_mut(|s| {
        // a program that ends with its window in the user's hand never says that the drag ended
        // SAFETY: the query has no preconditions.
        s.as_mut().filter(|s| unsafe { IsWindow(s.handle as HWND) } != 0).is_some_and(|s| {
            s.look();
            s.is_on_its_way()
        })
    });
    let landing = targets.key.landing(HeldKey::is_down);
    let wanted = moving && landing != Landing::Plain && overlay::is_pointed_at(&targets.cells);
    OVERLAY.with_borrow_mut(|overlay| match overlay {
        Some(shown) if wanted && shown.landing == landing => shown.follow_pointer(),
        _ if wanted => *overlay = Some(Overlay::show(&targets.cells, landing)),
        _ => *overlay = None,
    });
}

fn say(event: Event) {
    TELL.with_borrow(|tell| {
        if let Some(tell) = tell {
            tell(event);
        }
    });
}

thread_local! {
    static TIMER: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

unsafe extern "system" fn on_drag(_: HWINEVENTHOOK, event: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    let handle = h as isize;
    if event == EVENT_SYSTEM_MOVESIZESTART {
        STARTED.set(Some(Started::new(h)));
        // SAFETY: a timer without a window posts to this thread; it is killed when the drag ends.
        TIMER.set(unsafe { SetTimer(std::ptr::null_mut(), 0, FOLLOW, None) });
        return say(Event::DragStarted(handle));
    }
    // SAFETY: the timer is this thread's; one that is gone is refused harmlessly.
    unsafe { KillTimer(std::ptr::null_mut(), TIMER.take()) };
    OVERLAY.set(None);
    let started = STARTED.take().filter(|s| s.handle == handle);
    let key = TARGETS.with_borrow(|t| t.lock().unwrap_or_else(PoisonError::into_inner).key);
    let landing = key.landing(HeldKey::is_down);
    let moved = started.is_some_and(|mut s| {
        s.look();
        s.moved
    });
    say(Event::DragEnded(Drag { handle, pointer: pointer(), landing, moved }));
}

fn pointer() -> (i32, i32) {
    let mut p = POINT::default();
    // SAFETY: `p` is a valid buffer.
    unsafe { GetCursorPos(&raw mut p) };
    (p.x, p.y)
}

/// Whether "Show window contents while dragging" is off, as it often is over a remote desktop.
fn drags_outline() -> bool {
    let mut whole: BOOL = 1;
    // SAFETY: the buffer is the BOOL this query fills in.
    unsafe { SystemParametersInfoW(SPI_GETDRAGFULLWINDOWS, 0, (&raw mut whole).cast(), 0) };
    whole == 0
}

fn outer(h: HWND) -> Edges {
    let mut r = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: `r` is a valid buffer.
    unsafe { GetWindowRect(h, &raw mut r) };
    crate::edges(r)
}

/// Tells a move from a resize, which leaves at least one side and the top or the bottom where they were. The
/// size alone doesn't tell: Windows changes it when a window goes to a monitor with another scale.
#[must_use]
pub const fn was_moved(before: Edges, now: Edges) -> bool {
    let across = before.0 != now.0 && before.2 != now.2;
    let down = before.1 != now.1 && before.3 != now.3;
    across || down
}

/// Whether the pointer took a window from inside its frame, not from an edge, and is no longer where it took it.
#[must_use]
pub const fn was_carried(window: Edges, from: (i32, i32), now: (i32, i32)) -> bool {
    const FRAME: i32 = 8;
    const STILL: i32 = 4;
    let inside = from.0 >= window.0 + FRAME
        && from.0 < window.2 - FRAME
        && from.1 >= window.1 + FRAME
        && from.1 < window.3 - FRAME;
    inside && ((now.0 - from.0).abs() > STILL || (now.1 - from.1).abs() > STILL)
}

impl Keys {
    /// Reads `Ctrl+Alt+P`. Letters, digits, F1 to F24 and the arrows work, always with a modifier.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut keys = Self::default();
        let mut parts: Vec<String> = text.split('+').map(|p| p.trim().to_lowercase()).collect();
        keys.key = key_code(&parts.pop()?)?;
        for part in parts {
            keys.held |= match part.as_str() {
                "ctrl" => CTRL,
                "alt" => ALT,
                "shift" => SHIFT,
                "win" => WIN,
                _ => return None,
            };
        }
        (keys.held != 0).then_some(keys)
    }
}

fn key_code(name: &str) -> Option<u32> {
    let mut letters = name.chars();
    if let (Some(c), None) = (letters.next(), letters.next()) {
        return c.is_ascii_alphanumeric().then_some(c.to_ascii_uppercase() as u32);
    }
    match name {
        "left" => Some(0x25),
        "up" => Some(0x26),
        "right" => Some(0x27),
        "down" => Some(0x28),
        _ => name.strip_prefix('f')?.parse().ok().filter(|n| (1..=24).contains(n)).map(|n: u32| 0x6f + n),
    }
}

/// The window the user is working in.
#[must_use]
pub fn active_window() -> isize {
    // SAFETY: the query has no preconditions.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() as isize }
}
