/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:27.350365
+ Revised: 	2026/12/23 22:35:55.324373
*/

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use super::*;

/// Serves one canned HTTP answer and reports the request it received.
fn serve_once(answer: &'static str) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/file", listener.local_addr().unwrap());
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        // A test that doesn't look at the request has dropped the receiver; that's fine.
        let _ = sender.send(request);
        stream.write_all(answer.as_bytes()).unwrap();
    });
    (url, receiver)
}

/// The whole request, body included: a POST's body may come after its headers, and closing on
/// unread bytes would reset the connection.
fn read_request(stream: &mut impl Read) -> String {
    let mut request = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let read = stream.read(&mut chunk).unwrap();
        request.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&request).into_owned();
        let Some(end) = text.find("\r\n\r\n") else { if read == 0 { return text } else { continue } };
        let length = text[..end]
            .lines()
            .find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:").map(|n| n.trim().to_owned()))
            .and_then(|n| n.parse::<usize>().ok())
            .unwrap_or(0);
        if read == 0 || request.len() >= end + 4 + length {
            return text;
        }
    }
}

fn options() -> HttpOptions {
    HttpOptions {
        user_agent: "reixa/test".to_owned(),
        connect_timeout: Duration::from_secs(5),
        total_timeout: Some(Duration::from_secs(10)),
        https_only: false,
    }
}

fn plain_client() -> UreqHttp {
    UreqHttp::new(&options())
}

fn https_only_client() -> UreqHttp {
    UreqHttp::new(&HttpOptions { https_only: true, ..options() })
}

#[test]
fn fetch_sends_only_accept_and_user_agent() {
    let (url, request) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
    assert_eq!(plain_client().fetch(&url, "application/json", 100).unwrap(), b"ok");
    let request = request.recv().unwrap().to_ascii_lowercase();
    assert!(request.contains("accept: application/json"));
    assert!(request.contains("user-agent: reixa/test"));
    assert!(!request.contains("cookie"));
}

#[test]
fn get_sends_the_given_headers() {
    let (url, request) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
    let headers = [("Authorization", "Bearer abc"), ("anthropic-beta", "x")];
    assert_eq!(plain_client().get(&url, &headers, 100).unwrap(), b"ok");
    let request = request.recv().unwrap().to_ascii_lowercase();
    assert!(request.contains("authorization: bearer abc"));
    assert!(request.contains("anthropic-beta: x"));
}

#[test]
fn caps_the_body() {
    let (url, _) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n0123456789");
    assert_eq!(plain_client().fetch(&url, "*/*", 4), Err(HttpError::TooLarge));
}

#[test]
fn names_a_status() {
    let (url, _) = serve_once("HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\n\r\n");
    assert_eq!(plain_client().fetch(&url, "*/*", 100), Err(HttpError::Status(429)));
}

#[test]
fn refuses_plain_http_when_https_is_required() {
    let (url, _) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
    assert_eq!(https_only_client().fetch(&url, "*/*", 100), Err(HttpError::NotHttps));
}

#[test]
fn streams_with_the_declared_length() {
    let (url, _) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello");
    let mut body = plain_client().open(&url, "application/octet-stream").unwrap();
    assert_eq!(body.length, Some(5));
    let mut text = String::new();
    body.reader.read_to_string(&mut text).unwrap();
    assert_eq!(text, "hello");
}

#[test]
fn the_client_ignores_proxy_variables() {
    // Config inspection: ureq would otherwise pick up HTTPS_PROXY / ALL_PROXY from the environment.
    assert!(plain_client().agent.config().proxy().is_none());
}

#[test]
fn a_closed_port_is_a_connection_failure() {
    let unused = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let answer = plain_client().fetch(&format!("http://127.0.0.1:{unused}/x"), "*/*", 100);
    assert_eq!(answer, Err(HttpError::ConnectionFailed));
}
