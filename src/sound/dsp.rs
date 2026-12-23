//! Building blocks for sounds: noise, filters, slow movements and an echo.

use std::f32::consts::{PI, TAU};

/// A small, fast random number generator. Good enough for noise.
#[derive(Debug, Clone)]
pub(super) struct Random(u32);

impl Random {
    pub(super) fn new(seed: u32) -> Self {
        // Zero would stay zero for ever.
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// From 0 to 1.
    pub(super) fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }

    /// From -1 to 1: white noise.
    pub(super) fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    pub(super) fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.unit()
    }

    /// Whether something happens in a moment of `seconds` that happens `rate` times
    /// per second.
    pub(super) fn happens(&mut self, rate: f32, seconds: f32) -> bool {
        self.unit() < rate * seconds
    }
}

/// Noise that is as strong in every octave, like most noise in nature.
#[derive(Debug, Clone, Default)]
pub(super) struct Pink([f32; 3]);

impl Pink {
    pub(super) fn next(&mut self, random: &mut Random) -> f32 {
        let white = random.signed();
        let [a, b, c] = &mut self.0;
        *a = 0.997_65 * *a + white * 0.099_046;
        *b = 0.963 * *b + white * 0.296_516_4;
        *c = 0.57 * *c + white * 1.052_691_3;
        (*a + *b + *c + white * 0.1848) * 0.22
    }
}

/// What a [`Filter`] makes of its input.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Bands {
    pub low: f32,
    pub band: f32,
    pub high: f32,
}

/// A filter whose frequency may change all the time.
#[derive(Debug, Clone, Default)]
pub(super) struct Filter {
    state: [f32; 2],
    gain: f32,
    damping: f32,
}

impl Filter {
    /// Sets the frequency in hertz. A high `resonance` lets it ring.
    pub(super) fn tune(&mut self, frequency: f32, resonance: f32, rate: f32) {
        self.gain = (PI * (frequency / rate).clamp(0.0001, 0.45)).tan();
        self.damping = 1.0 / resonance;
    }

    pub(super) fn next(&mut self, input: f32) -> Bands {
        let (gain, damping) = (self.gain, self.damping);
        let scale = 1.0 / (1.0 + gain * (gain + damping));
        let rest = input - self.state[1];
        let band = scale * (self.state[0] + gain * rest);
        let low = self.state[1] + gain * band;
        self.state = [2.0 * band - self.state[0], 2.0 * low - self.state[1]];
        Bands {
            low,
            band: band * damping,
            high: input - damping * band - low,
        }
    }
}

/// Moves softly from one random value to the next, all from 0 to 1.
#[derive(Debug, Clone)]
pub(super) struct Wander {
    from: f32,
    to: f32,
    progress: f32,
}

impl Wander {
    pub(super) fn new() -> Self {
        Self {
            from: 0.5,
            to: 0.5,
            progress: 1.0,
        }
    }

    /// Moves on by `seconds`. A new value comes `rate` times per second.
    pub(super) fn next(&mut self, random: &mut Random, rate: f32, seconds: f32) -> f32 {
        self.progress += rate * seconds;
        if self.progress >= 1.0 {
            self.progress = 0.0;
            self.from = self.to;
            self.to = random.unit();
        }
        let eased = (1.0 - (self.progress * PI).cos()) / 2.0;
        self.from + (self.to - self.from) * eased
    }
}

impl Default for Wander {
    fn default() -> Self {
        Self::new()
    }
}

