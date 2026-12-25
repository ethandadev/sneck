//! The glass of macOS behind the windows of Sneck: when there is any, and the
//! order in which a window gets it.
//!
//! The launcher needs one [`Glass`] for its whole run:
//!
//! ```ignore
//! // At the start, once it is sure that no other Sneck runs.
//! let glass = Glass::start(&data_folder, settings.get(&WINDOW_GLASS));
//! // Every window that can get glass has no title bar and is made hidden.
//! // `focused(false)` keeps wry from making Sneck the active app right away. The
//! // strip also gets `focusable(false)`, which leaves the keyboard where it is, and
//! // `accept_first_mouse(true)`, or its button would need two clicks.
//! let made = builder.decorations(false).visible(false).focused(false)
//!     .transparent(glass::can_draw()).build()?;
//! let window = WindowHandle::new(made.ns_window()?);
//! glass.prepare(window)?;
//!
//! // To open it. `now` is `Appearance::look`, with the theme from the settings. If the
//! // window has another height on glass, it gets it here, before the page is told.
//! glass.open(window, now, |look| send(WindowShown { look, message: glass.message(), .. }))?;
//! // When the system or a setting changed, and when a page has loaded again.
//! glass.change(window, now, |look| send(LookChanged { look }))?;
//! glass.hide(window)?;
//! ```
//!
//! All of it belongs on the main thread. Where there is no glass, the answer to
//! `prepare`, `open`, `change` and `hide` is `Unsupported` and nothing happens, so
//! that the launcher uses the functions of Tauri.

mod note;
#[cfg(test)]
mod tests;

use std::ffi::c_void;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use sneck_contracts::capability::{Answer, CapabilityError, Look, Material, Theme};
use sneck_contracts::system::System;

use note::Guard;

/// The corners of a window on glass, in points. The page has the same number in
/// `--sneck-glass-radius-window`.
#[cfg(any(target_os = "macos", test))]
pub(crate) const RADIUS: f64 = 28.0;

/// A window, as the number that its pointer is. Nobody follows it: the native
/// code looks for the window with that number among the ones that are there, so a
/// window that was closed leads to an error and not to a crash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowHandle(usize);

impl WindowHandle {
    /// Takes what `ns_window` of Tauri gives.
    pub fn new(window: *mut c_void) -> Self {
        Self(window as usize)
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn is(self, window: *const c_void) -> bool {
        self.0 == window as usize
    }
}

/// What the native code of a system does. The defaults are those of a system
/// without glass.
pub(crate) trait Native: Send + Sync {
    fn system(&self) -> (System, (u32, u32));

    /// Glass can be drawn, and nothing in the system asks for less of it. This is
    /// read again each time.
    fn has_glass(&self) -> bool {
        false
    }

    /// Whether the window is on the screen. It fails on another thread than the
    /// main one, and for a window that is gone.
    fn is_shown(&self, _window: WindowHandle) -> Answer<bool> {
        no_glass()
    }

    fn make_panel(&self, _window: WindowHandle) -> Answer<()> {
        no_glass()
    }

    fn set_ground(&self, _window: WindowHandle, _material: Material, _theme: Theme) -> Answer<()> {
        no_glass()
    }

    fn show(&self, _window: WindowHandle) -> Answer<()> {
        no_glass()
    }

    fn hide(&self, _window: WindowHandle) -> Answer<()> {
        no_glass()
    }

    /// Calls back once: with true when the window was drawn, and with false when it
    /// left the screen before that.
    fn when_drawn(&self, _window: WindowHandle, _call: Box<dyn FnOnce(bool) + Send>) {}
}

fn no_glass<T>() -> Answer<T> {
    Err(CapabilityError::Unsupported(
        "Only macOS has glass for windows".to_owned(),
    ))
}

#[cfg(target_os = "macos")]
use crate::macos::Mac as ThisSystem;

#[cfg(not(target_os = "macos"))]
struct ThisSystem;

#[cfg(not(target_os = "macos"))]
impl Native for ThisSystem {
    fn system(&self) -> (System, (u32, u32)) {
        (System::Windows, (0, 0))
    }
}

/// Whether windows with glass are possible here at all, whatever the settings
/// say. Only then may the web view of a window be clear.
pub fn can_draw() -> bool {
    #[cfg(target_os = "macos")]
    return crate::macos::can_draw_glass();
    #[cfg(not(target_os = "macos"))]
    false
}

pub struct Glass {
    native: Box<dyn Native>,
    guard: Arc<Mutex<Guard>>,
}

impl Glass {
    /// `folder` is the data folder of Sneck, and `wanted` the setting
    /// `window.glass`. It has to come after the check that no other Sneck runs.
    pub fn start(folder: &Path, wanted: bool) -> Self {
        Self::with(ThisSystem, folder, wanted)
    }

