//! The time that an operation waits for somebody else does not count toward its
//! limit.

use std::task::{Context as TaskContext, Waker};
use std::time::Duration;

use sneck_contracts::action::{Services, TargetKind};
use sneck_contracts::capability::{
    Answer, AppInfo, Appearance, Bitmap, CapabilityError, Clipboard, ClipboardContents,
    ClipboardMarks, Copied, CopiedSelection, CopyPrivacy, FileInfo, FileManager, Files, Front,
    FrontFolder, Later, MayAsk, PermissionState, Permissions, Picked, PickedColor, Platform, Power,
    Rect, Screen, ScreenCapture, Selected, Selection, SessionEnd, SleepStart, Speech,
    SpeechRequest, Themes, Trash, TrashSummary, Voice,
};
use sneck_contracts::clock::Clock;
use sneck_contracts::random::{Chance, SecureRandom};
use sneck_contracts::system::{Permission, System};

use crate::guard::{NEW, Setup, Things, seen, things};
use crate::harness::{Fake, wait_for};

fn aloud() -> SpeechRequest {
    SpeechRequest {
        text: "A long text".to_owned(),
        voice: None,
    }
}

/// What the system says about each permission.
type States<'s> = &'s (dyn Fn(Permission) -> Answer<PermissionState> + Sync);

/// Every method here takes an hour, apart from the one that asks about a
/// permission.
struct Slow<'s>(Fake, States<'s>);

const HOUR: Duration = Duration::from_secs(60 * 60);

impl Permissions for Slow<'_> {
    fn state<'a>(
        &'a self,
        permission: Permission,
        _app: Option<&'a AppInfo>,
    ) -> Later<'a, PermissionState> {
        Box::pin(std::future::ready((self.1)(permission)))
    }
}

