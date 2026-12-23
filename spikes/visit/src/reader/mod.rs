//! Reads back what was pasted into the test page and the test terminal.
//!
//! A tiny web server on this computer only. Its address holds a random part, so
//! other pages and programs cannot find it, and it checks the host name so that
//! a web page cannot reach it under another name. It keeps the text in memory.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("page.html");
const SCRIPT: &str = include_str!("page.js");
const STYLE: &str = include_str!("page.css");
/// Runs in the bundled Node inside a terminal and sends what arrives there.
pub const TERMINAL: &str = include_str!("terminal.mjs");

const MOST_TEXT: u64 = 64 * 1024;
const MOST_LINE: u64 = 4 * 1024;
const MOST_CONNECTIONS: usize = 16;
const PATIENCE: Duration = Duration::from_secs(5);
/// The text field loses the keyboard when the launcher opens, and the page may
/// say so before the hotkey is looked at.
const JUST_NOW: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Held {
    text: String,
    /// The next answer tells the reader to empty its field.
    clear: bool,
    connected: bool,
    focused: bool,
    blurred: Option<Instant>,
}

pub struct Reader {
    address: SocketAddr,
    secret: String,
    held: Mutex<Held>,
    changed: Condvar,
    open: AtomicUsize,
}

impl Reader {
    pub fn start(random: [u8; 16]) -> std::io::Result<Arc<Self>> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let reader = Arc::new(Self {
            address: listener.local_addr()?,
            secret: random.iter().map(|byte| format!("{byte:02x}")).collect(),
            held: Mutex::default(),
            changed: Condvar::new(),
            open: AtomicUsize::new(0),
        });
        let shared = Arc::clone(&reader);
        thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                if shared.open.fetch_add(1, Ordering::SeqCst) < MOST_CONNECTIONS {
                    let shared = Arc::clone(&shared);
                    thread::spawn(move || {
                        // A connection that breaks off is the other side's business.
                        let _ = shared.answer(connection);
                        shared.open.fetch_sub(1, Ordering::SeqCst);
                    });
                } else {
                    shared.open.fetch_sub(1, Ordering::SeqCst);
                }
            }
        });
        Ok(reader)
    }

    pub fn url(&self) -> String {
        format!("http://{}/{}/", self.address, self.secret)
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(|broken| broken.into_inner())
    }

    /// Forgets the text and waits for a reader to say something new.
    pub fn begin(&self) {
        let mut held = self.held();
        *held = Held {
            clear: true,
            ..Held::default()
        };
    }

    pub fn text(&self) -> String {
        self.held().text.clone()
    }

    pub fn connected(&self) -> bool {
        self.held().connected
    }

    /// Whether the text field of the page has the keyboard, or had it a moment ago.
    pub fn has_keyboard(&self) -> bool {
        let held = self.held();
        held.focused || held.blurred.is_some_and(|at| at.elapsed() < JUST_NOW)
    }

    /// Waits until the text fulfills a condition.
    pub fn wait(&self, limit: Duration, arrived: impl Fn(&str) -> bool) -> bool {
        let held = self.held();
        let (held, _) = self
            .changed
            .wait_timeout_while(held, limit, |held| !arrived(&held.text))
            .unwrap_or_else(|broken| broken.into_inner());
        arrived(&held.text)
    }

    fn answer(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.set_write_timeout(Some(PATIENCE))?;
        let mut input = BufReader::new(stream.try_clone()?);
        let Some(request) = Request::read(&mut input)? else {
            return respond(&stream, "400 Bad Request", "text/plain", "");
        };
        let path = request
            .path
            .strip_prefix('/')
            .and_then(|path| path.strip_prefix(self.secret.as_str()))
            .and_then(|path| path.strip_prefix('/'));
        let Some(path) = path.filter(|_| request.host == self.address.to_string()) else {
            return respond(&stream, "404 Not Found", "text/plain", "");
        };
        match (request.method.as_str(), path) {
            ("GET", "") => respond(&stream, "200 OK", "text/html", PAGE),
            ("GET", "page.js") => respond(&stream, "200 OK", "text/javascript", SCRIPT),
            ("GET", "page.css") => respond(&stream, "200 OK", "text/css", STYLE),
            ("GET", "here") => respond(&stream, "200 OK", "text/plain", "yes"),
            ("POST", "text") => {
                let clear = self.take_text(request.body);
                respond(
                    &stream,
                    "200 OK",
                    "text/plain",
                    if clear { "clear" } else { "" },
                )
            }
            ("POST", "focus") => {
                let mut held = self.held();
                let focused = request.body == "yes";
                if held.focused && !focused {
                    held.blurred = Some(Instant::now());
                }
                held.focused = focused;
                drop(held);
                respond(&stream, "200 OK", "text/plain", "")
            }
            _ => respond(&stream, "404 Not Found", "text/plain", ""),
        }
    }

    /// Returns whether the reader has to empty its field first.
    fn take_text(&self, text: String) -> bool {
        let mut held = self.held();
        held.connected = true;
        if held.clear && !text.is_empty() {
            return true;
        }
        held.clear = false;
        held.text = text;
        self.changed.notify_all();
        false
    }
}