    fn with(native: impl Native + 'static, folder: &Path, wanted: bool) -> Self {
        Self {
            native: Box::new(native),
            guard: Arc::new(Mutex::new(Guard::start(folder, wanted))),
        }
    }

    fn guard(&self) -> MutexGuard<'_, Guard> {
        lock(&self.guard)
    }

    /// Why there is no glass although the person wants it. It comes only once, and
    /// the launcher asks for it at each opening. After it, the launcher switches
    /// `window.glass` off, in the settings and here. Then the setting shows how it
    /// is, and switching it on tries the glass again. Until that is saved, each
    /// start after a crash is solid and says so again.
    pub fn message(&self) -> Option<&'static str> {
        self.guard().message()
    }

    /// The setting `window.glass` changed. Open windows need `change` after this.
    pub fn switch(&self, wanted: bool) {
        self.guard().switch(wanted);
    }

    /// `now` with the material that windows get.
    fn look(&self, now: Look) -> Look {
        let (system, version) = self.native.system();
        let glass = self.guard().allows_glass() && !now.more_contrast && self.native.has_glass();
        now.for_windows(system, version, glass)
    }

    /// Turns a new window into a panel, which has the keyboard while another app
    /// stays the active one. Without this, opening the window makes Sneck active. A
    /// window that was made with `focusable(false)` never gets the keyboard.
    pub fn prepare(&self, window: WindowHandle) -> Answer<()> {
        let panel = self.native.make_panel(window);
        // Tauri made the window clear together with its page, so it needs a ground
        // even if it is no panel.
        self.native
            .set_ground(window, Material::Solid, Theme::Light)?;
        panel
    }

    /// Shows the window and gives it the keyboard, if it may have it. `tell` gets the look that the
    /// page has to draw, after the window has the ground for it.
    pub fn open(&self, window: WindowHandle, now: Look, tell: impl FnOnce(Look)) -> Answer<Look> {
        self.native.is_shown(window)?;
        let look = self.dress(window, now, tell)?;
        let shown = self.native.show(window);
        if shown.is_err() {
            self.guard().gone(window);
        }
        shown?;
        self.watch(window);
        Ok(look)
    }

    /// Gives an open window what fits now. A hidden one needs nothing, because
    /// `open` starts fresh.
    pub fn change(&self, window: WindowHandle, now: Look, tell: impl FnOnce(Look)) -> Answer<Look> {
        if !self.native.is_shown(window)? {
            return Ok(self.look(now));
        }
        let look = self.dress(window, now, tell)?;
        self.watch(window);
        Ok(look)
    }

    /// Hides the window and gives the keyboard back to the app that had it.
    pub fn hide(&self, window: WindowHandle) -> Answer<()> {
        let hidden = self.native.hide(window);
        self.guard().gone(window);
        hidden
    }

    /// Sneck ends on purpose, so a window that was not drawn yet means nothing.
    pub fn quit(&self) {
        self.guard().quit();
    }

    /// First the note, then the ground, then the page. The page can only be clear
    /// while there is something under it, in both directions: a solid page hides
    /// the new glass for a moment, and a clear page still has the solid window.
    fn dress(&self, window: WindowHandle, now: Look, tell: impl FnOnce(Look)) -> Answer<Look> {
        let mut look = self.look(now);
        if look.material == Material::Glass && !self.guard().may_draw(window) {
            look.material = Material::Solid;
        }
        if look.material == Material::Glass
            && self
                .native
                .set_ground(window, Material::Glass, look.theme)
                .is_err()
        {
            look.material = Material::Solid;
        }
        if look.material == Material::Solid {
            let solid = self.native.set_ground(window, Material::Solid, look.theme);
            self.guard().gone(window);
            solid?;
        }
        tell(look);
        Ok(look)
    }

    /// Removes the note after the first drawing.
    fn watch(&self, window: WindowHandle) {
        let Some(attempt) = self.guard().attempt(window) else {
            return;
        };
        let guard = Arc::clone(&self.guard);
        self.native.when_drawn(
            window,
            Box::new(move |drawn| {
                let mut guard = lock(&guard);
                if drawn {
                    guard.drawn(attempt);
                } else if guard.attempt(window) == Some(attempt) {
                    guard.gone(window);
                }
            }),
        );
    }
}

fn lock(guard: &Mutex<Guard>) -> MutexGuard<'_, Guard> {
    guard.lock().unwrap_or_else(PoisonError::into_inner)
}
