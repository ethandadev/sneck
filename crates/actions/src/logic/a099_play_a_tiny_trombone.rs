//! Action 99: Play a tiny trombone.

use std::f64::consts::TAU;

use thiserror::Error;

use super::a091_make_text_sarcastic::{Chance, Shown};
use super::a094_translate_to_or_from_morse_code::{FRAMES_PER_SECOND, Output, fade};

pub const PLAYING: &str = "Playing. Esc stops it.";
pub const NAME_OF_THE_TUNE: &str = "Air for a jammed drawer";
/// What a screen reader says for the drawing.
pub const DRAWING: &str = "A tiny trombone";

const SOUND_IS_OFF: &str = "Sound is off, so imagine it";
const TURN_IT_UP: &str = "To hear it, turn the sound up and run this again.";
const CONNECT_SOME: &str =
    "No speakers or headphones were found. Connect some, then run this again.";
const IMAGINED: [&str; 4] = [
    "It lasts three seconds. Take your time.",
    "The imagined version has better acoustics.",
    "The trombone went through the motions.",
    "An imagined trombone needs no clearance on either side.",
];
const PLAYED: [&str; 17] = [
    "Nothing was repaired. It was acknowledged.",
    "The disaster was minor. The tune was to scale.",
    "Played in full. The disaster is now official.",
    "This tune is not an admission of fault.",
    "The trombone has nothing to add.",
    "One trombone attended. That is the usual number.",
    "The instrument is tiny. The regret is standard size.",
    "Your volume was not changed. Only the mood.",
    "For minor disasters only. Major ones need a full band.",
    "Three seconds were set aside for this and used in full.",
    "It all fits in a coat pocket, sorrow included.",
    "The conference phone asked for an encore and was muted.",
    "Played for one sandwich, clearly labeled, missing.",
    "Played for a pen that worked until the signature.",
    "Played for the umbrella, which is at the office. The rain is not.",
    "Played for a tab that was closed with the others.",
    "Played for the projector, which could not find its cable.",
];
const RARE: [&str; 3] = [
    "One note was slightly happy. It has been spoken to.",
    "A second trombone was invited and did not come.",
    "The sheet music is one line long and says sorry.",
];
const RESTARTED: [&str; 3] = [
    "From the top.",
    "Restarted. The trombone does not do middles.",
    "Started again. Two trombones would have been excessive.",
];
const STOPPED: [&str; 2] = [
    "Stopped. The disaster will have to manage without.",
    "Stopped early. The unused sadness has been returned.",
];
/// Only after the first second and before the last note sags.
const STOPPED_PARTWAY: &str = "Stopped partway. The saddest part was still to come.";
const BEEPS: &str = "The beeps needed the speaker, so the trombone stopped. One sound at a time.";

/// Three seconds.
pub const FRAMES: usize = 3 * FRAMES_PER_SECOND;
/// Out of 1. Headphones may be on.
const PEAK: f64 = 0.24;

/// The melody, written for this action. Each note has its pitch in half steps
/// from the A of 440 Hz, the moment it starts and how loud it is. It climbs, slips,
/// tries once more, falls further and then sags.
const NOTES: [(f64, f64, f64); 6] = [
    (-2.0, 0.0, 0.8),
    (1.0, 0.36, 0.9),
    (-3.0, 0.68, 0.85),
    (0.0, 1.06, 1.0),
    (-6.0, 1.36, 0.85),
    (-7.0, 1.82, 0.9),
];
/// The slide takes this long to reach the next note.
const SLIDE: f64 = 0.09;
/// When the last note starts to sag, and how far it sags in half steps.
const SAG: (f64, f64) = (2.2, -2.5);
/// How loud the overtones of a full note are, starting with the note itself.
const OVERTONES: [f64; 9] = [0.75, 1.0, 0.85, 0.6, 0.42, 0.28, 0.18, 0.11, 0.07];

/// The tune, from -1 to 1, with [`FRAMES_PER_SECOND`] and one channel. It starts
/// and ends with silence.
pub fn tune() -> Vec<f32> {
    let mut angle = 0.0;
    let mut samples: Vec<f64> = (0..FRAMES)
        .map(|at| {
            let time = at as f64 / FRAMES_PER_SECOND as f64;
            angle += TAU * pitch(time) / FRAMES_PER_SECOND as f64;
            let breath = breath(time);
            // A brass instrument gets brighter the harder somebody blows.
            let tone: f64 = (1..)
                .zip(OVERTONES)
                .map(|(number, loud)| {
                    loud * breath.powf(1.0 + 0.35 * f64::from(number))
                        * (angle * f64::from(number)).sin()
                })
                .sum();
            let rise = fade(at, FRAMES_PER_SECOND / 40);
            let fall = fade(FRAMES - 1 - at, FRAMES_PER_SECOND / 2);
            tone * rise * fall
        })
        .collect();
    let peak = samples
        .iter()
        .fold(0.0_f64, |peak, sample| peak.max(sample.abs()));
    if peak > 0.0 {
        samples.iter_mut().for_each(|sample| *sample *= PEAK / peak);
    }
    samples.into_iter().map(|sample| sample as f32).collect()
}

