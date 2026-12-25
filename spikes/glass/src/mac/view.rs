//! A window with a web page in it that comes straight from a folder. The page is a
//! plain one: nothing of Tauri is in it, so the interface takes its fake launcher
//! as it does in a browser.

use std::borrow::Cow;
use std::cell::RefCell;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::ptr::NonNull;
use std::sync::mpsc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSBackingStoreType, NSScreen, NSWindow, NSWindowStyleMask};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use objc2_web_kit::WKWebView;
use serde_json::{Value, json};
use sneck_platform::glass::{self, WindowHandle};
use wry::http::{Request, Response};
use wry::raw_window_handle::{AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle};
use wry::{WebView, WebViewBuilder, WebViewExtMacOS};

use super::Problem;
use super::room::Room;
use super::symbols;

const SCRIPT: &str = include_str!("../../page/symbols.js");

/// What a window shows and how large it is.
#[derive(Clone)]
pub struct Page {
    /// The folder that the address starts in.
    pub pages: PathBuf,
    /// Files that are added to every page, after everything that it has itself.
    pub style: Option<PathBuf>,
    pub script: Option<PathBuf>,
    /// Without the first slash, and with what comes after a question mark.
    pub address: String,
    pub size: CGSize,
    /// An ordinary window with a title bar, such as the settings.
    pub framed: bool,
}

struct Open {
    window: Retained<NSWindow>,
    // The page goes before the window that it is in.
    page: WebView,
}

thread_local! {
    /// The one window that is open. It belongs to the main thread.
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

struct Place<'a>(&'a NSWindow);

impl HasWindowHandle for Place<'_> {
    fn window_handle(&self) -> Result<wry::raw_window_handle::WindowHandle<'_>, HandleError> {
        let view = self.0.contentView().ok_or(HandleError::Unavailable)?;
        let view = NonNull::from(&*view).cast();
        let handle = RawWindowHandle::AppKit(AppKitWindowHandle::new(view));
        // SAFETY: The window keeps its view, and it stays for as long as this does.
        Ok(unsafe { wry::raw_window_handle::WindowHandle::borrow_raw(handle) })
    }
}

/// Makes the window in the middle of the screen, still hidden.
pub fn open(mtm: MainThreadMarker, page: &Page) -> Result<WindowHandle, Problem> {
    close(mtm);
    let screen = NSScreen::screens(mtm)
        .firstObject()
        .map_or(CGSize::new(1024.0, 768.0), |screen| screen.frame().size);
    let style = if page.framed {
        NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
    } else {
        NSWindowStyleMask::Borderless
    };
    let frame = CGRect::new(
        CGPoint::new(
            ((screen.width - page.size.width) / 2.0).round(),
            ((screen.height - page.size.height) / 2.0).round(),
        ),
        page.size,
    );
    // SAFETY: The usual way to make a window. This module keeps it until it closes it.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            frame,
            style,
            NSBackingStoreType::Buffered,
            false,
        );
        window.setReleasedWhenClosed(false);
        window
    };
    window.setTitle(&NSString::from_str("Sneck"));
    let files = page.clone();
    let web = WebViewBuilder::new()
        .with_custom_protocol("look".to_owned(), move |_, request| serve(&files, &request))
        .with_initialization_script(SCRIPT)
        .with_transparent(!page.framed && glass::can_draw())
        .with_url(format!("look://localhost/{}", page.address))
        .build(&Place(&window))?;
    let handle = WindowHandle::new(Retained::as_ptr(&window).cast_mut().cast());
    OPEN.set(Some(Open { window, page: web }));
    Ok(handle)
}

pub fn close(_: MainThreadMarker) {
    if let Some(Open { window, page }) = OPEN.take() {
        window.orderOut(None);
        drop(page);
        window.close();
    }
}

/// Runs something with the window that is open.
pub fn with<T>(_: MainThreadMarker, work: impl FnOnce(&NSWindow, &WebView) -> T) -> Option<T> {
    OPEN.with_borrow(|open| open.as_ref().map(|open| work(&open.window, &open.page)))
}

/// The web view of WebKit itself.
pub fn webkit(mtm: MainThreadMarker) -> Option<Retained<WKWebView>> {
    with(mtm, |_, page| Retained::into_super(page.webview()))
}

/// The value of an expression, which has to be JSON.
pub fn ask(room: &Room, script: &str) -> Result<Value, Problem> {
    let (sender, answer) = mpsc::channel();
    let script = script.to_owned();
    room.main(move |mtm| {
        with(mtm, |_, page| {
            page.evaluate_script_with_callback(&script, move |value| {
                let _ = sender.send(value);
            })
        })
    })?
    .ok_or("no window is open")??;
    let words = answer.recv_timeout(Duration::from_secs(20))?;
    Ok(serde_json::from_str(&words).unwrap_or(Value::Null))
}

