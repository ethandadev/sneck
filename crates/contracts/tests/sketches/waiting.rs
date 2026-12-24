//! The time that an operation waits for somebody else does not count toward its
//! limit.

use std::task::{Context as TaskContext, Waker};
use std::time::Duration;

use sneck_contracts::action::{Services, TargetKind};
use sneck_contracts::capability::{
    Bitmap, Clipboard, ClipboardContents, ClipboardMarks, Copied, CopiedSelection, CopyPrivacy,
    FileManager, Front, FrontFolder, Later, MayAsk, Picked, PickedColor, Platform, Power, Rect,
    Screen, ScreenCapture, Selected, Selection, SleepStart, Speech, SpeechRequest, Voice,
};
use sneck_contracts::clock::Clock;
use sneck_contracts::random::{Chance, SecureRandom};
use sneck_contracts::system::System;

use crate::guard::{Setup, seen, things};
use crate::harness::{Fake, wait_for};

fn aloud() -> SpeechRequest {
    SpeechRequest {
        text: "A long text".to_owned(),
        voice: None,
    }
}

/// Every method here takes an hour.
struct Slow(Fake);

const HOUR: Duration = Duration::from_secs(60 * 60);

impl Services for Slow {
    fn platform(&self) -> &dyn Platform {
        self
    }

    fn clock(&self) -> &dyn Clock {
        &self.0.clock
    }

    fn chance(&self) -> &dyn Chance {
        &self.0
    }

    fn secure_random(&self) -> &dyn SecureRandom {
        &self.0
    }
}

macro_rules! slow {
    ($($trait:ident $part:ident {
        $($method:ident($($type:ty),*) -> $answer:ty = $value:expr;)*
    })*) => {
        impl Platform for Slow {
            fn system(&self) -> System {
                System::Macos
            }

            fn version(&self) -> (u32, u32) {
                (26, 5)
            }

            $(fn $part(&self) -> &dyn $trait {
                self
            })*
        }

        $(#[allow(clippy::needless_lifetimes, reason = "one line shape for all methods")]
        impl $trait for Slow {$(
            fn $method<'a>(&'a self, $(_: $type),*) -> Later<'a, $answer> {
                Box::pin(async move {
                    self.0.clock.wait(HOUR).await;
                    Ok($value)
                })
            }
        )*})*
    };
}

