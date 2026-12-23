//! The sound of the weather. Everything is made up while it plays, there are no
//! recordings.

#![allow(clippy::cast_precision_loss)]

mod ambience;
mod dsp;
mod speaker;
mod synth;
mod voices;

use std::sync::mpsc::{Receiver, Sender, channel};

use anyhow::Result;
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

pub use ambience::Ambience;
use speaker::Speaker;
pub use synth::{Cue, Synth};

/// Seconds that the last sounds need to fade before the output closes.
const FADES_FOR: f32 = 1.6;

/// Seconds until a new try after the output broke down.
const TRIES_AGAIN_AFTER: f32 = 2.0;

/// Break-downs in a row after which nothing is tried again.
const MOST_TRIES: u8 = 3;

/// An output that played this many seconds works.
const WORKS_AFTER: f32 = 10.0;

/// What to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum SoundMode {
    #[default]
    Off,
    /// Rain, wind, thunder, birds and whatever else there is to hear.
    Weather,
    /// The same over soft, steady noise.
    Noise,
}

impl SoundMode {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Weather => "Weather",
            Self::Noise => "Weather + soft noise",
        }
    }

    /// What there is to hear in this mode, at a volume from 0 to 100.
    #[must_use]
    pub fn mix(self, air: Ambience, volume: u8) -> Option<Ambience> {
        if self == Self::Off {
            return None;
        }
        // The ear hears half the pressure as much more than half as loud.
        let volume = (f32::from(volume.min(100)) / 100.0).powf(1.7) * 1.7;
        let noise = if self == Self::Noise { 1.0 } else { 0.0 };
        Some(Ambience {
            volume,
            noise,
            ..air
        })
    }
}

type Start = fn(Receiver<Cue>) -> Result<Box<dyn Speaker>>;

/// Plays the weather while somebody wants to hear it.
pub struct Sound {
    start: Start,
    playing: Option<Playing>,
    strike: u32,
    /// Seconds since the sound was turned off, or since the output broke down.
    quiet: f32,
    tries: u8,
}

struct Playing {
    speaker: Box<dyn Speaker>,
    cues: Sender<Cue>,
    air: Ambience,
    seconds: f32,
}

impl std::fmt::Debug for Sound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sound")
            .field("is_playing", &self.playing.is_some())
            .field("tries", &self.tries)
            .finish_non_exhaustive()
    }
}

impl Default for Sound {
    fn default() -> Self {
        Self::new(speaker::start)
    }
}

impl Sound {
    fn new(start: Start) -> Self {
        Self {
            start,
            playing: None,
            strike: 0,
            quiet: 0.0,
            tries: 0,
        }
    }

    /// Plays `air` from now on, or fades out without it. Call it for every frame,
    /// `seconds` after the last one.
    pub fn update(&mut self, air: Option<Ambience>, seconds: f32) {
        self.quiet += seconds;
        let Some(air) = air else {
            self.fade_out();
            return;
        };
        if self
            .playing
            .as_ref()
            .is_some_and(|it| it.speaker.has_failed())
        {
            self.playing = None;
            self.quiet = 0.0;
        }
        if self.playing.is_none() && !self.is_unavailable() {
            self.try_to_play();
        }
        if let Some(playing) = &mut self.playing {
            playing.change_to(air);
            playing.seconds += seconds;
            self.quiet = 0.0;
            if playing.seconds > WORKS_AFTER {
                self.tries = 0;
            }
        }
    }

    /// Lets thunder follow lightning. Each `id` thunders once.
    pub fn strike(&mut self, id: u32) {
        if id == self.strike {
            return;
        }
        self.strike = id;
        if let Some(playing) = &self.playing {
            // Lightning strikes at all distances, and light arrives first.
            let distance = (id as f32 * 0.618_034).fract();
            let strike = Cue::Strike {
                delay: 0.35 + distance * 3.4,
                closeness: 1.0 - distance * 0.8,
            };
            // If nobody listens any more, the next update notices.
            let _ = playing.cues.send(strike);
        }
    }

    /// Whether this computer cannot play anything.
    #[must_use]
    pub fn is_unavailable(&self) -> bool {
        self.playing.is_none() && self.tries >= MOST_TRIES
    }

