#![allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]

//! Repeatable noise for textures such as clouds, rock and water.

/// A pseudo-random value from 0 to 1 that depends only on its inputs.
#[must_use]
pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = seed
        ^ x.cast_unsigned().wrapping_mul(0x9E37_79B1)
        ^ y.cast_unsigned().wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_215.0
}

/// Smooth noise from 0 to 1 with one feature per unit of distance.
#[must_use]
pub fn value(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (ease(x - x0), ease(y - y0));
    let (ix, iy) = (x0 as i32, y0 as i32);
    let corner = |dx: i32, dy: i32| hash(ix.wrapping_add(dx), iy.wrapping_add(dy), seed);
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * tx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * tx;
    top + (bottom - top) * ty
}

/// Layered noise from 0 to 1: each octave adds detail at twice the frequency.
#[must_use]
pub fn fbm(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let mut sum = 0.0;
    let mut weight = 0.0;
    let mut amplitude = 1.0;
    let mut frequency = 1.0;
    for octave in 0..octaves.max(1) {
        sum += amplitude
            * value(
                x * frequency,
                y * frequency,
                seed.wrapping_add(octave * 131),
            );
        weight += amplitude;
        amplitude *= 0.5;
        frequency *= 2.03;
    }
    sum / weight
}

/// Eased step from 0 at `low` to 1 at `high`.
#[must_use]
pub fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    ease(((x - low) / (high - low)).clamp(0.0, 1.0))
}

fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_repeats_and_stays_in_range() {
        for i in 0..200 {
            let x = i as f32 * 0.37 - 30.0;
            let n = fbm(x, x * 0.5, 7, 4);
            assert!((0.0..=1.0).contains(&n), "{n}");
            assert!((n - fbm(x, x * 0.5, 7, 4)).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn noise_is_continuous_and_seeded() {
        assert!((value(1.999, 0.4, 3) - value(2.001, 0.4, 3)).abs() < 0.01);
        assert!((value(1.5, 0.4, 3) - value(1.5, 0.4, 4)).abs() > f32::EPSILON);
    }

    #[test]
    fn smoothstep_clamps_both_ends() {
        assert!(smoothstep(1.0, 2.0, 0.5).abs() < f32::EPSILON);
        assert!((smoothstep(1.0, 2.0, 3.0) - 1.0).abs() < f32::EPSILON);
        assert!((smoothstep(1.0, 2.0, 1.5) - 0.5).abs() < 0.001);
        assert!((smoothstep(2.0, 1.0, 1.0) - 1.0).abs() < 0.001);
    }
}