struct Request {
    method: String,
    path: String,
    host: String,
    body: String,
}

impl Request {
    fn read(input: &mut impl BufRead) -> std::io::Result<Option<Self>> {
        let first = line(input)?;
        let mut words = first.split(' ');
        let (Some(method), Some(path)) = (words.next(), words.next()) else {
            return Ok(None);
        };
        let mut request = Self {
            method: method.to_owned(),
            path: path.to_owned(),
            host: String::new(),
            body: String::new(),
        };
        let mut length = 0;
        for _ in 0..100 {
            let header = line(input)?;
            if header.is_empty() {
                if length > MOST_TEXT {
                    return Ok(None);
                }
                input.take(length).read_to_string(&mut request.body)?;
                return Ok(Some(request));
            }
            let Some((name, value)) = header.split_once(':') else {
                return Ok(None);
            };
            match name.to_ascii_lowercase().as_str() {
                "host" => value.trim().clone_into(&mut request.host),
                "content-length" => {
                    let Ok(number) = value.trim().parse() else {
                        return Ok(None);
                    };
                    length = number;
                }
                _ => {}
            }
        }
        Ok(None)
    }
}

fn line(input: &mut impl BufRead) -> std::io::Result<String> {
    let mut line = String::new();
    input.take(MOST_LINE).read_line(&mut line)?;
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

fn respond(mut stream: &TcpStream, status: &str, kind: &str, body: &str) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\n\
         Content-Type: {kind}; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\
         Cache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(reader: &Reader, method: &str, path: &str, host: &str, body: &str) -> String {
        let mut stream = TcpStream::connect(reader.address).unwrap();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    fn post(reader: &Reader, path: &str, body: &str) -> String {
        let host = reader.address.to_string();
        let path = format!("/{}/{path}", reader.secret);
        let answer = send(reader, "POST", &path, &host, body);
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        answer.split("\r\n\r\n").nth(1).unwrap().to_owned()
    }

    #[test]
    fn a_new_run_empties_the_field_before_it_counts() {
        let reader = Reader::start([7; 16]).unwrap();
        reader.begin();
        assert!(!reader.connected());
        assert_eq!(post(&reader, "text", "from an earlier run"), "clear");
        assert_eq!(reader.text(), "");
        assert_eq!(post(&reader, "text", ""), "");
        assert_eq!(post(&reader, "text", "new"), "");
        assert_eq!(reader.text(), "new");
        assert!(reader.connected());
    }

    #[test]
    fn waiting_ends_when_the_text_arrives_and_not_later_than_asked() {
        let reader = Reader::start([8; 16]).unwrap();
        let other = Arc::clone(&reader);
        let sender = thread::spawn(move || post(&other, "text", "mark"));
        assert!(reader.wait(PATIENCE, |text| text.contains("mark")));
        sender.join().unwrap();
        assert!(!reader.wait(Duration::from_millis(20), |text| text.contains("other")));
    }

    #[test]
    fn the_field_counts_as_focused_for_a_moment_after_it_lost_the_keyboard() {
        let reader = Reader::start([9; 16]).unwrap();
        assert!(!reader.has_keyboard());
        post(&reader, "focus", "yes");
        assert!(reader.has_keyboard());
        post(&reader, "focus", "no");
        assert!(reader.has_keyboard());
        reader.held().blurred = Instant::now().checked_sub(JUST_NOW);
        assert!(!reader.has_keyboard());
    }

    #[test]
    fn only_the_secret_address_under_its_own_name_answers() {
        let reader = Reader::start([10; 16]).unwrap();
        let host = reader.address.to_string();
        let page = format!("/{}/", reader.secret);
        assert!(send(&reader, "GET", &page, &host, "").contains("<textarea"));
        for (path, host) in [
            ("/", host.as_str()),
            ("/text", &host),
            (page.as_str(), "example.com"),
            ("/0a0a/", &host),
        ] {
            let answer = send(&reader, "GET", path, host, "");
            assert!(answer.starts_with("HTTP/1.1 404"), "{path} {host}");
        }
    }

    #[test]
    fn a_text_that_is_too_long_is_refused() {
        let reader = Reader::start([11; 16]).unwrap();
        let mut stream = TcpStream::connect(reader.address).unwrap();
        let path = format!("/{}/text", reader.secret);
        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Length: 999999\r\n\r\n",
            reader.address
        )
        .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 400"));
        assert_eq!(reader.text(), "");
    }
}
