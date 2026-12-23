//! Mixes all voices into one stream of samples.

use std::sync::mpsc::Receiver;

use super::{
    Ambience,
    dsp::{Echo, Filter, Pink, Random},
    voices::{BLOCK, Birds, Block, Crickets, Mix, Rain, Thunder, Water, Wind},
};

/// Seconds in which most of a change of the weather is heard.
const GLIDE: f32 = 1.4;

/// The same when it gets quieter because somebody turned it down.
const FADE_OUT: f32 = 0.3;

/// Below this volume nobody hears anything.
const SILENT: f32 = 0.0005;

/// Below this many hertz sound is only a strain on loudspeakers.
const FLOOR: f32 = 45.0;

/// News for the synthesizer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cue {
    /// What there is to hear from now on. The change is gradual.
    Air(Ambience),
    /// Lightning struck. The thunder needs `delay` seconds.
    Strike { delay: f32, closeness: f32 },
}

/// Makes the sound of the weather, sample by sample.
pub struct Synth {
    cues: Receiver<Cue>,
    rate: f32,
    random: Random,
    air: Ambience,
    target: Ambience,
    rain: Rain,
    wind: Wind,
    water: Water,
    birds: Birds,
    crickets: Crickets,
    thunder: Thunder,
    bed: [Pink; 2],
    depth: [f32; 2],
    echo: Echo,
    floor: [Filter; 2],
    block: Block,
    used: usize,
}

impl Synth {
    /// `rate` is in samples per second.
    #[must_use]
    pub fn new(rate: f32, seed: u32, cues: Receiver<Cue>) -> Self {
        Self {
            cues,
            rate,
            random: Random::new(seed),
            air: Ambience::default(),
            target: Ambience::default(),
            rain: Rain::new(rate),
            wind: Wind::new(),
            water: Water::new(rate),
            birds: Birds::new(),
            crickets: Crickets::new(),
            thunder: Thunder::new(),
            bed: Default::default(),
            depth: [0.0; 2],
            echo: Echo::new(rate),
            floor: std::array::from_fn(|_| {
                let mut filter = Filter::default();
                filter.tune(FLOOR, 0.7, rate);
                filter
            }),
            block: [[0.0; 2]; BLOCK],
            used: BLOCK,
        }
    }

    /// The next sample for the left and the right ear, each from -1 to 1.
    pub fn next_frame(&mut self) -> [f32; 2] {
        if self.used == BLOCK {
            self.block = self.render_block();
            self.used = 0;
        }
        let frame = self.block[self.used];
        self.used += 1;
        frame
    }

    fn render_block(&mut self) -> Block {
        self.listen();
        let seconds = BLOCK as f32 / self.rate;
        self.air.glide(&self.target, 1.0 - (-seconds / GLIDE).exp());
        if self.target.volume < self.air.volume {
            // Who turns it down wants it now.
            let share = 1.0 - (-seconds / FADE_OUT).exp();
            self.air.volume += (self.target.volume - self.air.volume) * share;
        }
        let mut near: Block = [[0.0; 2]; BLOCK];
        if self.air.volume < SILENT {
            return near;
        }
        let mut far: Block = [[0.0; 2]; BLOCK];
        let mut mix = Mix {
            near: &mut near,
            far: &mut far,
            random: &mut self.random,
            rate: self.rate,
        };
        self.wind.add_to(&mut mix, &self.air);
        self.water.add_to(&mut mix, &self.air);
        self.rain.add_to(&mut mix, &self.air);
        self.birds.add_to(&mut mix, &self.air);
        self.crickets.add_to(&mut mix, &self.air);
        self.thunder.add_to(&mut mix, &self.air);
        self.add_noise(&mut near);
        for (sample, far) in near.iter_mut().zip(far) {
            let echo = self.echo.next(far);
            for side in 0..2 {
                let sum = self.floor[side].next(sample[side] + echo[side]).high;
                // Loud moments bend instead of breaking.
                sample[side] = (sum * self.air.volume).tanh();
            }
        }
        near
    }

