//! Draws over the screen after the launcher is gone.

use std::sync::Mutex;

use sneck_contracts::action::{
    ActionHandlers, Context, Handler, Input, LauncherWindow, Outcome, UncheckedCall,
};
use sneck_contracts::capability::{
    Answer, Appearance, Front, Later, Look, Material, OverFullScreen, OverlayMotion,
    OverlayRequest, OverlaySize, Overlays, Theme,
};
use sneck_contracts::problem::Problem;
use sneck_contracts::system::System;
use sneck_contracts::task::BoxFuture;

use crate::harness::{Bench, Fake, entry};

const CATALOG: &str = r#"
number = 97
id = "hold-a-tiny-parade"
title = "Hold a tiny parade"
does = "Sends small marching shapes across the screen for three seconds"
enter = "Start"
icon = "party-popper"
keywords = ["celebrate", "confetti"]
kind = "funny"
group = "silly"
view = "overlay"
reach = "here"
platforms = ["macos", "windows"]

[[operations]]
id = "march"
risk = "read"
ai = "always-asks"
ai_description = "Plays a three-second parade on the screen. For celebrating something."
timeout_ms = 5000
state = "ready"
launcher = "hides-first"
"#;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("hold-a-tiny-parade").on("march", March)
}

struct March;

const PARADE: OverlaySize = OverlaySize {
    width: 480,
    height: 72,
};

impl Handler for March {
    fn execute<'a>(
        &'a self,
        call: UncheckedCall,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<Outcome, Problem>> {
        Box::pin(async move {
            call.recheck(&[])?;
            let platform = context.platform();
            let motion = match platform.appearance().look()?.reduced_motion {
                true => OverlayMotion::Still,
                false => OverlayMotion::Smooth,
            };
            let overlay = OverlayRequest {
                drawing: "parade".to_owned(),
                screen: context.launcher_screen(),
                length_ms: 3000,
                motion,
                crosses: Some(PARADE),
                over_full_screen: OverFullScreen::Covers,
            };
            platform.overlays().show(overlay).await?;
            Ok(Outcome::default())
        })
    }
}

struct Calm;

impl Appearance for Calm {
    fn look(&self) -> Answer<Look> {
        Ok(Look {
            theme: Theme::Dark,
            scheduled: false,
            reduced_motion: true,
            more_contrast: false,
            less_transparency: false,
            clock_24: true,
            material: Material::Solid,
        })
    }
}

#[derive(Default)]
struct Shown(Mutex<Vec<OverlayRequest>>);

impl Overlays for &'static Shown {
    fn show(&self, overlay: OverlayRequest) -> Later<'_, ()> {
        self.0.lock().unwrap().push(overlay);
        Box::pin(std::future::ready(Ok(())))
    }
}

#[test]
fn marches_on_the_screen_of_the_launcher_and_respects_reduced_motion() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    assert_eq!(spec.operations[0].launcher, LauncherWindow::HidesFirst);
    let bench = Bench::new(&spec, &handlers, "march");
    let shown: &'static Shown = Box::leak(Box::default());
    let mut fake = Fake::on(System::Windows);
    fake.appearance = Box::new(Calm);
    fake.overlays = Box::new(shown);
    let context = bench.context(&fake).in_front(Front {
        screen: 2,
        ..Front::default()
    });
    bench.run(Input::default(), &context).unwrap();
    let expected = OverlayRequest {
        drawing: "parade".to_owned(),
        screen: 2,
        length_ms: 3000,
        motion: OverlayMotion::Still,
        crosses: Some(PARADE),
        over_full_screen: OverFullScreen::Covers,
    };
    assert_eq!(*shown.0.lock().unwrap(), [expected]);
}
