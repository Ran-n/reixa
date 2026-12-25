/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:20.823092
+ Revised: 	2026/12/25 16:57:41.160302
*/

//! The thread that owns the saved document and keeps the windows in place. Everything else asks it.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use reixa_layout::{Cell, Document, DragKey, Point, Rect};
use reixa_placement::{Dropped, Engine, Handle, Monitor, Open, State};
use reixa_windows::events::{Drag, Event, HeldKey, Keys, Landing, Listener, SharedTargets, active_window, listen};
use reixa_windows::monitors::{self, MonitorInfo};
use reixa_windows::windows;

use crate::history::{History, Undo};

/// How soon a window that was moved goes back.
const PULSE: Duration = Duration::from_millis(700);

type Edit = Box<dyn FnOnce(&mut Document, &mut Engine) + Send>;

enum Order {
    Happened(Event),
    /// A change to what is saved; with `Undoable` the layouts before it are kept.
    Change(Undo, Edit),
    /// The line being dragged was let go.
    EndRun,
    Undo,
    TogglePause,
    Allow(Holding),
    /// Take every window out of this grid.
    Empty(u32),
    /// Give a cell this window, or none.
    Fill((u32, Cell), Option<Handle>),
    /// Give a cell this window; the one there takes its old cell.
    Swap((u32, Cell), Handle),
    Quit,
}

/// Whether windows may be held at all, which the licence decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holding {
    Allowed,
    Locked,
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

/// An open window in the list of a cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub handle: Handle,
    pub label: String,
}

