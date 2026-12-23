use super::{Mix, add};
use crate::sound::{
    Ambience,
    dsp::{Drop, Filter, Pings, Pink, Wander},
};

/// Rain on leaves and on the lake: a soft hiss, single drops close by, and
/// bubbles where drops hit the water.
pub(in crate::sound) struct Rain {
    hiss: [Pink; 2],
    treble: [Filter; 2],
    bass: [Filter; 2],
    swell: Wander,
    drops: Pings,
    bubbles: Pings,
}

impl Rain {
    pub(in crate::sound) fn new(rate: f32) -> Self {
        Self {
            hiss: Default::default(),
            treble: Default::default(),
            bass: Default::default(),
            swell: Wander::new(),
            drops: Pings::new(rate),
            bubbles: Pings::new(rate),
        }
    }

    pub(in crate::sound) fn add_to(&mut self, mix: &mut Mix, air: &Ambience) {
        if air.rain < 0.001 {
            return;
        }
        let swell = self.swell.next(mix.random, 0.25, mix.block_seconds());
        // Heavy rain is brighter and fuller.
        let hiss = air.rain.powf(0.8) * (0.8 + swell * 0.4);
        let roar = air.rain * air.rain * 0.9;
        for side in 0..2 {
            self.treble[side].tune(5200.0 + air.rain * 6000.0, 0.55, mix.rate);
            self.bass[side].tune(900.0, 0.55, mix.rate);
        }
        let step = mix.step();
        for index in 0..mix.near.len() {
            self.fall(mix, air.rain, step);
            let sides = std::array::from_fn(|side| {
                let noise = self.hiss[side].next(mix.random) + mix.random.signed() * 0.1;
                let split = self.bass[side].next(noise);
                let bright = self.treble[side].next(split.high).low;
                bright * hiss * 0.62 + split.low * roar * 0.24
            });
            add(&mut mix.near[index], sides, 1.0);
            add(&mut mix.near[index], self.drops.next(), 1.1);
            let bubbles = self.bubbles.next();
            add(&mut mix.near[index], bubbles, 0.75);
            add(&mut mix.far[index], bubbles, 0.1);
        }
    }

    /// Lets single drops fall now and then.
    fn fall(&mut self, mix: &mut Mix, rain: f32, seconds: f32) {
        let random = &mut *mix.random;
        if random.happens(14.0 + rain * 240.0, seconds) {
            // Most drops are far away and faint.
            let closeness = random.unit().powi(4);
            self.drops.add(&Drop {
                pitch: 1300.0 * 4.0_f32.powf(random.unit()),
                rise: 0.8,
                seconds: random.between(0.006, 0.02),
                level: 0.03 + closeness * 0.28,
                position: random.signed(),
            });
        }
        if random.happens(1.5 + rain * 9.0, seconds) {
            let size = random.unit();
            self.bubbles.add(&Drop {
                pitch: 1500.0 - size * 1050.0,
                rise: random.between(1.3, 2.1),
                seconds: 0.03 + size * 0.07,
                level: 0.03 + random.unit().powi(3) * 0.16,
                position: random.signed(),
            });
        }
    }
}
