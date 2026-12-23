use std::f32::consts::{PI, TAU};

use super::{Mix, add};
use crate::sound::{
    Ambience,
    dsp::{Filter, pan},
};

/// Pulses in one chirp, and the seconds from one to the next.
const PULSES: f32 = 3.0;
const PULSE: f32 = 0.031;

/// Some crickets in the grass, over a shimmer of many far away.
pub(in crate::sound) struct Crickets {
    crickets: [Cricket; 3],
    shimmer: [Filter; 2],
}

struct Cricket {
    phase: f32,
    /// In hertz.
    pitch: f32,
    /// Seconds since the last chirp began.
    age: f32,
    /// Slower or faster than the others.
    pace: f32,
    level: f32,
    position: f32,
}

impl Crickets {
    pub(in crate::sound) fn new() -> Self {
        let cricket = |pitch, pace, level, position| Cricket {
            phase: 0.0,
            pitch,
            age: pace,
            pace,
            level,
            position,
        };
        Self {
            crickets: [
                cricket(4350.0, 1.0, 1.0, -0.55),
                cricket(4710.0, 0.87, 0.55, 0.7),
                cricket(4120.0, 1.13, 0.32, 0.15),
            ],
            shimmer: Default::default(),
        }
    }

    pub(in crate::sound) fn add_to(&mut self, mix: &mut Mix, air: &Ambience) {
        if air.crickets < 0.001 {
            return;
        }
        let chirps = chirps_per_second(air.temperature_c);
        let step = mix.step();
        for cricket in &mut self.crickets {
            let sides = pan(cricket.position);
            for index in 0..mix.near.len() {
                cricket.age += step;
                if cricket.age * chirps * cricket.pace > 1.0 {
                    cricket.age = 0.0;
                }
                cricket.phase = (cricket.phase + cricket.pitch * step).fract();
                let value = (cricket.phase * TAU).sin() * pulse(cricket.age) * cricket.level;
                add(&mut mix.near[index], sides, value * air.crickets * 0.075);
                add(&mut mix.far[index], sides, value * air.crickets * 0.014);
            }
        }
        for (side, filter) in self.shimmer.iter_mut().enumerate() {
            filter.tune(4500.0, 14.0, mix.rate);
            for sample in &mut *mix.near {
                sample[side] += filter.next(mix.random.signed()).band * air.crickets * 0.065;
            }
        }
    }
}

/// How often crickets chirp at a temperature. The law of Dolbear, from 1897.
fn chirps_per_second(temperature_c: f32) -> f32 {
    let fahrenheit = temperature_c * 1.8 + 32.0;
    ((40.0 + 4.0 * (fahrenheit - 50.0)) / 60.0).clamp(0.4, 3.6)
}

/// How loud a chirp is some seconds after it began.
fn pulse(age: f32) -> f32 {
    if age > PULSE * PULSES {
        return 0.0;
    }
    (age / PULSE * PI).sin().abs().powf(1.4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_crickets_chirp_faster() {
        // Dolbear counted 112 chirps per minute at 68 degrees Fahrenheit.
        assert!((chirps_per_second(20.0) * 60.0 - 112.0).abs() < 0.5);
        assert!(chirps_per_second(12.0) < chirps_per_second(25.0));
        assert!(chirps_per_second(-20.0) > 0.0);
    }

    #[test]
    fn a_chirp_has_three_pulses_and_a_pause() {
        let loud = |age: f32| pulse(age * PULSE) > 0.9;
        assert!(loud(0.5) && loud(1.5) && loud(2.5) && !loud(1.0));
        assert!(pulse(0.2) <= 0.0);
    }
}
