//! What birds sing: phrases of short whistled syllables.

use std::f32::consts::{PI, TAU};

use crate::sound::dsp::Random;

const MOST_SYLLABLES: usize = 16;

/// One whistle. The pitch slides from `from` to `to`, in hertz.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Syllable {
    from: f32,
    to: f32,
    /// How far the pitch bends up in the middle. Negative values bend down.
    bend: f32,
    seconds: f32,
    /// Silence before it.
    pause: f32,
    /// How often and how far the pitch trembles.
    trill: (f32, f32),
}

/// A phrase, and how far the bird is with it.
#[derive(Debug, Clone, Default)]
pub(super) struct Song {
    syllables: [Syllable; MOST_SYLLABLES],
    count: usize,
    at: usize,
    /// Seconds in the current syllable. Negative during its pause.
    age: f32,
    phase: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Species {
    GreatTit,
    WillowWarbler,
    Blackbird,
    Robin,
    Chiffchaff,
    Cuckoo,
    Owl,
}

impl Song {
    pub(super) fn new(species: Species, random: &mut Random) -> Self {
        let mut song = Self::default();
        match species {
            Species::GreatTit => song.great_tit(random),
            Species::WillowWarbler => song.willow_warbler(random),
            Species::Blackbird => song.blackbird(random),
            Species::Robin => song.robin(random),
            Species::Chiffchaff => song.chiffchaff(random),
            Species::Cuckoo => song.cuckoo(random),
            Species::Owl => song.owl(random),
        }
        song.age = -song.syllables[0].pause;
        song
    }

    fn push(&mut self, syllable: Syllable) {
        if self.count < MOST_SYLLABLES {
            self.syllables[self.count] = syllable;
            self.count += 1;
        }
    }

    /// "Teacher, teacher": two notes that take turns.
    fn great_tit(&mut self, random: &mut Random) {
        let pitch = random.between(0.94, 1.06);
        let pace = random.between(0.9, 1.15);
        let pairs = 3 + usize::from(random.unit() > 0.4) + usize::from(random.unit() > 0.6);
        for _ in 0..pairs {
            for (from, to, seconds) in [(4700.0, 4550.0, 0.085), (3500.0, 3380.0, 0.125)] {
                self.push(Syllable {
                    from: from * pitch,
                    to: to * pitch,
                    bend: 60.0,
                    seconds: seconds * pace,
                    pause: 0.045 * pace,
                    ..Syllable::default()
                });
            }
        }
    }

    /// A cascade that falls and slows down.
    fn willow_warbler(&mut self, random: &mut Random) {
        let top = random.between(5000.0, 5500.0);
        let count = 11 + usize::from(random.unit() > 0.5) * 2;
        for index in 0..count {
            let share = index as f32 / count as f32;
            let pitch = top * (1.0 - share * 0.46) * random.between(0.97, 1.03);
            self.push(Syllable {
                from: pitch * 1.12,
                to: pitch * 0.9,
                bend: 90.0,
                seconds: 0.07 + share * 0.09,
                pause: 0.05 + share * 0.035,
                ..Syllable::default()
            });
        }
    }

    /// Calm, round notes, then a short twitter.
    fn blackbird(&mut self, random: &mut Random) {
        for _ in 0..4 + usize::from(random.unit() > 0.5) {
            let from = random.between(1750.0, 2700.0);
            self.push(Syllable {
                from,
                to: from * random.between(0.82, 1.2),
                bend: random.signed() * 180.0,
                seconds: random.between(0.12, 0.3),
                pause: random.between(0.03, 0.1),
                ..Syllable::default()
            });
        }
        for _ in 0..4 {
            let from = random.between(4200.0, 6200.0);
            self.push(Syllable {
                from,
                to: from * random.between(0.7, 1.25),
                seconds: random.between(0.035, 0.07),
                pause: random.between(0.015, 0.04),
                ..Syllable::default()
            });
        }
    }

    /// Thin, silvery notes with trills, high and low by turns.
    fn robin(&mut self, random: &mut Random) {
        for index in 0..7 + usize::from(random.unit() > 0.5) * 2 {
            let is_high = index % 2 == 0;
            let from = if is_high {
                random.between(5200.0, 6900.0)
            } else {
                random.between(2900.0, 4100.0)
            };
            let is_trill = random.unit() > 0.55;
            self.push(Syllable {
                from,
                to: from * random.between(0.72, 1.1),
                bend: random.signed() * 250.0,
                seconds: if is_trill {
                    0.24
                } else {
                    random.between(0.06, 0.15)
                },
                pause: random.between(0.02, 0.09),
                trill: if is_trill {
                    (26.0, from * 0.07)
                } else {
                    (0.0, 0.0)
                },
            });
        }
    }

