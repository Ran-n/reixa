/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:20.823092
+ Revised: 	2026/12/23 13:01:49.959703
*/

//! The thread that owns the saved document and keeps the windows in place. Everything else asks it.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use reixa_layout::{Cell, Document, Layout, Point, Rect};
use reixa_placement::{Dropped, Engine, Handle, Monitor, Open, State};
use reixa_windows::events::{Drag, Event, Keys, Listener, SharedTargets, active_window, listen};
use reixa_windows::monitors::{self, MonitorInfo};
use reixa_windows::windows;

/// How soon a window that was moved goes back.
const PULSE: Duration = Duration::from_millis(700);
const UNDO_STEPS: usize = 50;

type Edit = Box<dyn FnOnce(&mut Document, &mut Engine) + Send>;

enum Order {
    Happened(Event),
    /// A change to what is saved; with `Undoable` the layouts before it are kept.
    Change(Undo, Edit),
    Undo,
    TogglePause,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undo {
    Undoable,
    /// One of a run, such as a line being dragged: the whole run is undone at once.
    Run,
    Not,
}

/// A window in a cell, for the picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seated {
    pub handle: Handle,
    pub grid: u32,
    pub cell: Cell,
    pub title: String,
    pub app: String,
}

/// What the interface shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub document: Document,
    pub monitors: Vec<MonitorInfo>,
    pub seated: Vec<Seated>,
    /// Every cell of the connected monitors, on the desktop.
    pub cells: Vec<(u32, Cell, Rect)>,
    pub paused: bool,
    pub can_undo: bool,
    /// Shortcuts that aren't in force.
    pub refused: Vec<String>,
    pub save_error: Option<String>,
}

/// The way to the keeper. Dropping it stops the keeper and waits for its last save.
pub struct Keeper {
    orders: Sender<Order>,
    thread: Option<JoinHandle<()>>,
}

impl Keeper {
    /// # Errors
    /// When a thread can't be started.
    pub fn start(document: Document, file: PathBuf, show: impl Fn(Snapshot) + Send + 'static) -> std::io::Result<Self> {
        let (orders, inbox) = channel();
        let work = Work::new(document, file, orders.clone(), Box::new(show));
        let thread = std::thread::Builder::new().name("reixa-keeper".into()).spawn(move || work.run(&inbox))?;
        Ok(Self { orders, thread: Some(thread) })
    }

    pub fn change(&self, undo: Undo, edit: impl FnOnce(&mut Document, &mut Engine) + Send + 'static) {
        self.send(Order::Change(undo, Box::new(edit)));
    }

    pub fn undo(&self) {
        self.send(Order::Undo);
    }

    pub fn toggle_pause(&self) {
        self.send(Order::TogglePause);
    }

