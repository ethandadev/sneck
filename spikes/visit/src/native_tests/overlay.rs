//! Whether clicks go through a see-through window that covers a screen, on every
//! screen and at every scale.

use std::time::{Duration, Instant};

use tauri::{Monitor, WebviewWindow};

use crate::app::{self, OverlayReport, Signal, window};
use crate::cards;
use crate::desk::Desk;
use crate::guide::Press;
use crate::native::{front, keys, panel, system};
use crate::outcome::{Outcome, Value, Verdict};

/// Where to click in the window below, as parts of its width and height.
const SPOTS: [(f64, f64); 5] = [(0.5, 0.5), (0.1, 0.1), (0.9, 0.1), (0.1, 0.9), (0.9, 0.9)];
/// How far a click may land from where it was aimed, in points.
const NEAR: f64 = 2.0;
const WIDTH: f64 = 480.0;
const HEIGHT: f64 = 320.0;
const SOON: Duration = Duration::from_secs(5);
const CLICK: Duration = Duration::from_secs(1);

struct Pair {
    monitor: Monitor,
    below: WebviewWindow,
    above: WebviewWindow,
}

pub struct Measured {
    screens: u32,
    clicks: u32,
    arrived: u32,
    caught: u32,
    /// Not sent, because another program was at that place.
    left_out: u32,
    covered: u32,
    reduced: bool,
    motion_follows: bool,
}

pub fn run(desk: &Desk) -> Outcome {
    #[cfg(target_os = "macos")]
    if !crate::native::permissions::accessibility() {
        return Outcome::stopped("accessibility is off");
    }
    desk.show(cards::clicking());
    let Some(pairs) = open(desk) else {
        return Outcome::stopped("the windows did not open");
    };
    let measured = measure(desk, &pairs);
    for pair in &pairs {
        // It would cover the question. If it stays, the question is still there.
        let _ = pair.below.hide();
    }
    let seen = desk.ask_button(cards::seen_circles(measured.screens)) == Press::Yes;
    close(desk, pairs);
    measured.outcome(seen).with("seen on every screen", seen)
}

/// The same without the question, for a machine that nobody looks at.
pub fn unattended(desk: &Desk) -> Outcome {
    let Some(pairs) = open(desk) else {
        return Outcome::stopped("the windows did not open");
    };
    let measured = measure(desk, &pairs);
    close(desk, pairs);
    measured.outcome(true)
}

impl Measured {
    /// `seen` is what the owner says about the circles.
    fn outcome(&self, seen: bool) -> Outcome {
        let good = seen
            && self.screens > 0
            && self.arrived + self.left_out == self.clicks
            && self.covered == self.screens
            && self.motion_follows;
        let outcome = Outcome::new(if good { Verdict::Pass } else { Verdict::Fail })
            .with("clicks through", Value::Of(self.arrived, self.clicks))
            .with("clicks caught", self.caught)
            .with("clicks left out", self.left_out)
            .with("screens covered", Value::Of(self.covered, self.screens))
            .with("reduced motion", self.reduced)
            .with("motion follows it", self.motion_follows);
        if self.left_out > 0 {
            outcome.doubt("not every click could be sent")
        } else {
            outcome
        }
    }
}

fn open(desk: &Desk) -> Option<Vec<Pair>> {
    let monitors = desk.app.available_monitors().ok()?;
    let mut pairs = Vec::new();
    for (number, monitor) in monitors.into_iter().enumerate() {
        let made = make(desk, number, monitor);
        let failed = made.is_none();
        pairs.extend(made);
        if failed {
            close(desk, pairs);
            return None;
        }
    }
    (!pairs.is_empty()).then_some(pairs)
}

fn make(desk: &Desk, number: usize, monitor: Monitor) -> Option<Pair> {
    // Labels are used once, because a closed window may still be on its way out.
    let [run]: [u8; 1] = desk.random();
    desk.forget_signals();
    let below = window(&desk.app, &format!("below-{run}-{number}"), "below")
        .inner_size(WIDTH, HEIGHT)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        // It takes a click without coming to the front, so the other window stays
        // above it.
        .focusable(false)
        .accept_first_mouse(true)
        .build()
        .ok()?;
    if !desk.loaded(&below) {
        let _ = below.destroy();
        return None;
    }
    let label = format!("above-{run}-{number}");
    let builder = window(&desk.app, &label, "above")
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false);
    #[cfg(windows)]
    let builder = builder.transparent(true);
    let above = builder.build().ok()?;
    let ready = desk.loaded(&above) && {
        let above = above.clone();
        desk.on_main(move || panel::make_overlay(&above).is_ok())
    };
    let pair = Pair {
        monitor,
        below,
        above,
    };
    if ready && pair.place(desk).is_ok() {
        return Some(pair);
    }
    close(desk, vec![pair]);
    None
}