    fn listen(&mut self) {
        while let Ok(cue) = self.cues.try_recv() {
            match cue {
                Cue::Air(air) => self.target = air,
                Cue::Strike { delay, closeness } => {
                    self.thunder.strike(delay, closeness, &mut self.random);
                }
            }
        }
    }

    /// Soft, even noise with most of its strength in the bass.
    fn add_noise(&mut self, block: &mut Block) {
        if self.air.noise < 0.001 {
            return;
        }
        for sample in block {
            for (side, value) in sample.iter_mut().enumerate() {
                let pink = self.bed[side].next(&mut self.random);
                self.depth[side] += (pink - self.depth[side]) * 0.06;
                *value += (self.depth[side] * 0.5 + pink * 0.1) * self.air.noise;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Sender, channel};

    const RATE: f32 = 16_000.0;

    fn synth() -> (Synth, Sender<Cue>) {
        let (sender, cues) = channel();
        (Synth::new(RATE, 7, cues), sender)
    }

    fn quiet() -> Ambience {
        Ambience {
            volume: 1.0,
            temperature_c: 20.0,
            ..Ambience::default()
        }
    }

    /// The mean loudness of some seconds, and the loudest sample.
    fn listen(synth: &mut Synth, seconds: u16) -> (f32, f32) {
        let count = f32::from(seconds) * RATE;
        let (mut sum, mut peak, mut heard) = (0.0, 0.0_f32, 0.0);
        while heard < count {
            for side in synth.next_frame() {
                assert!(side.is_finite() && side.abs() <= 1.0);
                sum += side * side / 2.0;
                peak = peak.max(side.abs());
            }
            heard += 1.0;
        }
        ((sum / count).sqrt(), peak)
    }

    /// How loud a weather is once it has faded in.
    fn loudness(air: Ambience, seconds: u16) -> f32 {
        let (mut synth, sender) = synth();
        sender.send(Cue::Air(air)).expect("send");
        listen(&mut synth, 6);
        listen(&mut synth, seconds).0
    }

    #[test]
    fn nothing_sounds_before_the_first_cue_and_after_the_volume_is_zero() {
        let (mut synth, sender) = synth();
        assert!(listen(&mut synth, 1).1 <= 0.0);
        let rain = Ambience {
            rain: 1.0,
            ..quiet()
        };
        sender.send(Cue::Air(rain)).expect("send");
        assert!(listen(&mut synth, 6).0 > 0.01);
        let off = Ambience {
            volume: 0.0,
            ..rain
        };
        sender.send(Cue::Air(off)).expect("send");
        listen(&mut synth, 14);
        assert!(listen(&mut synth, 1).1 <= 0.0);
    }

    #[test]
    fn every_voice_adds_something() {
        let base = loudness(quiet(), 4);
        let voices = [
            Ambience {
                rain: 0.5,
                ..quiet()
            },
            Ambience {
                wind: 0.7,
                ..quiet()
            },
            Ambience {
                water: 1.0,
                ..quiet()
            },
            Ambience {
                crickets: 1.0,
                ..quiet()
            },
            Ambience {
                noise: 1.0,
                ..quiet()
            },
            Ambience {
                birds: 1.0,
                ..quiet()
            },
        ];
        for air in voices {
            assert!(loudness(air, 8) > base * 1.3, "{air:?}");
        }
    }

    #[test]
    fn heavy_rain_is_louder_than_drizzle() {
        let at = |rain| loudness(Ambience { rain, ..quiet() }, 4);
        assert!(at(0.9) > at(0.2) * 1.8);
    }

    #[test]
    fn thunder_follows_the_flash() {
        let (mut synth, sender) = synth();
        sender.send(Cue::Air(quiet())).expect("send");
        let before = listen(&mut synth, 4).0;
        sender
            .send(Cue::Strike {
                delay: 2.0,
                closeness: 0.9,
            })
            .expect("send");
        let waiting = listen(&mut synth, 1).0;
        assert!(waiting < before * 2.0 + 0.002, "{before} {waiting}");
        listen(&mut synth, 1);
        assert!(listen(&mut synth, 2).0 > waiting * 5.0);
    }
}
