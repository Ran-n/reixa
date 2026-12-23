/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:28.394714
+ Revised: 	2026/12/23 21:48:16.661291
*/

//! A fixture release server for updater tests: canned routes, a declared length that may differ
//! from the body, paced or hanging bodies, and a count of the requests each route received.
//! Plain HTTP on 127.0.0.1 only; the debug-only source override allows it.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One canned reply.
#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    /// `Content-Length` sent; the body's own length when `None`.
    pub declared_length: Option<u64>,
    /// Sent in pieces of this size with this pause between them.
    pub pace: Option<(usize, Duration)>,
    /// Sends the headers and then nothing, for as long as the test runs.
    pub hang: bool,
}

impl Reply {
    pub fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self { status: 200, body: body.into(), declared_length: None, pace: None, hang: false }
    }

    pub fn status(status: u16) -> Self {
        Self { status, ..Self::ok(Vec::new()) }
    }

    pub fn hanging() -> Self {
        Self { hang: true, ..Self::ok(Vec::new()) }
    }

    pub fn declaring(mut self, length: u64) -> Self {
        self.declared_length = Some(length);
        self
    }

    pub fn paced(mut self, piece: usize, pause: Duration) -> Self {
        self.pace = Some((piece, pause));
        self
    }
}

#[derive(Default)]
struct State {
    routes: HashMap<String, Reply>,
    hits: HashMap<String, usize>,
    requests: Vec<String>,
}

/// The running server. Its thread serves until the test process ends; dropping this handle doesn't
/// stop it, so each test makes its own on a fresh port.
pub struct TestForge {
    base: String,
    state: Arc<Mutex<State>>,
}

impl TestForge {
    pub fn start() -> TestForge {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
        let base = format!("http://{}", listener.local_addr().expect("an address"));
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        std::thread::Builder::new()
            .name("test-forge".to_owned())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let state = shared.clone();
                    std::thread::spawn(move || serve(stream, &state));
                }
            })
            .expect("the server thread");
        TestForge { base, state }
    }

    /// The full URL of a path such as `/files/a.exe`.
    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    pub fn route(&self, path: &str, reply: Reply) {
        self.state.lock().expect("state").routes.insert(path.to_owned(), reply);
    }

    /// How many requests reached this path.
    pub fn hits(&self, path: &str) -> usize {
        self.state.lock().expect("state").hits.get(path).copied().unwrap_or(0)
    }

    /// Every request's head (request line and headers), in arrival order.
    pub fn requests(&self) -> Vec<String> {
        self.state.lock().expect("state").requests.clone()
    }
}

fn serve(mut stream: TcpStream, state: &Mutex<State>) {
    let Some((path, head)) = read_head(&stream) else { return };
    let reply = {
        let mut state = state.lock().expect("state");
        *state.hits.entry(path.clone()).or_default() += 1;
        state.requests.push(head);
        state.routes.get(&path).cloned().unwrap_or_else(|| Reply::status(404))
    };
    let length = reply.declared_length.unwrap_or(reply.body.len() as u64);
    let header = format!("HTTP/1.1 {} X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n", reply.status);
    if stream.write_all(header.as_bytes()).is_err() {
        return;
    }
    if reply.hang {
        std::thread::sleep(Duration::from_secs(3600));
        return;
    }
    match reply.pace {
        None => drop(stream.write_all(&reply.body)),
        Some((piece, pause)) => {
            for chunk in reply.body.chunks(piece.max(1)) {
                if stream.write_all(chunk).and_then(|()| stream.flush()).is_err() {
                    return;
                }
                std::thread::sleep(pause);
            }
        }
    }
}

fn read_head(stream: &TcpStream) -> Option<(String, String)> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut head = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 || line == "\r\n" {
            break;
        }
        head.push_str(&line);
    }
    let path = head.split_whitespace().nth(1)?.to_owned();
    Some((path, head))
}