/// What the interface shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub document: Document,
    pub monitors: Vec<MonitorInfo>,
    pub seated: Vec<Seated>,
    /// Every cell of the connected monitors, on the desktop.
    pub cells: Vec<(u32, Cell, Rect)>,
    /// Every open window the user can choose for a cell, by title.
    pub choices: Vec<Choice>,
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

    pub fn end_run(&self) {
        self.send(Order::EndRun);
    }

    pub fn undo(&self) {
        self.send(Order::Undo);
    }

    pub fn toggle_pause(&self) {
        self.send(Order::TogglePause);
    }

    pub fn allow(&self, holding: Holding) {
        self.send(Order::Allow(holding));
    }

    pub fn empty(&self, grid: u32) {
        self.send(Order::Empty(grid));
    }

    pub fn fill(&self, target: (u32, Cell), window: Option<Handle>) {
        self.send(Order::Fill(target, window));
    }

    pub fn swap(&self, target: (u32, Cell), window: Handle) {
        self.send(Order::Swap(target, window));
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
    history: History,
    holding: Holding,
    /// The window in the user's hand; it is left alone until it is let go.
    dragged: Option<Handle>,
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
            history: History::default(),
            // until the licence has been looked at
            holding: Holding::Locked,
            dragged: None,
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
            self.history.let_go(&self.now.document, self.engine.released());
        }
        true
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Happened(event) => self.happened(event),
            Order::Change(undo, edit) => self.change(undo, edit),
            Order::EndRun => self.history.end_run(),
            Order::Undo => self.history.take_back(&mut self.now.document, &mut self.engine),
            Order::TogglePause => self.now.paused = !self.now.paused,
            Order::Allow(holding) => self.holding = holding,
            Order::Empty(grid) => self.empty(grid),
            Order::Fill(target, window) => self.fill(target, window),
            Order::Swap(target, window) => {
                if let Some(w) = open_window(window) {
                    self.swap(target, &w, self.engine.top(target));
                }
            }
            Order::Quit => {}
        }
    }

    fn rests(&self) -> bool {
        self.now.paused || self.holding == Holding::Locked
    }

    fn change(&mut self, undo: Undo, edit: Edit) {
        let (layouts, active) = (self.now.document.layouts.clone(), self.now.document.active);
        let shortcuts = self.now.document.settings.shortcuts.clone();
        edit(&mut self.now.document, &mut self.engine);
        if layouts != self.now.document.layouts {
            self.history.note(undo, layouts, active);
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
            Event::DragStarted(handle) => self.dragged = Some(handle),
            Event::DragEnded(drag) => {
                self.dragged = None;
                self.dropped(drag);
            }
            Event::Shortcut(0) => self.now.paused = !self.now.paused,
            Event::Shortcut(1) => {
                let d = &mut self.now.document;
                if d.layouts.len() > 1 {
                    d.active = (d.active + 1) % d.layouts.len();
                    self.engine.clear();
                }
            }
            Event::Shortcut(_) => self.advance(active_window()),
        }
    }

    fn dropped(&mut self, drag: Drag) {
        if self.rests() || !drag.moved {
            return;
        }
        let monitors = self.areas();
        let Some(w) = open_window(drag.handle) else { return };
        let at = Point { x: drag.pointer.0, y: drag.pointer.1 };
        let Some(layout) = self.now.document.layout_mut() else { return };
        let how = if drag.landing == Landing::Plain { Dropped::Plain } else { Dropped::ToPin };
        match self.engine.cell_at(layout, &monitors, at) {
            Some(target) if drag.landing == Landing::Swap => self.swap(target, &w, self.in_front(target, w.handle)),
            _ => self.engine.dropped(layout, &monitors, (&w, at, how)),
        }
    }

    /// The window the user sees in a cell, apart from the one just dropped there. It need not be the last one put in
    /// it: any window can be brought forward or minimised.
    fn in_front(&self, target: (u32, Cell), dropped: Handle) -> Option<Handle> {
        let stack = self.engine.stack(target);
        let mut front_to_back = windows::open().into_iter().filter(|w| !w.busy && w.handle != dropped);
        front_to_back.find(|w| stack.contains(&w.handle)).map(|w| w.handle).or_else(|| self.engine.top(target))
    }

    fn swap(&mut self, target: (u32, Cell), w: &Open, there: Option<Handle>) {
        let monitors = self.areas();
        let Some(layout) = self.now.document.layout_mut() else { return };
        self.engine.swap(layout, &monitors, (w, there, target));
        self.show_stack(target);
        let went = there.and_then(|t| self.engine.seats().get(&t)).map(|s| (s.grid, s.cell));
        if let Some(went) = went.filter(|c| *c != target) {
            self.show_stack(went);
        }
    }

    /// Orders the windows of a cell on the screen as they are stacked. Each goes right behind the top one, the lowest
    /// first, so the top one ends up in front whatever order the programs answer in.
    fn show_stack(&self, target: (u32, Cell)) {
        if let [top, under @ ..] = self.engine.stack(target).as_slice() {
            under.iter().rev().for_each(|h| windows::put_behind(*h, *top));
        }
    }

    fn empty(&mut self, grid: u32) {
        if let Some(layout) = self.now.document.layout_mut() {
            self.engine.empty(layout, grid);
        }
    }

    fn fill(&mut self, target: (u32, Cell), window: Option<Handle>) {
        let there = self.engine.top(target);
        let open = window.and_then(open_window);
        let Some(layout) = self.now.document.layout_mut() else { return };
        match (open, there) {
            (Some(w), _) => {
                self.engine.put(layout, &w, target);
                self.show_stack(target);
            }
            (None, Some(there)) if window.is_none() => self.engine.release(layout, there),
            _ => {}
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
        let mut open: Vec<Open> = windows::open().into_iter().map(to_open).collect();
        open.iter_mut().filter(|w| Some(w.handle) == self.dragged).for_each(|w| w.state = State::Busy);
        self.now.choices = choices(&open);
        if !self.rests() {
            self.put_back(&open);
        }
        self.now.seated = self.seated();
        self.now.cells = self.cells();
        self.now.can_undo = !self.history.is_empty();
        self.save();
        self.share_targets();
        if self.shown.as_ref() != Some(&self.now) {
            (self.show)(self.now.clone());
            self.shown = Some(self.now.clone());
        }
    }

    fn put_back(&mut self, open: &[Open]) {
        let monitors = self.areas();
        self.engine.forget_closed(windows::exists);
        let Some(layout) = self.now.document.layout_mut() else { return };
        for m in self.engine.step(layout, &monitors, open) {
            windows::place(m.handle, (m.to.left, m.to.top, m.to.right, m.to.bottom));
        }
    }

    /// Every window in a cell; of those stacked in one, the top one comes first.
    fn seated(&self) -> Vec<Seated> {
        let mut seats: Vec<_> = self.engine.seats().iter().collect();
        seats.sort_by_key(|(_, s)| std::cmp::Reverse(s.turn));
        seats
            .into_iter()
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
            Err(e) => {
                let why = e.to_string();
                // tried again at every pulse, told once
                if self.now.save_error.as_ref() != Some(&why) {
                    log::error!("the layouts can't be saved: {why}");
                }
                self.now.save_error = Some(why);
            }
        }
    }

    /// The monitors the layout uses. One it leaves alone counts as missing: its grid waits, and its windows stay as they are.
    fn areas(&self) -> Vec<Monitor> {
        let hidden = self.now.document.layout().map(|l| l.hidden_monitors.as_slice()).unwrap_or_default();
        let used = self.now.monitors.iter().filter(|m| !hidden.contains(&m.name));
        used.map(|m| Monitor { name: m.name.clone(), area: to_rect(m.area) }).collect()
    }

    fn cells(&self) -> Vec<(u32, Cell, Rect)> {
        let Some(layout) = self.now.document.layout() else { return Vec::new() };
        let monitors = self.areas();
        let placed = layout.grids.iter().filter_map(|g| Some((g, monitors.iter().find(|m| m.name == g.monitor)?)));
        placed.flat_map(|(g, m)| self.engine.cells_of(g, m.area).into_iter().map(|(c, r)| (g.id, c, r))).collect()
    }

    fn share_targets(&self) {
        let cells = if self.rests() { Vec::new() } else { self.now.cells.iter().map(|c| to_edges(c.2)).collect() };
        let mut targets = self.targets.lock().unwrap_or_else(PoisonError::into_inner);
        (targets.cells, targets.key) = (cells, held_key(self.now.document.settings.drag_key));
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

const fn held_key(key: DragKey) -> HeldKey {
    match key {
        DragKey::Shift => HeldKey::Shift,
        DragKey::Ctrl => HeldKey::Ctrl,
        DragKey::Alt => HeldKey::Alt,
        DragKey::None => HeldKey::None,
    }
}

fn open_window(handle: Handle) -> Option<Open> {
    windows::open().into_iter().map(to_open).find(|w| w.handle == handle)
}

fn choices(open: &[Open]) -> Vec<Choice> {
    let label = |w: &Open| {
        let app = w.info.app.trim_end_matches(".exe");
        if w.info.title.is_empty() { app.to_owned() } else { format!("{} ({app})", w.info.title) }
    };
    let mut all: Vec<Choice> = open.iter().map(|w| Choice { handle: w.handle, label: label(w) }).collect();
    all.sort_by_key(|c| (c.label.to_lowercase(), c.handle));
    all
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
