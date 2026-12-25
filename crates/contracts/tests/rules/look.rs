use sneck_contracts::capability::{Look, Material, Theme};
use sneck_contracts::settings::{Document, WINDOW_GLASS};
use sneck_contracts::system::System;

fn look(less_transparency: bool, more_contrast: bool) -> Look {
    Look {
        theme: Theme::Dark,
        scheduled: false,
        reduced_motion: false,
        more_contrast,
        less_transparency,
        clock_24: true,
        material: Material::Solid,
    }
}

/// On anything older or on Windows there would be no ground behind the text. The
/// two settings of the system for less transparency and for more contrast each
/// stand for themselves.
#[test]
fn only_a_new_enough_mac_draws_glass() {
    use System::{Macos, Windows};
    for (system, version, glass, less_transparency, more_contrast, material) in [
        (Macos, (26, 0), true, false, false, Material::Glass),
        (Macos, (27, 3), true, false, false, Material::Glass),
        (Macos, (15, 7), true, false, false, Material::Solid),
        (Macos, (26, 5), false, false, false, Material::Solid),
        (Macos, (26, 5), true, true, false, Material::Solid),
        (Macos, (26, 5), true, false, true, Material::Solid),
        (Macos, (26, 5), true, true, true, Material::Solid),
        (Windows, (11, 0), true, false, false, Material::Solid),
        (Windows, (26, 0), true, false, false, Material::Solid),
    ] {
        let before = look(less_transparency, more_contrast);
        let after = before.for_windows(system, version, glass);
        let case = (system, version, glass, less_transparency, more_contrast);
        assert_eq!(after, Look { material, ..before }, "{case:?}");
        // Glass goes away again when the person turns it off.
        let off = after.for_windows(system, version, false);
        assert_eq!(off, before, "{case:?}");
    }
}

#[test]
fn glass_is_on_until_the_person_turns_it_off() {
    let glass = |text| Document::parse(text).unwrap().get(&WINDOW_GLASS).value;
    assert!(glass(""));
    assert!(!glass("window.glass = false"));
}
