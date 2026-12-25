use super::{Later, RunningApp, unsupported_later};
use crate::action::{Target, TargetKind};
use crate::value::Timestamp;

/// In the units of the desktop: points on a Mac, pixels on Windows. The main
/// screen starts at 0, 0, and other screens can have negative positions. `x` and
/// `y` are the top left corner, and `y` grows downward, on both systems.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    /// Valid until a screen is connected or removed.
    pub id: u32,
    pub frame: Rect,
    /// Without the menu bar, the Dock and the taskbar.
    pub usable: Rect,
    /// 200 means two pixels for each unit.
    pub scale_percent: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub id: u64,
    pub app: RunningApp,
    pub title: Option<String>,
    pub frame: Rect,
    pub screen: u32,
    pub full_screen: FullScreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullScreen {
    No,
    Yes,
    /// A game owns the whole screen, so nothing can be drawn over it.
    Exclusive,
}

impl WindowInfo {
    /// Titles change all the time, so the title is shown but no fact.
    pub fn target(&self) -> Target {
        let title = self.title.as_deref();
        let title = title.filter(|title| !title.trim().is_empty());
        let name = title.unwrap_or(&self.app.app.name);
        Target::new(TargetKind::Window, self.id.to_string(), name)
            .fact("process", self.app.process)
            .fact("started_at", self.app.started_at)
            .show(&self.app.app.name)
    }
}

/// What was in front when the launcher opened. It is noted once and used until
/// the launcher closes, because the launcher itself is in front after that.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Front {
    pub app: Option<RunningApp>,
    pub window: Option<WindowInfo>,
    /// The screen the launcher opens on: the one with this window, or the main
    /// one.
    pub screen: u32,
    pub noted_at: Timestamp,
}

/// Windows of other apps, and the screens.
pub trait Windows: Send + Sync {
    /// Asks only the system and never the app, which may hang. The window and
    /// the app can therefore be missing.
    fn front(&self) -> Later<'_, Front> {
        unsupported_later()
    }

    fn list(&self) -> Later<'_, Vec<WindowInfo>> {
        unsupported_later()
    }

    /// Brings a window to the front. An answer means that it is there now.
    fn focus<'a>(&'a self, _window: &'a WindowInfo) -> Later<'a, ()> {
        unsupported_later()
    }

    /// Returns where the window ended up, because an app can refuse a size.
    fn place<'a>(&'a self, _window: &'a WindowInfo, _frame: Rect) -> Later<'a, Rect> {
        unsupported_later()
    }

    /// The main screen comes first.
    fn screens(&self) -> Later<'_, Vec<Screen>> {
        unsupported_later()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::AppInfo;
    use crate::names::AppId;

    #[test]
    fn a_window_without_a_title_has_the_name_of_its_app() {
        let named = |title: Option<&str>| {
            let window = WindowInfo {
                id: 7,
                app: RunningApp {
                    app: AppInfo {
                        id: AppId::fixed("com.example.notes"),
                        name: "Notes".to_owned(),
                        path: None,
                    },
                    process: 1,
                    started_at: Timestamp(2),
                    elevated: false,
                },
                title: title.map(str::to_owned),
                frame: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                screen: 0,
                full_screen: FullScreen::No,
            };
            window.target().name
        };
        assert_eq!(named(Some("Plan")), "Plan");
        for title in [None, Some(""), Some(" \t")] {
            assert_eq!(named(title), "Notes", "{title:?}");
        }
    }
}