    fn send(&self, order: Order) {
        // The keeper ends only when this is dropped, so nothing is lost here.
        let _ = self.orders.send(order);
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.send(Order::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Work {
    now: Snapshot,
    saved: Document,
    file: PathBuf,
    engine: Engine,
    earlier: Vec<Vec<Layout>>,
    in_run: bool,
    orders: Sender<Order>,
    listener: Option<Listener>,
    targets: SharedTargets,
    shown: Option<Snapshot>,
    show: Box<dyn Fn(Snapshot) + Send>,
}

impl Work {
    fn new(document: Document, file: PathBuf, orders: Sender<Order>, show: Box<dyn Fn(Snapshot) + Send>) -> Self {
        Self {
            now: Snapshot { document: document.clone(), ..Snapshot::default() },
            saved: document,
            file,
            engine: Engine::default(),
            earlier: Vec::new(),
            in_run: false,
            orders,
            listener: None,
            targets: SharedTargets::default(),
            shown: None,
            show,
        }
    }

    fn run(mut self, inbox: &Receiver<Order>) {
        self.listen_again();
        self.pulse();
        while self.obey_waiting(inbox) {
            self.pulse();
        }
        self.save();
    }

    /// Waits for an order or the next pulse, then obeys all that are waiting. `false` once told to quit.
    fn obey_waiting(&mut self, inbox: &Receiver<Order>) -> bool {
        let first = inbox.recv_timeout(PULSE).ok();
        for order in first.into_iter().chain(inbox.try_iter()) {
            if matches!(order, Order::Quit) {
                return false;
            }
            self.obey(order);
        }
        true
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Happened(event) => self.happened(event),
            Order::Change(undo, edit) => self.change(undo, edit),
            Order::Undo => {
                if let Some(layouts) = self.earlier.pop() {
                    self.now.document.layouts = layouts;
                    self.engine.clear();
                }
            }
            Order::TogglePause => self.now.paused = !self.now.paused,
            Order::Quit => {}
        }
    }

    fn change(&mut self, undo: Undo, edit: Edit) {
        let (layouts, active) = (self.now.document.layouts.clone(), self.now.document.active);
        let shortcuts = self.now.document.settings.shortcuts.clone();
        edit(&mut self.now.document, &mut self.engine);
        let goes_on = undo == Undo::Run && self.in_run;
        self.in_run = undo == Undo::Run;
        if undo != Undo::Not && !goes_on && layouts != self.now.document.layouts {
            self.earlier.push(layouts);
            let extra = self.earlier.len().saturating_sub(UNDO_STEPS);
            self.earlier.drain(..extra);
        }
        if active != self.now.document.active {
            self.engine.clear();
        }
        if shortcuts != self.now.document.settings.shortcuts {
            self.listen_again();
        }
    }

    fn happened(&mut self, event: Event) {
        match event {
            Event::DragStarted(_) => {}
            Event::DragEnded(drag) => self.dropped(drag),
            Event::Shortcut(0) => self.now.paused = !self.now.paused,
            Event::Shortcut(1) => {
                let d = &mut self.now.document;
                d.active = (d.active + 1) % d.layouts.len().max(1);
                self.engine.clear();
            }
            Event::Shortcut(_) => self.advance(active_window()),
        }
    }

    fn dropped(&mut self, drag: Drag) {
        if self.now.paused || drag.resized {
            return;
        }
        let monitors = areas(&self.now.monitors);
        let Some(w) = windows::open().into_iter().map(to_open).find(|w| w.handle == drag.handle) else { return };
        let pin = drag.shift || !self.now.document.settings.shift_to_pin;
        let how = if pin { Dropped::ToPin } else { Dropped::Plain };
        let at = Point { x: drag.pointer.0, y: drag.pointer.1 };
        if let Some(layout) = self.now.document.layout_mut() {
            self.engine.dropped(layout, &monitors, (&w, at, how));
        }
    }

    fn advance(&mut self, handle: Handle) {
        let Some((grid, cell)) = self.engine.seats().get(&handle).map(|s| (s.grid, s.cell)) else { return };
        let Some(layout) = self.now.document.layout_mut() else { return };
        let cells = layout.grid(grid).map(reixa_layout::Grid::cells).unwrap_or_default();
        let next = cells.iter().position(|c| *c == cell).map_or(0, |i| (i + 1) % cells.len());
        if let Some(next) = cells.get(next) {
            self.engine.move_to(layout, handle, (grid, *next));
        }
    }

    /// Looks at what is open, puts back what moved, saves and shows what changed.
    fn pulse(&mut self) {
        self.now.monitors = monitors::connected();
        if !self.now.paused {
            self.put_back();
        }
        self.now.seated = self.seated();
        self.now.cells = self.cells();
        self.now.can_undo = !self.earlier.is_empty();
        self.save();
        self.share_targets();
        if self.shown.as_ref() != Some(&self.now) {
            (self.show)(self.now.clone());
            self.shown = Some(self.now.clone());
        }
    }

    fn put_back(&mut self) {
        let open: Vec<Open> = windows::open().into_iter().map(to_open).collect();
        let monitors = areas(&self.now.monitors);
        let Some(layout) = self.now.document.layout_mut() else { return };
        for m in self.engine.step(layout, &monitors, &open) {
            windows::place(m.handle, (m.to.left, m.to.top, m.to.right, m.to.bottom));
        }
    }

    fn seated(&self) -> Vec<Seated> {
        let seats = self.engine.seats().iter();
        seats
            .map(|(h, s)| Seated { handle: *h, grid: s.grid, cell: s.cell, title: s.title.clone(), app: s.app.clone() })
            .collect()
    }

    fn save(&mut self) {
        if self.saved == self.now.document {
            return;
        }
        match reixa_storage::save(&self.file, &self.now.document) {
            Ok(()) => {
                self.saved = self.now.document.clone();
                self.now.save_error = None;
            }
            Err(e) => self.now.save_error = Some(e.to_string()),
        }
    }

    fn cells(&self) -> Vec<(u32, Cell, Rect)> {
        let Some(layout) = self.now.document.layout() else { return Vec::new() };
        let monitors = areas(&self.now.monitors);
        let placed = layout.grids.iter().filter_map(|g| Some((g, monitors.iter().find(|m| m.name == g.monitor)?)));
        placed.flat_map(|(g, m)| self.engine.cells_of(g, m.area).into_iter().map(|(c, r)| (g.id, c, r))).collect()
    }

    fn share_targets(&self) {
        let cells = if self.now.paused { Vec::new() } else { self.now.cells.iter().map(|c| to_edges(c.2)).collect() };
        let mut targets = self.targets.lock().unwrap_or_else(PoisonError::into_inner);
        (targets.cells, targets.needs_shift) = (cells, self.now.document.settings.shift_to_pin);
    }

    /// Listens with the shortcuts now in the settings.
    fn listen_again(&mut self) {
        self.listener = None;
        let s = &self.now.document.settings.shortcuts;
        let texts = [s.pause.clone(), s.next_layout.clone(), s.next_cell.clone()];
        // A shortcut that is off or can't be read keeps its number with keys Windows refuses.
        let keys = texts.iter().map(|t| Keys::parse(t).unwrap_or_default()).collect();
        let orders = self.orders.clone();
        let tell = move |event| drop(orders.send(Order::Happened(event)));
        self.listener = listen(keys, Arc::clone(&self.targets), tell).ok();
        let refused = self.listener.as_ref().map(|l| l.refused.clone()).unwrap_or_default();
        self.now.refused = refused.into_iter().map(|i| texts[i].clone()).filter(|t| !t.trim().is_empty()).collect();
    }
}

fn areas(monitors: &[MonitorInfo]) -> Vec<Monitor> {
    monitors.iter().map(|m| Monitor { name: m.name.clone(), area: to_rect(m.area) }).collect()
}

const fn to_rect(e: reixa_windows::Edges) -> Rect {
    Rect::new(e.0, e.1, e.2, e.3)
}

const fn to_edges(r: Rect) -> reixa_windows::Edges {
    (r.left, r.top, r.right, r.bottom)
}

fn to_open(w: windows::WindowNow) -> Open {
    let info = reixa_layout::WindowInfo { app: w.app, title: w.title, running: w.running };
    let state = if w.busy { State::Busy } else { State::Normal };
    Open { handle: w.handle, info, frame: to_rect(w.frame), state }
}