/// Starts something that takes a while and waits for its answer.
pub fn work(room: &Room, script: &str) -> Result<Value, Problem> {
    ask(
        room,
        &format!(
            "globalThis.cameraAnswer = undefined; (async () => ({script}))().then(
               (value) => (globalThis.cameraAnswer = {{ value }}),
               (problem) => (globalThis.cameraAnswer = {{ problem: String(problem) }})), true"
        ),
    )?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(60) {
        let mut answer = ask(room, "globalThis.cameraAnswer ?? null")?;
        if let Some(problem) = answer["problem"].as_str() {
            return Err(problem.into());
        }
        if !answer.is_null() {
            return Ok(answer["value"].take());
        }
        sleep(Duration::from_millis(30));
    }
    Err("the page never answered".into())
}

/// Waits until the page and its symbols have been there for a moment.
pub fn settle(room: &Room) -> Result<Value, Problem> {
    let start = Instant::now();
    let mut state = Value::Null;
    while start.elapsed() < Duration::from_secs(20) {
        state = ask(room, "globalThis.camera ? camera.state() : null").unwrap_or_default();
        let quiet = state["quiet"].as_f64().unwrap_or_default() > 250.0;
        if state["ready"] == true && quiet {
            return Ok(state);
        }
        sleep(Duration::from_millis(40));
    }
    // A picture of a page that never rests says more than none.
    state["never rested"] = json!(true);
    Ok(state)
}

fn serve(page: &Page, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let address = request.uri();
    let path = decode(address.path());
    let (kind, found) = match path.trim_start_matches('/') {
        "-/symbols" => (
            "application/json",
            Some(answer_symbols(address.query().unwrap_or_default())),
        ),
        "-/empty" => (
            "text/html",
            Some(b"<!doctype html><head></head><body></body>".to_vec()),
        ),
        "-/style.css" => ("text/css", page.style.as_deref().and_then(read)),
        "-/script.js" => ("text/javascript", page.script.as_deref().and_then(read)),
        path => {
            let path = Path::new(path);
            // Nothing outside of the folder.
            let inside = path
                .components()
                .all(|part| matches!(part, Component::Normal(_)));
            let kind = kind_of(path);
            let mut found = inside.then(|| read(&page.pages.join(path))).flatten();
            if kind == "text/html" {
                found = found.map(|bytes| add(page, &bytes));
            }
            (kind, found)
        }
    };
    let status = if found.is_some() { 200 } else { 404 };
    if status == 404 {
        eprintln!("There is no {path}");
    }
    Response::builder()
        .status(status)
        .header("Content-Type", format!("{kind}; charset=utf-8"))
        .header("Cache-Control", "no-store")
        .body(Cow::Owned(found.unwrap_or_default()))
        .unwrap_or_default()
}

fn read(file: &Path) -> Option<Vec<u8>> {
    fs::read(file).ok()
}

fn add(page: &Page, bytes: &[u8]) -> Vec<u8> {
    let mut more = String::new();
    if page.style.is_some() {
        more.push_str("<link rel=\"stylesheet\" href=\"/-/style.css\">");
    }
    if page.script.is_some() {
        more.push_str("<script src=\"/-/script.js\" defer></script>");
    }
    let words = String::from_utf8_lossy(bytes);
    words
        .replacen("</head>", &format!("{more}</head>"), 1)
        .into_bytes()
}

fn kind_of(path: &Path) -> &'static str {
    match path.extension().and_then(|end| end.to_str()) {
        Some("html") => "text/html",
        Some("js" | "mjs") => "text/javascript",
        Some("css") => "text/css",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn answer_symbols(query: &str) -> Vec<u8> {
    let asked: Value = query
        .split('&')
        .find_map(|part| part.strip_prefix("ask="))
        .and_then(|words| serde_json::from_str(&decode(words)).ok())
        .unwrap_or_default();
    let answers: Vec<_> = asked
        .as_array()
        .into_iter()
        .flatten()
        .map(symbols::answer)
        .collect();
    Value::Array(answers).to_string().into_bytes()
}

/// Turns "%20" and its like back into what they stand for.
fn decode(words: &str) -> String {
    let mut bytes = Vec::with_capacity(words.len());
    let mut rest = words.bytes();
    while let Some(byte) = rest.next() {
        let digit = |byte: Option<u8>| byte.and_then(|byte| char::from(byte).to_digit(16));
        if byte == b'%' {
            if let (Some(high), Some(low)) = (digit(rest.next()), digit(rest.next())) {
                bytes.push((high * 16 + low) as u8);
            }
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
