use super::{
    Mix, add,
    song::{Song, Species},
};
use crate::sound::{
    Ambience,
    dsp::{Random, pan},
};

/// The birds around the lake, and an owl at night.
pub(in crate::sound) struct Birds {
    birds: [Bird; 6],
    owl: Bird,
}

struct Bird {
    species: Species,
    song: Song,
    /// Seconds until the next phrase.
    wait: f32,
    /// Mean seconds between two phrases when it likes to sing.
    rests: f32,
    position: f32,
    level: f32,
    /// How much of it comes as an echo.
    distance: f32,
}

impl Bird {
    fn new(species: Species, rests: f32, position: f32, distance: f32) -> Self {
        Self {
            species,
            song: Song::default(),
            // Nobody starts to sing at once.
            wait: rests * (0.4 + position.abs()),
            rests,
            position,
            level: 0.18 * (1.0 - distance * 0.6),
            distance,
        }
    }

    /// `mood` goes from 0, silent, to 1.
    fn add_to(&mut self, mix: &mut Mix, mood: f32) {
        if self.song.is_over() {
            self.wait -= mix.block_seconds() * mood;
            if self.wait > 0.0 || mood < 0.02 {
                return;
            }
            self.start(mix.random);
        }
        let sides = pan(self.position);
        let step = mix.step();
        let level = self.level * (0.5 + mood * 0.5);
        for (near, far) in mix.near.iter_mut().zip(mix.far.iter_mut()) {
            let sample = self.song.next(step) * level;
            add(near, sides, sample * (1.0 - self.distance * 0.7));
            add(far, sides, sample * (0.12 + self.distance * 0.45));
        }
    }

    fn start(&mut self, random: &mut Random) {
        self.song = Song::new(self.species, random);
        self.wait = self.rests * random.between(0.4, 1.7);
        // Now and then it sits on another branch.
        self.position = (self.position + random.signed() * 0.12).clamp(-0.95, 0.95);
    }
}

impl Birds {
    pub(in crate::sound) fn new() -> Self {
        Self {
            birds: [
                Bird::new(Species::Blackbird, 6.5, -0.45, 0.35),
                Bird::new(Species::GreatTit, 7.5, 0.6, 0.2),
                Bird::new(Species::WillowWarbler, 9.0, 0.2, 0.45),
                Bird::new(Species::Robin, 8.0, -0.8, 0.5),
                Bird::new(Species::Chiffchaff, 13.0, 0.85, 0.65),
                Bird::new(Species::Cuckoo, 38.0, -0.25, 0.95),
            ],
            owl: Bird::new(Species::Owl, 24.0, 0.5, 0.9),
        }
    }

    pub(in crate::sound) fn add_to(&mut self, mix: &mut Mix, air: &Ambience) {
        for bird in &mut self.birds {
            let mood = match bird.species {
                // Cuckoos come with the spring and leave before the heat.
                Species::Cuckoo if !(9.0..24.0).contains(&air.temperature_c) => 0.0,
                // Robins sing in winter, most others wait for warmer days.
                Species::Robin | Species::GreatTit => air.birds,
                _ => air.birds * (air.temperature_c / 10.0).clamp(0.0, 1.0),
            };
            bird.add_to(mix, mood);
        }
        self.owl.add_to(mix, air.owl);
    }
}
