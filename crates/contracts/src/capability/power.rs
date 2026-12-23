use std::time::Duration;

use super::{Answer, Later, unsupported, unsupported_later};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AwakeRequest {
    pub keep_screen_on: bool,
    /// Ends by itself after this time, also if Sneck hangs.
    pub longest: Option<Duration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepStart {
    Started,
    /// The computer only turned the screen off and goes on working.
    ScreenOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerEvent {
    WillSleep,
    Woke,
    /// The person or the system set the clock.
    ClockChanged,
    TimeZoneChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEnd {
    Restart,
    ShutDown,
    LogOut,
}

pub trait Power: Send + Sync {
    /// Keeps the computer awake until `allow_sleep`, or until Sneck ends. A
    /// second request replaces the first.
    fn stay_awake(&self, _request: AwakeRequest) -> Later<'_, ()> {
        unsupported_later()
    }

    fn allow_sleep(&self) -> Later<'_, ()> {
        unsupported_later()
    }

    fn can_sleep(&self) -> Later<'_, bool> {
        unsupported_later()
    }

    /// The answer can come only after the computer is awake again.
    fn sleep(&self) -> Later<'_, SleepStart> {
        unsupported_later()
    }

    /// Calls back from any thread, for as long as the launcher runs.
    fn watch(&self, _on_event: Box<dyn Fn(PowerEvent) + Send + Sync>) -> Answer<()> {
        unsupported()
    }

    /// Asks the open apps to close and never forces them, so one of them can
    /// still stop it. An answer means only that the system took the request.
    fn end_session(&self, _how: SessionEnd) -> Later<'_, ()> {
        unsupported_later()
    }
}