    /// Its own name, over and over.
    fn chiffchaff(&mut self, random: &mut Random) {
        for index in 0..8 + usize::from(random.unit() > 0.5) * 3 {
            let is_chiff = index % 2 == 0 || random.unit() > 0.8;
            let from = if is_chiff { 5400.0 } else { 4500.0 };
            self.push(Syllable {
                from,
                to: from * 0.72,
                seconds: 0.075,
                pause: random.between(0.15, 0.19),
                ..Syllable::default()
            });
        }
    }

    /// A falling third from the other side of the lake.
    fn cuckoo(&mut self, random: &mut Random) {
        let pitch = random.between(0.97, 1.03);
        for _ in 0..3 + usize::from(random.unit() > 0.5) * 2 {
            for (from, seconds, pause) in [(660.0, 0.16, 0.62), (540.0, 0.26, 0.13)] {
                self.push(Syllable {
                    from: from * pitch,
                    to: from * pitch * 0.985,
                    seconds,
                    pause,
                    ..Syllable::default()
                });
            }
        }
    }

    /// One long call, a pause, and a trembling answer.
    fn owl(&mut self, random: &mut Random) {
        let pitch = random.between(0.94, 1.05);
        let mut call = |from: f32, to: f32, seconds: f32, pause: f32, trill: (f32, f32)| {
            self.push(Syllable {
                from: from * pitch,
                to: to * pitch,
                bend: 25.0,
                seconds,
                pause,
                trill,
            });
        };
        call(690.0, 640.0, 0.75, 0.0, (0.0, 0.0));
        call(660.0, 650.0, 0.12, 2.1, (0.0, 0.0));
        call(670.0, 600.0, 1.25, 0.28, (11.0, 16.0));
    }

    pub(super) fn is_over(&self) -> bool {
        self.at >= self.count
    }

    /// The next sample. `step` is the time since the last one.
    pub(super) fn next(&mut self, step: f32) -> f32 {
        let Some(syllable) = self.syllables[..self.count].get(self.at) else {
            return 0.0;
        };
        self.age += step;
        if self.age < 0.0 {
            return 0.0;
        }
        let share = self.age / syllable.seconds;
        if share >= 1.0 {
            self.at += 1;
            self.age = -self.syllables.get(self.at).map_or(0.0, |next| next.pause);
            self.phase = 0.0;
            return 0.0;
        }
        let (speed, depth) = syllable.trill;
        let pitch = syllable.from
            + (syllable.to - syllable.from) * share
            + syllable.bend * (share * PI).sin()
            + (self.age * speed * TAU).sin() * depth;
        self.phase = (self.phase + pitch * step).fract();
        let whistle = (self.phase * TAU).sin();
        // A trace of the octave makes it a throat and not a machine.
        let voice = whistle + (self.phase * 2.0 * TAU).sin() * 0.09;
        // Quick to start, slower to end, never a click.
        let swell = (share.powf(0.7) * PI).sin();
        voice * swell.max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Species; 7] = [
        Species::GreatTit,
        Species::WillowWarbler,
        Species::Blackbird,
        Species::Robin,
        Species::Chiffchaff,
        Species::Cuckoo,
        Species::Owl,
    ];
    const STEP: f32 = 1.0 / 48_000.0;

    fn sing(species: Species, seed: u32) -> Vec<f32> {
        let mut song = Song::new(species, &mut Random::new(seed));
        let mut samples = Vec::new();
        while !song.is_over() {
            samples.push(song.next(STEP));
            assert!(samples.len() < 48_000 * 8, "{species:?} never ends");
        }
        samples
    }

    #[test]
    fn songs_are_short_and_soft_at_the_edges() {
        for species in ALL {
            for seed in 1..6 {
                let samples = sing(species, seed);
                assert!(samples.len() > 24_000, "{species:?}");
                let loudest = samples.iter().fold(0.0_f32, |most, s| most.max(s.abs()));
                assert!((0.8..1.2).contains(&loudest), "{species:?} {loudest}");
                // 7 kHz moves by at most one per sample. A click would be more.
                assert!(
                    samples
                        .windows(2)
                        .all(|pair| (pair[0] - pair[1]).abs() < 1.15)
                );
            }
        }
    }

    #[test]
    fn no_bird_sings_a_phrase_twice() {
        for species in ALL {
            assert_ne!(sing(species, 1), sing(species, 2), "{species:?}");
        }
    }
}
