use super::{Mix, add};
use crate::sound::{
    Ambience,
    dsp::{Filter, Pink, Wander},
};

/// Wind that comes and goes: a deep breath, a howl when it is strong, and leaves.
pub(in crate::sound) struct Wind {
    sides: [Side; 2],
    gust: Wander,
}

/// One ear hears a gust a little differently from the other.
struct Side {
    noise: Pink,
    breath: Filter,
    howl: Filter,
    leaves: Filter,
    pitch: Wander,
    flutter: Wander,
}

impl Side {
    fn new() -> Self {
        Self {
            noise: Pink::default(),
            breath: Filter::default(),
            howl: Filter::default(),
            leaves: Filter::default(),
            pitch: Wander::new(),
            flutter: Wander::new(),
        }
    }
}

impl Wind {
    pub(in crate::sound) fn new() -> Self {
        Self {
            sides: [Side::new(), Side::new()],
            gust: Wander::new(),
        }
    }

    pub(in crate::sound) fn add_to(&mut self, mix: &mut Mix, air: &Ambience) {
        let seconds = mix.block_seconds();
        let gust = self.gust.next(mix.random, 0.22 + air.gusts * 0.3, seconds);
        let swing = 0.35 + air.gusts * 0.5;
        let force = air.wind * (1.0 - swing + swing * 1.8 * gust * gust);
        // Even calm air is not quite silent.
        let breath = 0.05 + force * 0.95;
        for (index, side) in self.sides.iter_mut().enumerate() {
            let pitch = side.pitch.next(mix.random, 0.5, seconds);
            let flutter = side.flutter.next(mix.random, 7.0, seconds);
            side.breath.tune(190.0 + force * 560.0, 0.6, mix.rate);
            side.howl
                .tune(320.0 + force * 520.0 + pitch * 140.0, 9.0, mix.rate);
            side.leaves.tune(3800.0, 0.5, mix.rate);
            let howl = force * force * 1.5;
            let leaves = force.powf(1.5) * (0.25 + flutter * 0.75) * 0.22;
            for sample in &mut *mix.near {
                let noise = side.noise.next(mix.random);
                let rustle = side.leaves.next(mix.random.signed()).band;
                let deep = side.breath.next(noise).low * breath * 0.75;
                sample[index] += deep + side.howl.next(noise).band * howl + rustle * leaves;
            }
        }
        for (far, near) in mix.far.iter_mut().zip(mix.near.iter()) {
            add(far, *near, 0.02);
        }
    }
}