/// Rises softly from 0 to 1 while the time goes from `start` to `end`.
fn soft(time: f64, start: f64, end: f64) -> f64 {
    let part = ((time - start) / (end - start)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// In Hz.
fn pitch(time: f64) -> f64 {
    let mut steps = NOTES[0].0;
    for two in NOTES.windows(2) {
        steps += (two[1].0 - two[0].0) * soft(time, two[1].1, two[1].1 + SLIDE);
    }
    let last = NOTES[NOTES.len() - 1].1;
    let trembling = 0.35 * soft(time, last + 0.15, last + 0.6) * (TAU * 5.2 * time).sin();
    steps += SAG.1 * soft(time, SAG.0, 3.0) + trembling;
    440.0 * 2.0_f64.powf(steps / 12.0)
}

/// How hard it is blown, from 0 to 1. Each note starts with a small push, and a
/// short dip separates it from the one before.
fn breath(time: f64) -> f64 {
    let mut loud = NOTES[0].2 * (1.0 - 0.25 * soft(time, 0.05, 0.3));
    for (_, start, full) in &NOTES[1..] {
        let dip =
            1.0 - 0.7 * soft(time, start - 0.04, *start) * (1.0 - soft(time, *start, start + 0.05));
        let push = full * (1.0 - 0.25 * soft(time, start + 0.05, start + 0.3));
        loud += (push - loud) * soft(time, *start, start + 0.05);
        loud *= dip;
    }
    loud
}

/// The sound output could not be used or went away. That it is off is no error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TuneError {
    #[error(
        "The sound output changed, so the tune stopped. Run it again to hear it from the start."
    )]
    OutputChanged,
    #[error(
        "The sound output did not open, so nothing was played. Check the sound settings, then run this again."
    )]
    OutputDidNotOpen,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Start {
    /// Play this from its beginning, in place of any other sound of Sneck. Never
    /// change the volume or the mute switch for it.
    Play {
        samples: Vec<f32>,
        line: &'static str,
    },
    /// Nobody would hear it, so play nothing and show these lines.
    Imagine {
        title: &'static str,
        what_to_do: &'static str,
        /// For a view with room for a third line.
        line: Option<&'static str>,
    },
}

/// Why there was no more sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// All three seconds were played.
    Finished,
    /// Esc, after so many frames.
    Stopped { frames: usize },
    /// Action 94 needed the speaker.
    Beeps,
}

/// The lines that were shown so far. Kept while Sneck runs and never saved.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trombone {
    imagined: Shown,
    played: Shown,
    restarted: Shown,
    stopped: Shown,
}

impl Trombone {
    /// Run the action. `output` is the default sound output, or `None` if there is
    /// none. `is_playing` says whether the last tune has not ended yet.
    pub fn start(
        &mut self,
        output: Option<Output>,
        is_playing: bool,
        chance: &mut Chance<'_>,
    ) -> Start {
        let what_to_do = match output {
            None => CONNECT_SOME,
            Some(output) if output.is_silent() => TURN_IT_UP,
            Some(_) => {
                let restarted = is_playing.then(|| self.restarted.next_of(&RESTARTED, chance));
                return Start::Play {
                    samples: tune(),
                    line: restarted.flatten().unwrap_or(PLAYING),
                };
            }
        };
        Start::Imagine {
            title: SOUND_IS_OFF,
            what_to_do,
            line: self.imagined.next_of(&IMAGINED, chance),
        }
    }

