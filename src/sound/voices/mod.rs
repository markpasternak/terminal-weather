//! The things that make a sound.

mod birds;
mod crickets;
mod rain;
mod song;
mod thunder;
mod water;
mod wind;

pub(super) use birds::Birds;
pub(super) use crickets::Crickets;
pub(super) use rain::Rain;
pub(super) use thunder::Thunder;
pub(super) use water::Water;
pub(super) use wind::Wind;

use super::dsp::Random;

/// Samples between two looks at the weather.
pub(super) const BLOCK: usize = 64;

/// A little sound, for the left and the right ear.
pub(super) type Block = [[f32; 2]; BLOCK];

/// Where voices add what they have to say.
pub(super) struct Mix<'a> {
    /// Sounds close by.
    pub near: &'a mut Block,
    /// Sounds that echo from the mountains.
    pub far: &'a mut Block,
    pub random: &'a mut Random,
    /// Samples per second.
    pub rate: f32,
}

impl Mix<'_> {
    /// Seconds per sample.
    fn step(&self) -> f32 {
        1.0 / self.rate
    }

    /// Seconds per block.
    fn block_seconds(&self) -> f32 {
        BLOCK as f32 / self.rate
    }
}

fn add(sample: &mut [f32; 2], sides: [f32; 2], level: f32) {
    sample[0] += sides[0] * level;
    sample[1] += sides[1] * level;
}