/// How loud a mono sound is on each side, for a position from -1 to 1.
pub(super) fn pan(position: f32) -> [f32; 2] {
    let angle = (position.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    [angle.cos(), angle.sin()]
}

/// A short tone that fades away: a raindrop, or a bubble when the pitch rises.
#[derive(Debug, Clone, Copy, Default)]
struct Ping {
    phase: f32,
    step: f32,
    rise: f32,
    level: f32,
    fade: f32,
    sides: [f32; 2],
}

/// How a ping sounds.
pub(super) struct Drop {
    /// In hertz.
    pub pitch: f32,
    /// How many times higher the pitch is at the end.
    pub rise: f32,
    pub seconds: f32,
    pub level: f32,
    pub position: f32,
}

/// Many short tones at once. When all are taken, new ones replace old ones.
#[derive(Debug, Clone)]
pub(super) struct Pings {
    all: [Ping; 40],
    next: usize,
    rate: f32,
}

impl Pings {
    pub(super) fn new(rate: f32) -> Self {
        Self {
            all: [Ping::default(); 40],
            next: 0,
            rate,
        }
    }

    pub(super) fn add(&mut self, drop: &Drop) {
        let samples = drop.seconds * self.rate;
        self.all[self.next] = Ping {
            phase: 0.0,
            step: drop.pitch / self.rate,
            rise: drop.rise.powf(1.0 / samples),
            level: drop.level,
            // At the end a thousandth of the level is left.
            fade: 0.001_f32.powf(1.0 / samples),
            sides: pan(drop.position),
        };
        self.next = (self.next + 1) % self.all.len();
    }

    pub(super) fn next(&mut self) -> [f32; 2] {
        let mut sum = [0.0; 2];
        for ping in self.all.iter_mut().filter(|ping| ping.level > 0.0001) {
            let value = (ping.phase * TAU).sin() * ping.level;
            sum[0] += value * ping.sides[0];
            sum[1] += value * ping.sides[1];
            ping.phase = (ping.phase + ping.step).fract();
            ping.step *= ping.rise;
            ping.level *= ping.fade;
        }
        sum
    }
}

/// The echo of a wide valley: four delays that feed each other and lose their
/// treble on the way.
#[derive(Debug, Clone)]
pub(super) struct Echo {
    lines: [Vec<f32>; 4],
    at: [usize; 4],
    dull: [f32; 4],
}

impl Echo {
    pub(super) fn new(rate: f32) -> Self {
        // Delays without a common divisor, so that no pitch stands out.
        let lines = [0.0613, 0.0797, 0.0937, 0.1129].map(|seconds: f32| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let samples = (seconds * rate) as usize;
            vec![0.0; samples.max(1)]
        });
        Self {
            lines,
            at: [0; 4],
            dull: [0.0; 4],
        }
    }

    pub(super) fn next(&mut self, input: [f32; 2]) -> [f32; 2] {
        const KEPT: f32 = 0.78;
        const TREBLE: f32 = 0.42;
        let mut heard = [0.0; 4];
        for (index, value) in heard.iter_mut().enumerate() {
            let sample = self.lines[index][self.at[index]];
            self.dull[index] += (sample - self.dull[index]) * TREBLE;
            *value = self.dull[index];
        }
        let half = heard.iter().sum::<f32>() / 2.0;
        for (index, line) in self.lines.iter_mut().enumerate() {
            line[self.at[index]] = input[index % 2] + (half - heard[index]) * KEPT;
            self.at[index] = (self.at[index] + 1) % line.len();
        }
        [heard[0] + heard[2], heard[1] + heard[3]].map(|side| side * 0.6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// How loud a sound is on average.
    fn loudness(samples: impl Iterator<Item = f32>) -> f32 {
        let (sum, count) = samples.fold((0.0, 0.0), |(sum, count), sample| {
            (sum + sample * sample, count + 1.0)
        });
        f32::sqrt(sum / count)
    }

    /// How much of a tone passes through the three outputs of a filter.
    fn passes(tone: f32, cutoff: f32) -> [f32; 3] {
        let mut filter = Filter::default();
        filter.tune(cutoff, 0.7, RATE);
        let outputs: Vec<Bands> = (0..9600_u16)
            .map(|index| filter.next((f32::from(index) * tone / RATE * TAU).sin()))
            .skip(4800)
            .collect();
        [
            loudness(outputs.iter().map(|bands| bands.low)),
            loudness(outputs.iter().map(|bands| bands.band)),
            loudness(outputs.iter().map(|bands| bands.high)),
        ]
    }

    #[test]
    fn filters_separate_low_from_high() {
        let [low, _, high] = passes(100.0, 2000.0);
        assert!(low > 0.65 && high < 0.05, "{low} {high}");
        let [low, _, high] = passes(12_000.0, 2000.0);
        assert!(low < 0.05 && high > 0.6, "{low} {high}");
        let [_, band, _] = passes(2000.0, 2000.0);
        assert!((band - 0.707).abs() < 0.05, "{band}");
    }

    #[test]
    fn random_numbers_stay_in_range_and_differ() {
        let mut random = Random::new(0);
        let values: Vec<f32> = (0..1000).map(|_| random.signed()).collect();
        assert!(values.iter().all(|value| (-1.0..=1.0).contains(value)));
        let mean = values.iter().sum::<f32>() / 1000.0;
        assert!(mean.abs() < 0.1, "{mean}");
        assert!((loudness(values.into_iter()) - 0.577).abs() < 0.05);
    }

    #[test]
    fn wandering_has_no_jumps() {
        let (mut random, mut wander) = (Random::new(3), Wander::new());
        let mut last = wander.next(&mut random, 2.0, 0.0);
        for _ in 0..5000 {
            let value = wander.next(&mut random, 2.0, 0.001);
            assert!((value - last).abs() < 0.01 && (0.0..=1.0).contains(&value));
            last = value;
        }
    }

    #[test]
    fn pings_fade_and_stay_on_their_side() {
        let mut pings = Pings::new(RATE);
        pings.add(&Drop {
            pitch: 1000.0,
            rise: 1.5,
            seconds: 0.05,
            level: 1.0,
            position: -1.0,
        });
        let sound: Vec<[f32; 2]> = (0..4800).map(|_| pings.next()).collect();
        assert!(loudness(sound[..480].iter().map(|sides| sides[0])) > 0.2);
        assert!(sound.iter().all(|sides| sides[1].abs() < 0.001));
        assert!(sound[2600..].iter().all(|sides| sides[0].abs() < 0.001));
    }

    #[test]
    fn the_echo_comes_later_and_ends() {
        let mut echo = Echo::new(RATE);
        let first = echo.next([1.0, 1.0]);
        assert!(first[0].abs() < f32::EPSILON);
        let mut second = |count: usize| loudness((0..count).map(|_| echo.next([0.0; 2])[0]));
        let early = second(48_000 / 2);
        let _ = second(48_000 * 3);
        let late = second(48_000 / 2);
        assert!(early > 0.0005 && late < early / 50.0, "{early} {late}");
    }
}