slow! {
    Clipboard clipboard {
        read(MayAsk) -> Copied = Copied {
            contents: ClipboardContents::default(),
            marks: ClipboardMarks::default(),
            change: 1,
        };
        write(ClipboardContents, CopyPrivacy) -> u64 = 1;
    }
    FileManager file_manager {
        front_folder(&'a Front, MayAsk) -> FrontFolder = FrontFolder::NoWindow;
        selected_files(&'a Front, MayAsk) -> Vec<String> = Vec::new();
        desktop() -> String = String::new();
    }
    Power power {
        sleep() -> SleepStart = SleepStart::Started;
        can_sleep() -> bool = true;
    }
    ScreenCapture screen_capture {
        pick_area() -> Picked<(Rect, Bitmap)> = None;
        pick_color() -> Picked<PickedColor> = None;
        all_screens() -> Vec<(Screen, Bitmap)> = Vec::new();
    }
    Selection selection {
        text(&'a Front, MayAsk) -> Selected = Selected::Nothing;
        text_by_copying(&'a Front, MayAsk) -> CopiedSelection = CopiedSelection {
            text: None,
            changes: 1..=1,
        };
    }
    Speech speech {
        speak(SpeechRequest) -> () = ();
        voices() -> Vec<Voice> = Vec::new();
    }
}

/// How long a method takes and how much of it counts as waiting.
fn waited(attempt: impl FnOnce(&dyn Platform, Front) -> bool) -> (Duration, Duration) {
    let services = Slow(Fake::on(System::Macos));
    let targets = [
        (TargetKind::Clipboard, "clipboard"),
        (TargetKind::Computer, "computer"),
    ];
    Setup::open(targets.map(seen).to_vec()).look(&services, |context| {
        assert!(attempt(context.platform(), things().front));
        (services.clock().elapsed(), context.waited())
    })
}

/// A person who picks something after an hour does not make an operation stuck,
/// and neither does a long text that is read aloud.
#[test]
fn time_that_somebody_else_takes_does_not_count() {
    macro_rules! waited {
        (|$front:ident| $($part:ident.$method:ident($($given:expr),*);)*) => {
            [$((
                stringify!($part.$method($($given),*)),
                waited(|platform, $front| {
                    let _ = &$front;
                    wait_for(platform.$part().$method($($given),*)).is_ok()
                }),
            )),*]
        };
    }
    for (name, waited) in waited! { |front|
        clipboard.read(MayAsk::Yes);
        file_manager.front_folder(&front, MayAsk::Yes);
        file_manager.selected_files(&front, MayAsk::Yes);
        power.sleep();
        screen_capture.pick_area();
        screen_capture.pick_color();
        selection.text(&front, MayAsk::Yes);
        selection.text_by_copying(&front, MayAsk::Yes);
        speech.speak(aloud());
    } {
        assert_eq!(waited, (HOUR, HOUR), "{name}");
    }
    for (name, waited) in waited! { |front|
        clipboard.read(MayAsk::No);
        clipboard.write(ClipboardContents::default(), CopyPrivacy::Secret);
        file_manager.front_folder(&front, MayAsk::No);
        file_manager.selected_files(&front, MayAsk::No);
        file_manager.desktop();
        power.can_sleep();
        screen_capture.all_screens();
        selection.text(&front, MayAsk::No);
        selection.text_by_copying(&front, MayAsk::No);
        speech.voices();
    } {
        assert_eq!(waited, (HOUR, Duration::ZERO), "{name}");
    }
}

/// The launcher asks while the operation still waits, and a wait that nobody
/// needs any more is over.
#[test]
fn a_wait_counts_from_its_start_to_its_end_and_once() {
    struct Never(Fake);

    impl Speech for Never {
        fn speak(&self, _request: SpeechRequest) -> Later<'_, ()> {
            Box::pin(std::future::pending())
        }
    }

    impl Platform for Never {
        fn system(&self) -> System {
            System::Macos
        }

        fn version(&self) -> (u32, u32) {
            (26, 5)
        }

        fn speech(&self) -> &dyn Speech {
            self
        }
    }

    impl Services for Never {
        fn platform(&self) -> &dyn Platform {
            self
        }

        fn clock(&self) -> &dyn Clock {
            &self.0.clock
        }

        fn chance(&self) -> &dyn Chance {
            &self.0
        }

        fn secure_random(&self) -> &dyn SecureRandom {
            &self.0
        }
    }

    let services = Never(Fake::on(System::Macos));
    let computer = seen((TargetKind::Computer, "computer"));
    Setup::open(vec![computer]).look(&services, |context| {
        let passes = || drop(services.clock().wait(HOUR));
        let starts = || {
            let mut speaks = context.platform().speech().speak(aloud());
            let mut task = TaskContext::from_waker(Waker::noop());
            assert!(speaks.as_mut().poll(&mut task).is_pending());
            speaks
        };
        passes();
        assert_eq!(context.waited(), Duration::ZERO);
        let first = starts();
        passes();
        assert_eq!(context.waited(), HOUR);
        let second = starts();
        passes();
        assert_eq!(context.waited(), 2 * HOUR);
        drop(first);
        passes();
        assert_eq!(context.waited(), 3 * HOUR);
        drop(second);
        passes();
        assert_eq!(context.waited(), 3 * HOUR);
        let third = starts();
        passes();
        drop(third);
        assert_eq!(context.waited(), 4 * HOUR);
    });
}