    /// Why nothing plays.
    #[must_use]
    pub const fn missing() -> &'static str {
        speaker::MISSING
    }

    fn try_to_play(&mut self) {
        if self.tries > 0 && self.quiet < TRIES_AGAIN_AFTER {
            return;
        }
        self.tries += 1;
        let (cues, receiver) = channel();
        match (self.start)(receiver) {
            Ok(speaker) => {
                self.playing = Some(Playing {
                    speaker,
                    cues,
                    air: Ambience::default(),
                    seconds: 0.0,
                });
            }
            Err(_) => self.quiet = 0.0,
        }
    }

    fn fade_out(&mut self) {
        self.tries = 0;
        let Some(playing) = &mut self.playing else {
            return;
        };
        if playing.air.volume > 0.0 {
            let silence = Ambience {
                volume: 0.0,
                ..playing.air
            };
            playing.change_to(silence);
            self.quiet = 0.0;
        } else if self.quiet > FADES_FOR {
            self.playing = None;
        }
    }
}

impl Playing {
    fn change_to(&mut self, air: Ambience) {
        if air != self.air {
            self.air = air;
            // If nobody listens any more, the next update notices.
            let _ = self.cues.send(Cue::Air(air));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    };

    struct Fake {
        fails: bool,
    }

    impl Speaker for Fake {
        fn has_failed(&self) -> bool {
            self.fails
        }
    }

    fn rain() -> Option<Ambience> {
        let air = Ambience {
            rain: 1.0,
            ..Ambience::default()
        };
        SoundMode::Weather.mix(air, 50)
    }

    #[test]
    fn it_plays_when_asked_and_closes_after_fading() {
        let mut sound = Sound::new(|_| Ok(Box::new(Fake { fails: false })));
        sound.update(None, 0.1);
        assert!(sound.playing.is_none());
        sound.update(rain(), 0.1);
        assert!(sound.playing.is_some());
        sound.update(None, 0.1);
        assert!(sound.playing.is_some(), "it needs time to fade");
        for _ in 0..20 {
            sound.update(None, 0.1);
        }
        assert!(sound.playing.is_none());
    }

    #[test]
    fn it_gives_up_after_some_tries_until_it_is_turned_off_and_on() {
        let mut sound = Sound::new(|_| anyhow::bail!("no device"));
        sound.update(rain(), 0.1);
        assert_eq!((sound.tries, sound.is_unavailable()), (1, false));
        for _ in 0..60 {
            sound.update(rain(), 0.1);
        }
        assert!(sound.is_unavailable());
        sound.update(None, 0.1);
        assert!(!sound.is_unavailable());
    }

    #[test]
    fn it_starts_again_when_the_output_breaks_down() {
        static FAILS: AtomicBool = AtomicBool::new(true);
        let mut sound = Sound::new(|_| {
            let fails = FAILS.load(Ordering::Relaxed);
            Ok(Box::new(Fake { fails }))
        });
        sound.update(rain(), 0.1);
        FAILS.store(false, Ordering::Relaxed);
        sound.update(rain(), 0.1);
        assert!(sound.playing.is_none());
        for _ in 0..25 {
            sound.update(rain(), 0.1);
        }
        assert!(sound.playing.is_some() && sound.tries == 2);
        sound.update(rain(), WORKS_AFTER);
        assert_eq!(sound.tries, 0);
    }

    #[test]
    fn changes_and_strikes_are_told_once() {
        static CUES: Mutex<Option<Receiver<Cue>>> = Mutex::new(None);
        let mut sound = Sound::new(|cues| {
            *CUES.lock().expect("lock") = Some(cues);
            Ok(Box::new(Fake { fails: false }))
        });
        sound.update(rain(), 0.1);
        sound.update(rain(), 0.1);
        sound.strike(4);
        sound.strike(4);
        let guard = CUES.lock().expect("lock");
        let cues: Vec<Cue> = guard.as_ref().expect("cues").try_iter().collect();
        assert_eq!(cues.len(), 2);
        assert_eq!(Some(cues[0]), rain().map(Cue::Air));
        assert!(matches!(cues[1], Cue::Strike { delay, closeness }
            if delay > 0.3 && delay < 4.0 && closeness > 0.1 && closeness <= 1.0));
    }

    #[test]
    fn modes_set_the_volume_and_the_noise() {
        let air = Ambience::default();
        assert_eq!(SoundMode::Off.mix(air, 100), None);
        let volume = |percent| SoundMode::Weather.mix(air, percent).map(|air| air.volume);
        assert_eq!(volume(0), Some(0.0));
        assert!(volume(30) < volume(60) && volume(100) == volume(200));
        assert!(
            SoundMode::Noise
                .mix(air, 50)
                .is_some_and(|air| air.noise > 0.9)
        );
    }
}
