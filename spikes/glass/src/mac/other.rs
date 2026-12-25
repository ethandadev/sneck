//! Another app, to have in front while the launcher opens: this same program, in
//! a process of its own, with one window and one text field.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::ptr::NonNull;
use std::thread::sleep;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBox, NSBoxType, NSColor,
    NSFont, NSScreen, NSTextField, NSTitlePosition, NSWindow, NSWindowCollectionBehavior,
    NSWindowStyleMask,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSTimer, ns_string};
use serde_json::{Value, json};

use super::Problem;

pub struct Other {
    child: Child,
    file: PathBuf,
}

impl Other {
    /// Starts it and waits until it is in front.
    pub fn start(folder: &Path, full: bool) -> Result<Self, Problem> {
        let file = folder.join("other-app.json");
        let _ = fs::remove_file(&file);
        let mut command = Command::new(std::env::current_exe()?);
        command.arg("--other").arg(&file);
        if full {
            command.arg("--full");
        }
        let other = Self {
            child: command.spawn()?,
            file,
        };
        other.wait("in front", |state| {
            state["active"] == true && state["key"] == true && state["full"] == full
        })?;
        // The way into full screen is animated.
        sleep(Duration::from_secs(if full { 3 } else { 1 }));
        Ok(other)
    }

    pub fn number(&self) -> u32 {
        self.child.id()
    }

    /// What the app says about itself. It does so ten times a second.
    pub fn state(&self) -> Value {
        fs::read(&self.file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn wait(&self, what: &str, wanted: impl Fn(&Value) -> bool) -> Result<Value, Problem> {
        let start = Instant::now();
        loop {
            let state = self.state();
            if wanted(&state) {
                return Ok(state);
            }
            if start.elapsed() > Duration::from_secs(20) {
                return Err(format!("the other app was never {what}: {state}").into());
            }
            sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Other {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn main(file: PathBuf, full: bool) -> ExitCode {
    let mtm = MainThreadMarker::new().expect("a program starts on its main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let size = NSScreen::mainScreen(mtm).map_or(CGSize::new(1280.0, 800.0), |s| s.frame().size);
    let frame = CGRect::new(
        CGPoint::new(60.0, 60.0),
        CGSize::new(size.width - 120.0, size.height - 160.0),
    );
    // SAFETY: The usual way to make a window. Nobody closes it, and it is kept until
    // the program ends.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            frame,
            NSWindowStyleMask::Titled | NSWindowStyleMask::Resizable,
            NSBackingStoreType::Buffered,
            false,
        );
        window.setReleasedWhenClosed(false);
        window
    };
    window.setTitle(ns_string!("Another app"));
    window.setCollectionBehavior(NSWindowCollectionBehavior::FullScreenPrimary);
    let field = fill(mtm, &window, size);
    window.makeKeyAndOrderFront(None);
    window.makeFirstResponder(Some(&field));
    #[expect(deprecated, reason = "the newer one asks, and may be refused")]
    app.activateIgnoringOtherApps(true);

    let started = std::cell::Cell::new(false);
    let tell = RcBlock::new(move |_: NonNull<NSTimer>| {
        if full && !started.replace(true) {
            window.toggleFullScreen(None);
        }
        // SAFETY: A plain question. 1 is what is left when the parent has ended.
        if unsafe { libc::getppid() } == 1 {
            std::process::exit(0);
        }
        let app = NSApplication::sharedApplication(mtm);
        let words = field
            .currentEditor()
            .map_or_else(|| field.stringValue(), |editor| editor.string());
        let state = json!({
            "active": app.isActive(),
            "key": window.isKeyWindow(),
            "full": window.styleMask().contains(NSWindowStyleMask::FullScreen),
            "words": words.to_string(),
        });
        let new = file.with_extension("new");
        if fs::write(&new, state.to_string()).is_ok() {
            let _ = fs::rename(&new, &file);
        }
    });
    // SAFETY: The timer belongs to the loop of the main thread, which runs right
    // after this, so the block stays on its thread.
    let _timer: Retained<NSTimer> =
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.1, true, &tell) };
    app.run();
    ExitCode::SUCCESS
}

/// Bands of color, so that a picture shows the glass over it, and the field.
fn fill(mtm: MainThreadMarker, window: &NSWindow, size: CGSize) -> Retained<NSTextField> {
    let content = window.contentView().expect("a new window has a view");
    let colors = [
        [0.96, 0.62, 0.20],
        [0.10, 0.45, 0.55],
        [0.93, 0.93, 0.90],
        [0.75, 0.20, 0.35],
        [0.15, 0.20, 0.45],
    ];
    let wide = size.width / 5.0;
    for (at, [red, green, blue]) in (0_u8..).zip(colors) {
        let frame = CGRect::new(
            CGPoint::new(f64::from(at) * wide, 0.0),
            CGSize::new(wide, size.height),
        );
        let band = NSBox::initWithFrame(NSBox::alloc(mtm), frame);
        band.setBoxType(NSBoxType::Custom);
        band.setTitlePosition(NSTitlePosition::NoTitle);
        band.setBorderWidth(0.0);
        band.setFillColor(&NSColor::colorWithSRGBRed_green_blue_alpha(
            red, green, blue, 1.0,
        ));
        content.addSubview(&band);
    }
    let field = NSTextField::textFieldWithString(ns_string!(""), mtm);
    field.setFont(Some(&NSFont::systemFontOfSize(20.0)));
    field.setFrame(CGRect::new(
        CGPoint::new(24.0, 24.0),
        CGSize::new(480.0, 32.0),
    ));
    content.addSubview(&field);
    field
}