    /// What to say when the sound has ended.
    pub fn after(&mut self, how: Ended, chance: &mut Chance<'_>) -> Option<&'static str> {
        match how {
            Ended::Finished => self.played.next(&[], &RARE, &PLAYED, chance),
            Ended::Stopped { frames } => {
                let mut lines = STOPPED.to_vec();
                let seconds = frames as f64 / FRAMES_PER_SECOND as f64;
                if (1.0..SAG.0).contains(&seconds) {
                    lines.push(STOPPED_PARTWAY);
                }
                self.stopped.next_of(&lines, chance)
            }
            Ended::Beeps => Some(BEEPS),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::a091_make_text_sarcastic::testing::*;
    use super::*;

    const ON: Output = Output {
        volume: Some(30),
        muted: Some(false),
    };

    #[test]
    fn the_example_of_the_spec() {
        let Start::Play { samples, line } =
            Trombone::default().start(Some(ON), false, &mut no_chance)
        else {
            panic!("it must play");
        };
        assert_eq!((samples.len(), line), (144_000, PLAYING));
        assert_eq!((samples[0], samples[143_999]), (0.0, 0.0));
        let peak = samples
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!((0.23..=0.25).contains(&peak), "{peak}");
    }

    #[test]
    fn a_silent_output_plays_nothing() {
        let muted = Output {
            muted: Some(true),
            ..ON
        };
        let zero = Output {
            volume: Some(0),
            ..ON
        };
        for (output, expected) in [
            (Some(muted), TURN_IT_UP),
            (Some(zero), TURN_IT_UP),
            (None, CONNECT_SOME),
        ] {
            for is_playing in [false, true] {
                let Start::Imagine {
                    title,
                    what_to_do,
                    line,
                } = Trombone::default().start(output, is_playing, &mut no_chance)
                else {
                    panic!("nobody would hear it");
                };
                assert_eq!(
                    (title, what_to_do),
                    ("Sound is off, so imagine it", expected)
                );
                assert_eq!(line, Some(IMAGINED[0]));
            }
        }
        // An output that says nothing about itself is tried.
        let unknown = Output {
            volume: None,
            muted: None,
        };
        assert!(matches!(
            Trombone::default().start(Some(unknown), false, &mut no_chance),
            Start::Play { .. }
        ));
    }

    #[test]
    fn it_starts_and_ends_softly() {
        let samples = tune();
        assert!(samples.iter().all(|sample| sample.is_finite()));
        let loudest = |part: &[f32]| {
            part.iter()
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
        };
        // The first and last millisecond are far too quiet to click.
        assert!(loudest(&samples[..48]) < 0.002);
        assert!(loudest(&samples[FRAMES - 48..]) < 0.0001);
        assert!(loudest(&samples[FRAMES - 4_800..]) < 0.03);
        // Nowhere does it jump. The highest overtone at full level sets the limit.
        let steepest = samples
            .windows(2)
            .fold(0.0_f32, |most, two| most.max((two[1] - two[0]).abs()));
        assert!(steepest < 0.08, "{steepest}");
        // It never stops in the middle either.
        assert!(
            samples[2_400..FRAMES - 24_000]
                .chunks(960)
                .all(|part| loudest(part) > 0.01)
        );
        // The two halves of the wave are about even, so no speaker is held to one side.
        let middle = samples.iter().map(|sample| f64::from(*sample)).sum::<f64>() / FRAMES as f64;
        assert!(middle.abs() < 0.001, "{middle}");
    }

    #[test]
    fn the_melody_is_not_a_plain_fall() {
        let steps: Vec<f64> = NOTES.windows(2).map(|two| two[1].0 - two[0].0).collect();
        assert_eq!(steps, [3.0, -4.0, 3.0, -6.0, -1.0]);
        // Each note is reached and held for a while.
        for (note, start, _) in NOTES {
            let wanted = 440.0 * 2.0_f64.powf(note / 12.0);
            for time in [start + SLIDE, start + SLIDE + 0.05] {
                assert!(
                    (pitch(time) / wanted - 1.0).abs() < 0.001,
                    "{note} at {time}"
                );
            }
        }
        assert!(pitch(2.99) < pitch(2.0) * 0.9);
        // Even its highest overtone is far below what the sample rate can hold.
        let highest = (0..300)
            .map(|at| pitch(f64::from(at) / 100.0))
            .fold(0.0, f64::max);
        assert!(highest * (OVERTONES.len() as f64) < 5_000.0);
    }

    #[test]
    fn lines_after_the_tune() {
        let mut chance = seeded(99);
        let mut trombone = Trombone::default();
        let mut latest = "";
        let mut seen = HashSet::new();
        for _ in 0..3_000 {
            let line = trombone.after(Ended::Finished, &mut chance).unwrap();
            assert_ne!(line, latest);
            latest = line;
            seen.insert(line);
        }
        assert_eq!(seen, PLAYED.into_iter().chain(RARE).collect());
        assert_eq!(trombone.after(Ended::Beeps, &mut chance), Some(BEEPS));

        let mut stopped = |frames| -> HashSet<_> {
            (0..50)
                .filter_map(|_| trombone.after(Ended::Stopped { frames }, &mut chance))
                .collect()
        };
        assert_eq!(stopped(0).len(), 2);
        assert_eq!(stopped(47_999).len(), 2);
        for frames in [48_000, 105_000] {
            assert!(stopped(frames).contains(STOPPED_PARTWAY));
        }
        // The last note sags from 2.2 seconds on.
        for frames in [105_601, FRAMES] {
            assert_eq!(stopped(frames), HashSet::from(STOPPED));
        }
    }

    #[test]
    fn running_it_again_starts_over() {
        let mut chance = seeded(1);
        let mut trombone = Trombone::default();
        for _ in 0..4 {
            let Start::Play { samples, line } = trombone.start(Some(ON), true, &mut chance) else {
                panic!("it must play");
            };
            assert_eq!(samples.len(), FRAMES);
            assert!(RESTARTED.contains(&line));
        }
    }

    #[test]
    fn everything_is_well_written() {
        for list in [&IMAGINED[..], &PLAYED, &RARE, &RESTARTED, &STOPPED] {
            assert_well_written(list);
        }
        assert_well_written(&[
            PLAYING,
            NAME_OF_THE_TUNE,
            DRAWING,
            SOUND_IS_OFF,
            TURN_IT_UP,
            CONNECT_SOME,
            STOPPED_PARTWAY,
            BEEPS,
        ]);
        assert_well_written(&[
            &TuneError::OutputChanged.to_string(),
            &TuneError::OutputDidNotOpen.to_string(),
        ]);
    }
}
