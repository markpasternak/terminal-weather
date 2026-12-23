//! What moves behind the glass of an instrument.

#![allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]

use std::f32::consts::TAU;

use crate::ui::pixel::{
    Rgb,
    noise::{fbm, hash, smoothstep, value},
};

/// Each face shows its own reading, so an instrument can be told apart and read
/// at a glance. All numbers run from 0 to 1 unless noted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Face {
    /// Heat that rises from below.
    Glow(Rgb),
    /// Air that streams past. The direction is where it blows to, in radians
    /// clockwise from north.
    Stream { towards: f32, speed: f32 },
    /// Water up to a level.
    Water(f32),
    /// Lines of equal pressure that drift up or down with the trend, from -1 to
    /// 1.
    Isobars(f32),
    /// Beams around a sun.
    Rays(f32),
    /// Rain or snow of some strength.
    Falling { strength: f32, snow: bool },
    /// Hills that fade with distance.
    Hills(f32),
    /// Dust in the air.
    Dust(f32),
}

impl Face {
    /// Colour and opacity at a spot on the face. `u` and `v` run from -1 to 1
    /// across it.
    pub(super) fn paint(self, u: f32, v: f32, seconds: f32) -> (Rgb, f32) {
        match self {
            Self::Glow(color) => (color, glow(u, v, seconds)),
            Self::Stream { towards, speed } => {
                (Rgb::hex(0x009f_e8d2), stream(u, v, towards, speed, seconds))
            }
            Self::Water(level) => water(u, v, level, seconds),
            Self::Isobars(trend) => (Rgb::hex(0x00ff_cf8a), isobars(u, v, trend, seconds)),
            Self::Rays(strength) => (Rgb::hex(0x00ff_c45c), rays(u, v, strength, seconds)),
            Self::Falling { strength, snow } => falling(u, v, strength, snow, seconds),
            Self::Hills(clearness) => hills(u, v, clearness),
            Self::Dust(amount) => (Rgb::hex(0x00d8_c49a), dust(u, v, amount, seconds)),
        }
    }
}

fn glow(u: f32, v: f32, seconds: f32) -> f32 {
    let shimmer = fbm(u * 2.2, v * 1.6 + seconds * 0.35, 41, 2);
    let from_below = (-(u.powi(2) * 0.8 + (v - 1.1).powi(2)).sqrt() * 1.5).exp();
    (from_below * (0.55 + shimmer * 0.9)).clamp(0.0, 0.85)
}

fn stream(u: f32, v: f32, towards: f32, speed: f32, seconds: f32) -> f32 {
    let (across, up) = towards.sin_cos();
    let along = u * across - v * up;
    let beside = u * up + v * across;
    let drift = seconds * (0.35 + speed * 3.2);
    let streak = value(along * 1.3 - drift, beside * 6.5, 97);
    smoothstep(0.62 - speed * 0.18, 0.95, streak) * (0.30 + speed * 0.45)
}

fn water(u: f32, v: f32, level: f32, seconds: f32) -> (Rgb, f32) {
    let wave = (u * 4.2 + seconds * 1.1).sin() * 0.05 + (u * 7.3 - seconds * 1.7).sin() * 0.025;
    let depth = v - (1.0 - level * 2.0) - wave;
    let foam = (-depth.abs() * 9.0).exp();
    let color = Rgb::hex(0x004f_a8ec)
        .mix(Rgb::hex(0x0012_4a92), depth.clamp(0.0, 1.0))
        .mix(Rgb::hex(0x00d6_f0ff), foam * 0.55);
    (color, smoothstep(-0.06, 0.06, depth) * 0.72)
}

fn isobars(u: f32, v: f32, trend: f32, seconds: f32) -> f32 {
    let bend = (u * 2.6 + 0.7).sin() * 0.22;
    let phase = ((v + bend) * 2.4 + trend * seconds * 0.45).rem_euclid(1.0);
    smoothstep(0.26, 0.04, (phase - 0.5).abs()) * 0.30
}

fn rays(u: f32, v: f32, strength: f32, seconds: f32) -> f32 {
    let distance = u.hypot(v);
    let turn = v.atan2(u) / TAU * 12.0 + seconds * 0.12;
    let beam = smoothstep(0.30, 0.5, (turn.rem_euclid(1.0) - 0.5).abs());
    let core = (-distance * 2.4).exp() * 0.9;
    ((core + beam * (1.0 - distance).max(0.0) * 0.55) * (0.12 + strength * 0.88)).min(0.85)
}

