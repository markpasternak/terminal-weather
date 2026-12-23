use super::{Mix, add};
use crate::sound::{
    Ambience,
    dsp::{Drop, Filter, Pings, Pink, Random, Wander, pan},
};

/// Small waves that reach the shore of the lake.
pub(in crate::sound) struct Water {
    waves: [Wave; 3],
    wait: f32,
    bubbles: Pings,
}

#[derive(Default)]
struct Wave {
    noise: Pink,
    filter: Filter,
    ripple: Wander,
    /// Seconds since the wave came, and how long it takes.
    age: f32,
    length: f32,
    level: f32,
    position: f32,
}

impl Wave {
    /// A wave rises quickly and runs out slowly.
    fn height(&self) -> f32 {
        const CREST: f32 = 0.3;
        let share = (self.age / self.length).min(1.0);
        let height = if share < CREST {
            share / CREST
        } else {
            1.0 - (share - CREST) / (1.0 - CREST)
        };
        height * height * (3.0 - 2.0 * height)
    }

    fn is_over(&self) -> bool {
        self.age >= self.length
    }

    fn roll(&mut self, random: &mut Random) {
        self.age = 0.0;
        self.length = random.between(1.3, 2.9);
        self.level = random.between(0.45, 1.0);
        self.position = random.signed() * 0.8;
    }
}

/// Air that a wave of some height caught.
fn bubble(random: &mut Random, height: f32, position: f32) -> Drop {
    Drop {
        pitch: random.between(260.0, 800.0),
        rise: random.between(1.2, 1.8),
        seconds: random.between(0.05, 0.12),
        level: height * random.between(0.04, 0.2),
        position: position + random.signed() * 0.2,
    }
}

impl Water {
    pub(in crate::sound) fn new(rate: f32) -> Self {
        Self {
            waves: Default::default(),
            wait: 0.0,
            bubbles: Pings::new(rate),
        }
    }

    pub(in crate::sound) fn add_to(&mut self, mix: &mut Mix, air: &Ambience) {
        if air.water < 0.001 {
            return;
        }
        let seconds = mix.block_seconds();
        self.send_waves(mix, air, seconds);
        for wave in self.waves.iter_mut().filter(|wave| !wave.is_over()) {
            let height = wave.height();
            // Pebbles break the water into many small sounds.
            let ripple = wave.ripple.next(mix.random, 11.0, seconds);
            let level = height * wave.level * air.water * (0.45 + ripple * 0.75);
            wave.filter.tune(280.0 + height * 620.0, 0.8, mix.rate);
            wave.age += seconds;
            let sides = pan(wave.position);
            for sample in &mut *mix.near {
                let noise = wave.noise.next(mix.random);
                add(sample, sides, wave.filter.next(noise).band * level * 0.6);
            }
            if mix.random.happens(level * 16.0, seconds) {
                let bubble = bubble(mix.random, level, wave.position);
                self.bubbles.add(&bubble);
            }
        }
        for (near, far) in mix.near.iter_mut().zip(mix.far.iter_mut()) {
            let bubbles = self.bubbles.next();
            add(near, bubbles, 0.7);
            add(far, bubbles, 0.08);
        }
    }

    /// Starts a new wave now and then.
    fn send_waves(&mut self, mix: &mut Mix, air: &Ambience, seconds: f32) {
        self.wait -= seconds;
        if self.wait <= 0.0
            && let Some(wave) = self.waves.iter_mut().find(|wave| wave.is_over())
        {
            wave.roll(mix.random);
            // Wind brings more waves.
            self.wait = mix.random.between(1.6, 5.4) / (0.6 + air.water);
        }
    }
}