impl Pair {
    /// The place and size of the screen, in points on macOS and pixels on Windows.
    fn screen(&self) -> ((f64, f64), (f64, f64)) {
        let scale = if cfg!(target_os = "macos") {
            self.monitor.scale_factor()
        } else {
            1.0
        };
        let (place, size) = (self.monitor.position(), self.monitor.size());
        (
            (f64::from(place.x) / scale, f64::from(place.y) / scale),
            (
                f64::from(size.width) / scale,
                f64::from(size.height) / scale,
            ),
        )
    }

    fn place(&self, desk: &Desk) -> tauri::Result<()> {
        let ((x, y), (width, height)) = self.screen();
        // Points of the page in the unit of the screen.
        let unit = if cfg!(target_os = "macos") {
            1.0
        } else {
            self.monitor.scale_factor()
        };
        let x = x + (width - WIDTH * unit) / 2.0;
        let y = y + (height - HEIGHT * unit) / 2.0;
        // Tauri translates points with the scale of the screen where the window
        // still is, so each system gets its own unit.
        self.below.set_position(if cfg!(target_os = "macos") {
            tauri::Position::Logical(tauri::LogicalPosition { x, y })
        } else {
            tauri::Position::Physical(tauri::PhysicalPosition {
                x: x as i32,
                y: y as i32,
            })
        })?;
        self.below.show()?;
        // The window takes over the scale of its screen a little later, and its size
        // in points depends on that.
        let start = Instant::now();
        while self.below.scale_factor()? != self.monitor.scale_factor() && start.elapsed() < CLICK {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.below
            .set_size(tauri::LogicalSize::new(WIDTH, HEIGHT))?;
        self.cover(desk);
        Ok(())
    }

    /// Puts the see-through window on top.
    fn cover(&self, desk: &Desk) {
        let (place, size) = self.screen();
        let label = self.above.label().to_owned();
        desk.on_main(move || panel::cover(&label, place, size));
    }

    /// Where a spot of the window below is on the screen.
    fn target(&self, (across, down): (f64, f64)) -> tauri::Result<(f64, f64)> {
        let place = self.below.inner_position()?;
        let scale = self.below.scale_factor()?;
        let (x, y) = (f64::from(place.x), f64::from(place.y));
        Ok(if cfg!(target_os = "macos") {
            (x / scale + across * WIDTH, y / scale + down * HEIGHT)
        } else {
            (x + across * WIDTH * scale, y + down * HEIGHT * scale)
        })
    }

    fn covers(&self, report: &OverlayReport) -> bool {
        let size = self.monitor.size();
        let near = |page: f64, screen: u32| (page * report.ratio - f64::from(screen)).abs() <= 2.0;
        near(report.width, size.width) && near(report.height, size.height)
    }
}

fn measure(desk: &Desk, pairs: &[Pair]) -> Measured {
    let mut measured = Measured {
        screens: u32::try_from(pairs.len()).unwrap_or(u32::MAX),
        clicks: 0,
        arrived: 0,
        caught: 0,
        left_out: 0,
        covered: 0,
        reduced: desk.on_main(system::reduced_motion),
        motion_follows: true,
    };
    // The windows get a moment to reach their size.
    std::thread::sleep(Duration::from_millis(500));
    let pointer = keys::pointer();
    for pair in pairs {
        desk.forget_signals();
        app::tell(&desk.app, pair.above.label(), "measure", ());
        let report = desk.wait(SOON, |signal| match signal {
            Signal::Overlay(report) if report.window == pair.above.label() => Some(report),
            _ => None,
        });
        match report {
            Some(report) => {
                measured.covered += u32::from(pair.covers(&report));
                measured.motion_follows &=
                    report.reduced == measured.reduced && report.moves != measured.reduced;
            }
            None => measured.motion_follows = false,
        }
        for spot in SPOTS {
            measured.clicks += 1;
            pair.cover(desk);
            // If our window is not where it should be, the click would do something
            // in another program.
            let target = pair.target(spot).ok();
            let target = target.filter(|at| {
                let at = *at;
                desk.on_main(move || front::is_ours_at(at))
            });
            let Some(target) = target else {
                measured.left_out += 1;
                continue;
            };
            desk.forget_signals();
            keys::click(target);
            let landed = desk.wait(CLICK, |signal| match signal {
                Signal::Click { window, x, y } => Some((window, x, y)),
                _ => None,
            });
            match landed {
                Some((window, x, y)) if window == pair.below.label() => {
                    let near =
                        (x - spot.0 * WIDTH).abs() <= NEAR && (y - spot.1 * HEIGHT).abs() <= NEAR;
                    measured.arrived += u32::from(near);
                }
                Some(_) => measured.caught += 1,
                None => {}
            }
        }
    }
    keys::move_pointer(pointer);
    measured
}

fn close(desk: &Desk, pairs: Vec<Pair>) {
    for pair in pairs {
        let label = pair.above.label().to_owned();
        desk.on_main(move || panel::remove(&label));
        // They are gone already if this fails.
        let _ = pair.above.destroy();
        let _ = pair.below.destroy();
    }
}
