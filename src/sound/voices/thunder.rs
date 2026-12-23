use super::{Mix, add};
use crate::sound::{
    Ambience,
    dsp::{Filter, Random, Wander, pan},
};

/// Thunder that can roll at the same time.
const AT_ONCE: usize = 3;

/// Thunder after lightning, and far away in between.
pub(in crate::sound) struct Thunder {
    rolls: [Roll; AT_ONCE],
    wait: f32,
}

struct Roll {
    /// Seconds since the first sound. Negative while the sound is on its way.
    age: f32,
    /// From 0, far away, to 1, right here.
    closeness: f32,
    position: f32,
    bass: [Filter; 2],
    crack: Filter,
    rumble: Wander,
}

/// After this time nothing of a roll is left.
const LENGTH: f32 = 11.0;

impl Roll {
    fn new() -> Self {
        Self {
            age: LENGTH,
            closeness: 0.0,
            position: 0.0,
            bass: Default::default(),
            crack: Filter::default(),
            rumble: Wander::new(),
        }
    }

    fn start(&mut self, delay: f32, closeness: f32, random: &mut Random) {
        self.age = -delay;
        self.closeness = closeness;
        self.position = random.signed() * 0.6;
    }

    fn add_to(&mut self, mix: &mut Mix) {
        let seconds = mix.block_seconds();
        self.age += seconds;
        if self.age < 0.0 {
            return;
        }
        let rumble = self.rumble.next(mix.random, 3.2, seconds);
        let near = self.closeness;
        // Air swallows the treble, more of it with every kilometre and second.
        let cutoff = 65.0 + (90.0 + near * 520.0) * (-self.age * 0.55).exp();
        self.bass
            .iter_mut()
            .for_each(|filter| filter.tune(cutoff, 0.75, mix.rate));
        self.crack.tune(1300.0, 0.6, mix.rate);

        let rises = (self.age / (0.03 + (1.0 - near) * 0.9)).min(1.0);
        let fades = (-self.age / (2.6 + near * 0.8)).exp() * (1.0 - self.age / LENGTH).max(0.0);
        let body = rises * fades * (0.2 + rumble * rumble * 1.6) * (0.35 + near * 0.65);
        // Narrow bands of noise are quiet, so they need more.
        let body = body * (900.0 / cutoff).sqrt() * 2.6;
        let snap =
            near * near * ((-self.age * 14.0).exp() + (-self.age * 3.4).exp() * rumble * 0.4);
        let sides = pan(self.position);
        for index in 0..mix.near.len() {
            let noise = mix.random.signed();
            let once = self.bass[0].next(noise).low;
            let deep = self.bass[1].next(once).low * body;
            let sharp = self.crack.next(noise).high * snap * 0.28;
            add(&mut mix.near[index], sides, deep + sharp);
            add(&mut mix.far[index], sides, deep * 0.3 + sharp * 0.35);
        }
    }
}

impl Thunder {
    pub(in crate::sound) fn new() -> Self {
        Self {
            rolls: [Roll::new(), Roll::new(), Roll::new()],
            wait: 6.0,
        }
    }

    /// Lets thunder follow a flash after `delay` seconds.
    pub(in crate::sound) fn strike(&mut self, delay: f32, closeness: f32, random: &mut Random) {
        // The oldest one makes room when all are busy.
        let oldest = self.rolls.iter_mut().max_by(|a, b| a.age.total_cmp(&b.age));
        if let Some(roll) = oldest {
            roll.start(delay, closeness, random);
        }
        self.wait = self.wait.max(12.0);
    }

    pub(in crate::sound) fn add_to(&mut self, mix: &mut Mix, air: &Ambience) {
        self.wait -= mix.block_seconds();
        if air.storm > 0.5 && self.wait <= 0.0 {
            let closeness = mix.random.between(0.05, 0.3);
            self.strike(0.0, closeness, mix.random);
            self.wait = mix.random.between(14.0, 32.0);
        }
        for roll in self.rolls.iter_mut().filter(|roll| roll.age < LENGTH) {
            roll.add_to(mix);
        }
    }
}
