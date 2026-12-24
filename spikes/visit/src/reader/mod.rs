//! Reads back what was pasted into the test page and the test terminal.
//!
//! A tiny web server on this computer only. Its address holds a random part, so
//! other pages and programs cannot find it, and it checks the host name so that
//! a web page cannot reach it under another name. It keeps the text in memory.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

#[derive(Default)]
struct Held {
    /// Everything the field or the terminal holds.
    all: String,
    /// What was there before the run and does not count.
    before: String,
    connected: bool,
    /// When the text field of the page got the keyboard (true) or lost it.
    focus: Vec<(Instant, bool)>,
}

impl Held {
    fn text(&self) -> &str {
        self.all.strip_prefix(&self.before).unwrap_or(&self.all)
    }

    fn focused(&self) -> bool {
        self.focus.last().is_some_and(|(_, focused)| *focused)
    }
}

pub struct Reader {
    address: SocketAddr,
    page: String,
    secret: String,
    held: Mutex<Held>,
    changed: Condvar,
    open: AtomicUsize,
    stopped: AtomicBool,
}

impl Reader {
    /// The page shows `heading`, and `over` when nobody answers it anymore. Both are
    /// texts of ours, without characters that mean something in HTML.
    pub fn start(random: [u8; 16], heading: &str, over: &str) -> std::io::Result<Arc<Self>> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let reader = Arc::new(Self {
            address: listener.local_addr()?,
            page: PAGE.replace("{heading}", heading).replace("{over}", over),
            secret: random.iter().map(|byte| format!("{byte:02x}")).collect(),
            held: Mutex::default(),
            changed: Condvar::new(),
            open: AtomicUsize::new(0),
            stopped: AtomicBool::new(false),
        });
        let shared = Arc::clone(&reader);
        thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                if shared.stopped.load(Ordering::SeqCst) {
                    break;
                }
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

    /// Ends the server. The page and the terminal notice it and say so.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        // The server waits for a connection, so it gets one. If that fails, it
        // has ended already.
        let _ = TcpStream::connect(self.address);
    }

    /// From now on only new text counts, not what the owner typed before.
    pub fn begin(&self) {
        let mut held = self.held();
        held.before = held.all.clone();
    }

    pub fn text(&self) -> String {
        self.held().text().to_owned()
    }

    pub fn connected(&self) -> bool {
        self.held().connected
    }

    /// Waits until the text field of the page has the keyboard.
    pub fn wait_for_keyboard(&self, limit: Duration) -> bool {
        self.wait_until(limit, Held::focused)
    }

    /// Whether the text field of the page had the keyboard at a moment.
    pub fn had_keyboard(&self, at: Instant) -> bool {
        let held = self.held();
        let last = held.focus.iter().rfind(|(since, _)| *since <= at);
        last.is_some_and(|(_, focused)| *focused)
    }

    /// Waits until the text fulfills a condition.
    pub fn wait(&self, limit: Duration, arrived: impl Fn(&str) -> bool) -> bool {
        self.wait_until(limit, |held| arrived(held.text()))
    }

    fn wait_until(&self, limit: Duration, done: impl Fn(&Held) -> bool) -> bool {
        let (held, _) = self
            .changed
            .wait_timeout_while(self.held(), limit, |held| !done(held))
            .unwrap_or_else(|broken| broken.into_inner());
        done(&held)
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
            ("GET", "") => respond(&stream, "200 OK", "text/html", &self.page),
            ("GET", "page.js") => respond(&stream, "200 OK", "text/javascript", SCRIPT),
            ("GET", "page.css") => respond(&stream, "200 OK", "text/css", STYLE),
            ("GET", "here") => respond(&stream, "200 OK", "text/plain", "yes"),
            ("POST", "text") => {
                self.take_text(&request.body);
                respond(&stream, "200 OK", "text/plain", "")
            }
            ("POST", "focus") => {
                let focused = request.body == "yes";
                self.held().focus.push((Instant::now(), focused));
                self.changed.notify_all();
                respond(&stream, "200 OK", "text/plain", "")
            }
            _ => respond(&stream, "404 Not Found", "text/plain", ""),
        }
    }

    fn take_text(&self, text: &str) {
        let mut held = self.held();
        held.connected = true;
        text.clone_into(&mut held.all);
        self.changed.notify_all();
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

    const SHORT: Duration = Duration::from_millis(20);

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
    fn what_was_there_before_the_run_does_not_count() {
        let reader = Reader::start([7; 16], "Click here", "Go back").unwrap();
        assert!(!reader.connected());
        post(&reader, "text", "typed by accident");
        assert!(reader.connected());
        reader.begin();
        assert_eq!(reader.text(), "");
        post(&reader, "text", "typed by accident, new");
        assert_eq!(reader.text(), ", new");
        reader.begin();
        post(&reader, "text", "typed by accident, new, mark");
        assert_eq!(reader.text(), ", mark");
        // If the owner changed it meanwhile, everything counts, so it is seen.
        post(&reader, "text", "changed");
        assert_eq!(reader.text(), "changed");
    }

    #[test]
    fn nobody_answers_after_the_end() {
        let reader = Reader::start([6; 16], "Click here", "Go back").unwrap();
        post(&reader, "text", "");
        reader.stop();
        let start = Instant::now();
        while TcpStream::connect(reader.address).is_ok() {
            assert!(start.elapsed() < PATIENCE);
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn waiting_ends_when_the_text_arrives_and_not_later_than_asked() {
        let reader = Reader::start([8; 16], "Click here", "Go back").unwrap();
        let other = Arc::clone(&reader);
        let sender = thread::spawn(move || post(&other, "text", "mark"));
        assert!(reader.wait(PATIENCE, |text| text.contains("mark")));
        sender.join().unwrap();
        assert!(!reader.wait(SHORT, |text| text.contains("other")));
    }

    #[test]
    fn the_page_says_whether_its_field_has_the_keyboard() {
        let reader = Reader::start([9; 16], "Click here", "Go back").unwrap();
        assert!(!reader.wait_for_keyboard(SHORT));
        post(&reader, "focus", "yes");
        assert!(reader.wait_for_keyboard(SHORT));
        let with = Instant::now();
        post(&reader, "focus", "no");
        assert!(!reader.wait_for_keyboard(SHORT));
        assert!(reader.had_keyboard(with));
        assert!(!reader.had_keyboard(Instant::now()));
    }

    #[test]
    fn only_the_secret_address_under_its_own_name_answers() {
        let reader = Reader::start([10; 16], "Click here", "Go back").unwrap();
        let host = reader.address.to_string();
        let page = format!("/{}/", reader.secret);
        let shown = send(&reader, "GET", &page, &host, "");
        assert!(
            shown.contains("<textarea") && !shown.contains('{'),
            "{shown}"
        );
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
        let reader = Reader::start([11; 16], "Click here", "Go back").unwrap();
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