impl Services for Slow<'_> {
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
        impl Platform for Slow<'_> {
            fn system(&self) -> System {
                System::Macos
            }

            fn version(&self) -> (u32, u32) {
                (26, 5)
            }

            fn permissions(&self) -> &dyn Permissions {
                self
            }

            $(fn $part(&self) -> &dyn $trait {
                self
            })*
        }

        $(#[allow(clippy::needless_lifetimes, reason = "one line shape for all methods")]
        impl $trait for Slow<'_> {$(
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
    Appearance appearance {
        themes() -> Themes = things().themes;
        set_themes(Themes) -> () = ();
    }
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
    Files files {
        info(&'a str) -> Option<FileInfo> = None;
        list(&'a str) -> Vec<FileInfo> = Vec::new();
        read(&'a FileInfo, u64, u32) -> Vec<u8> = Vec::new();
        create(&'a str, &'a [u8]) -> FileInfo = things().file;
        append(&'a FileInfo, &'a [u8]) -> FileInfo = things().file;
        cut_end(&'a FileInfo, &'a [u8]) -> FileInfo = things().file;
        rename(&'a FileInfo, &'a str) -> FileInfo = things().file;
    }
    Power power {
        end_session(SessionEnd) -> () = ();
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
    Trash trash {
        summary() -> TrashSummary = TrashSummary::default();
        empty() -> () = ();
        put(&'a FileInfo) -> Option<FileInfo> = None;
        put_back(&'a FileInfo, &'a str) -> FileInfo = things().file;
    }
}

type Attempt = fn(&dyn Platform, &Things) -> bool;

macro_rules! attempts {
    (|$t:ident| $($part:ident.$method:ident($($given:expr),*);)*) => {
        vec![$((
            stringify!($part.$method($($given),*)),
            (|platform, $t| {
                let _: &Things = $t;
                wait_for(platform.$part().$method($($given),*)).is_ok()
            }) as Attempt,
        )),*]
    };
}

/// How long a method takes and how much of it counts as waiting.
fn waited(states: States, attempt: Attempt) -> (Duration, Duration) {
    let services = Slow(Fake::on(System::Macos), states);
    let things = things();
    let mut targets = [
        (TargetKind::Clipboard, "clipboard"),
        (TargetKind::Computer, "computer"),
        (TargetKind::File, NEW),
        (TargetKind::Trash, "trash"),
    ]
    .map(seen)
    .to_vec();
    targets.push(things.file.target().renamed("b.txt"));
    targets.push(things.themes.target());
    Setup::open(targets).look(&services, |context| {
        assert!(attempt(context.platform(), &things));
        (services.clock().elapsed(), context.waited())
    })
}

/// A person who picks something after an hour does not make an operation stuck,
/// and neither does a long text that is read aloud.
#[test]
fn time_that_somebody_else_takes_does_not_count() {
    for (name, attempt) in attempts! { |t|
        clipboard.read(MayAsk::Yes);
        file_manager.front_folder(&t.front, MayAsk::Yes);
        file_manager.selected_files(&t.front, MayAsk::Yes);
        power.sleep();
        screen_capture.pick_area();
        screen_capture.pick_color();
        selection.text(&t.front, MayAsk::Yes);
        selection.text_by_copying(&t.front, MayAsk::Yes);
        speech.speak(aloud());
    } {
        let waited = waited(&|_| Ok(PermissionState::Allowed), attempt);
        assert_eq!(waited, (HOUR, HOUR), "{name}");
    }
    for (name, attempt) in attempts! { |t|
        clipboard.read(MayAsk::No);
        clipboard.write(ClipboardContents::default(), CopyPrivacy::Secret);
        file_manager.front_folder(&t.front, MayAsk::No);
        file_manager.selected_files(&t.front, MayAsk::No);
        file_manager.desktop();
        power.can_sleep();
        screen_capture.all_screens();
        selection.text(&t.front, MayAsk::No);
        selection.text_by_copying(&t.front, MayAsk::No);
        speech.voices();
    } {
        let waited = waited(&|_| Ok(PermissionState::NotAsked), attempt);
        assert_eq!(waited, (HOUR, Duration::ZERO), "{name}");
    }
}

/// These have no `MayAsk`, and macOS can still put its question in front of them.
/// Once it says that it will not ask, the limit holds again.
#[test]
fn time_in_which_the_system_can_ask_for_a_permission_does_not_count() {
    use PermissionState::{Allowed, Denied, NotAsked, SomeApps, Unknown};
    let methods = [
        (
            Permission::AutomationFinder,
            attempts! { |_t|
                trash.empty();
                trash.summary();
            },
        ),
        (
            Permission::AutomationLoginWindow,
            attempts! { |_t|
                power.end_session(SessionEnd::Restart);
            },
        ),
        (
            Permission::AutomationSystemEvents,
            attempts! { |t|
                appearance.set_themes(t.themes);
                appearance.themes();
            },
        ),
        (
            Permission::FilesAndFolders,
            attempts! { |t|
                files.append(&t.file, b"");
                files.create(NEW, b"");
                files.cut_end(&t.file, b"");
                files.info(&t.file.path);
                files.list("/tmp");
                files.read(&t.file, 0, 1);
                files.rename(&t.file, "b.txt");
                trash.put(&t.file);
                trash.put_back(&t.file, NEW);
            },
        ),
    ];
    let no_answer = CapabilityError::failed("The system gave no answer");
    let never_asks = CapabilityError::Unsupported("Windows does not ask".to_owned());
    for (state, others, counts) in [
        (Ok(NotAsked), Ok(Allowed), HOUR),
        (Ok(Unknown), Ok(Allowed), HOUR),
        (Ok(SomeApps), Ok(Allowed), HOUR),
        (Err(no_answer), Ok(Allowed), HOUR),
        (Ok(Allowed), Ok(NotAsked), Duration::ZERO),
        (Ok(Denied), Ok(NotAsked), Duration::ZERO),
        (Err(never_asks), Ok(NotAsked), Duration::ZERO),
    ] {
        for (permission, attempts) in &methods {
            let states = |one| match one == *permission {
                true => state.clone(),
                false => others.clone(),
            };
            for (name, attempt) in attempts {
                let waited = waited(&states, *attempt);
                assert_eq!(
                    waited,
                    (HOUR, counts),
                    "{name}, {permission:?} is {state:?}"
                );
            }
        }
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
