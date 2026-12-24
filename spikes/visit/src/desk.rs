//! What a test works with: the guide, the signals from the windows and what is
//! saved. Tests run one after the other on a thread of their own, so they read
//! like a list of steps and may wait.

use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::app::{self, GUIDE, Shared, Signal};
use crate::guide::{Answer, Card, Press, Row, View};
use crate::outcome::{Outcome, Verdict, Version};
use crate::plan::{System, Test};
use crate::saved::{Saved, Store};

/// How long a page may take to load.
const LOADING: Duration = Duration::from_secs(20);

pub struct Desk {
    pub app: AppHandle,
    pub store: Store,
    pub saved: Saved,
    answers: Receiver<Answer>,
    signals: Receiver<Signal>,
    current: Option<Test>,
}

impl Desk {
    pub fn new(
        app: AppHandle,
        answers: Receiver<Answer>,
        signals: Receiver<Signal>,
        store: Store,
    ) -> Self {
        Self {
            saved: store.load(),
            app,
            store,
            answers,
            signals,
            current: None,
        }
    }

    pub fn shared(&self) -> State<'_, Shared> {
        self.app.state()
    }

    pub fn build(&self) -> String {
        self.app.package_info().version.to_string()
    }

    /// Whether this is another build than the one the visit began with.
    pub fn updated(&self) -> bool {
        let first = self.saved.first_build.as_ref();
        first.is_some_and(|first| *first != self.build())
    }

    pub fn random<const LENGTH: usize>(&self) -> [u8; LENGTH] {
        let mut bytes = [0; LENGTH];
        getrandom::fill(&mut bytes).expect("the system gives random numbers");
        bytes
    }

    /// Runs something on the main thread, where both systems want everything that
    /// has to do with windows, and waits for the answer.
    pub fn on_main<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static) -> T {
        let (sender, receiver) = mpsc::channel();
        self.app
            .run_on_main_thread(move || {
                let _ = sender.send(work());
            })
            .expect("the app is running");
        receiver.recv().expect("the app is running")
    }

    pub fn set_current(&mut self, test: Option<Test>) {
        self.current = test;
    }

    /// Shows a card and goes on.
    pub fn show(&self, card: Card) {
        self.show_with(card, false);
    }

    fn show_with(&self, card: Card, open: bool) {
        let view = View {
            system: System::HERE,
            build: self.build(),
            tests: System::HERE
                .tests()
                .iter()
                .map(|test| {
                    let last = self.saved.last(*test);
                    Row {
                        test: *test,
                        name: test.name(),
                        verdict: last.map(|(verdict, _)| verdict),
                        tries: last.map_or(0, |(_, tries)| tries),
                    }
                })
                .collect(),
            open,
            current: self.current,
            card,
        };
        *self.shared().view() = Some(view.clone());
        app::tell(&self.app, GUIDE, "view", view);
    }

    /// Shows a card and waits for a click on one of its buttons or on a test.
    pub fn ask(&self, card: Card) -> Answer {
        self.forget_answers();
        self.show_with(card, true);
        self.next_answer()
    }

    /// Shows a card and waits for a click on one of its buttons.
    pub fn ask_button(&self, card: Card) -> Press {
        self.forget_answers();
        self.show(card);
        loop {
            if let Answer::Button(press) = self.next_answer() {
                return press;
            }
        }
    }

    fn next_answer(&self) -> Answer {
        // The sender lives as long as the app, so this ends only with a click.
        self.answers.recv().expect("the app is running")
    }

    pub fn forget_answers(&self) {
        while self.answers.try_recv().is_ok() {}
    }

    /// Whether a button was clicked since the last question.
    pub fn pressed(&self) -> Option<Press> {
        self.answers.try_iter().find_map(|answer| match answer {
            Answer::Button(press) => Some(press),
            Answer::Test(_) => None,
        })
    }

    pub fn forget_signals(&self) {
        while self.signals.try_recv().is_ok() {}
    }

    pub fn next_signal(&self) -> Option<Signal> {
        self.signals.try_recv().ok()
    }

    /// Waits for a signal that `wanted` accepts and drops all others.
    pub fn wait<T>(
        &self,
        limit: Duration,
        mut wanted: impl FnMut(Signal) -> Option<T>,
    ) -> Option<T> {
        let end = Instant::now() + limit;
        loop {
            match self
                .signals
                .recv_timeout(end.saturating_duration_since(Instant::now()))
            {
                Ok(signal) => {
                    if let Some(found) = wanted(signal) {
                        return Some(found);
                    }
                }
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    /// Waits until the page of a window has loaded.
    pub fn loaded(&self, window: &WebviewWindow) -> bool {
        self.wait(LOADING, |signal| match signal {
            Signal::Ready(label) if label == window.label() => Some(()),
            _ => None,
        })
        .is_some()
    }

    /// Brings the guide back to the front after a test.
    pub fn show_guide(&self) {
        app::show_guide(&self.app);
    }

    pub fn save(&self) -> io::Result<()> {
        self.store.save(&self.saved, &self.result())
    }

    pub fn result(&self) -> String {
        self.saved.result(&self.build(), &self.system())
    }

    /// The system and its screens.
    fn system(&self) -> Outcome {
        let screens = self.app.available_monitors().unwrap_or_default();
        #[cfg(any(target_os = "macos", windows))]
        let (version, build) = {
            use crate::native::system;
            (system::version(), system::build())
        };
        #[cfg(not(any(target_os = "macos", windows)))]
        let (version, build) = (Version::new(std::env::consts::OS), Version::new("none"));
        let mut outcome = Outcome::new(Verdict::Info)
            .with("system", version)
            .with("build", build)
            .with("processor", Version::new(std::env::consts::ARCH))
            .with("screens", i64::try_from(screens.len()).unwrap_or_default());
        for screen in screens {
            let percent = (screen.scale_factor() * 100.0).round() as i64;
            outcome = outcome.with("scale percent", percent);
        }
        outcome
    }
}