fn falling(u: f32, v: f32, strength: f32, snow: bool, seconds: f32) -> (Rgb, f32) {
    let (lanes, speed, length) = if snow {
        (7.0, 0.35, 0.13)
    } else {
        (9.0, 1.5, 0.30)
    };
    let color = if snow {
        Rgb::hex(0x00ee_f4ff)
    } else {
        Rgb::hex(0x0072_bdf8)
    };
    let slant = if snow {
        (v * 3.0 + seconds * 0.8).sin() * 0.08
    } else {
        v * 0.18
    };
    let lane = ((u + slant) * lanes).floor() as i32;
    let start = hash(lane, 1, 611);
    let round = v * 0.8 - seconds * (speed + start * 0.3 * speed) + start * 7.0;
    let falls = hash(lane, round.floor() as i32, 612) < strength;
    let inside = round.rem_euclid(1.0) < length;
    (color, if falls && inside { 0.75 } else { 0.0 })
}

fn hills(u: f32, v: f32, clearness: f32) -> (Rgb, f32) {
    let haze = Rgb::hex(0x0086_98b0);
    let near = Rgb::hex(0x0018_3a3a);
    let mut color = haze.mix(Rgb::hex(0x0039_6ca8), clearness * smoothstep(0.2, -1.0, v));
    for layer in 0..3 {
        let nearness = layer as f32 / 2.0;
        let top = -0.12 + nearness * 0.62 - fbm(u * (1.6 + nearness), 5.0, 300 + layer, 3) * 0.75;
        // In poor sight only the nearest hill is more than a shadow.
        let shows = smoothstep(1.0 - nearness, 1.35 - nearness, clearness + 0.32);
        let hill = haze.mix(near, (0.45 + nearness * 0.55) * shows);
        color = color.mix(hill, smoothstep(top - 0.05, top + 0.05, v));
    }
    (color, 0.62)
}

fn dust(u: f32, v: f32, amount: f32, seconds: f32) -> f32 {
    const CELLS: f32 = 5.0;
    let (x, y) = (u * CELLS + seconds * 0.22, v * CELLS);
    let (column, row) = (x.floor() as i32, y.floor() as i32);
    if hash(column, row, 733) > 0.10 + amount * 0.75 {
        return 0.0;
    }
    let bob = (seconds * 0.6 + hash(column, row, 734) * TAU).sin() * 0.2;
    let center = 0.5 + (hash(column, row, 735) - 0.5) * 0.4;
    let distance = (x.fract().rem_euclid(1.0) - center).hypot(y.rem_euclid(1.0) - center - bob);
    smoothstep(0.42, 0.16, distance) * 0.55
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mean opacity over the whole face.
    fn weight(face: Face) -> f32 {
        let mut sum = 0.0;
        for step in 0..400_u16 {
            let u = f32::from(step % 20) / 10.0 - 0.95;
            let v = f32::from(step / 20) / 10.0 - 0.95;
            let (color, opacity) = face.paint(u, v, 3.0);
            assert!((0.0..=1.0).contains(&opacity), "{face:?} {opacity}");
            assert!(color.luma().is_finite());
            sum += opacity;
        }
        sum / 400.0
    }

    #[test]
    fn stronger_readings_show_more() {
        let rain = |strength| {
            weight(Face::Falling {
                strength,
                snow: false,
            })
        };
        assert!(rain(1.0) > rain(0.3) && rain(0.0) < 0.001);
        assert!(weight(Face::Water(0.9)) > weight(Face::Water(0.2)));
        assert!(weight(Face::Dust(0.9)) > weight(Face::Dust(0.0)));
        assert!(weight(Face::Rays(1.0)) > weight(Face::Rays(0.1)));
    }

    #[test]
    fn pressure_lines_stand_still_when_the_pressure_does() {
        let at = |trend, seconds| Face::Isobars(trend).paint(0.2, 0.3, seconds);
        assert_eq!(at(0.0, 0.0), at(0.0, 9.0));
        assert_ne!(at(1.0, 0.0), at(1.0, 1.0));
    }

    #[test]
    fn hills_fade_in_poor_sight() {
        let dark_spots = |clearness| {
            let spots = (0..400_u16).map(|step| {
                let u = f32::from(step % 20) / 10.0 - 0.95;
                let v = f32::from(step / 20) / 10.0 - 0.95;
                Face::Hills(clearness).paint(u, v, 0.0).0.luma()
            });
            spots.filter(|luma| *luma < 110.0).count()
        };
        assert!(dark_spots(1.0) > dark_spots(0.05) + 20);
    }
}
