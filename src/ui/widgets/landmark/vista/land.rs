#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use super::light::Light;
use super::model::Vista;
use super::sky::sun_point;
use crate::ui::pixel::{
    PixelCanvas, Rgb,
    canvas::Point,
    noise::{fbm, hash, smoothstep, value},
};

mod shore;

pub(super) use shore::paint as paint_shore;

const ROCK: Rgb = Rgb::hex(0x0070_7a8c);
const ROCK_SHADE: Rgb = Rgb::hex(0x0034_4058);
const SNOW: Rgb = Rgb::hex(0x00f6_f9ff);
const SNOW_SHADE: Rgb = Rgb::hex(0x009d_b2d4);
const PINE: Rgb = Rgb::hex(0x0025_4638);

/// The lie of the land. All heights are distances from the top of the scene.
#[derive(Debug, Clone)]
pub(super) struct Ground {
    pub width: f32,
    pub height: f32,
    /// Far edge of the lake, where the land starts.
    pub horizon: f32,
    seed: u32,
    /// Top of the mountains at every quarter unit, from `-MARGIN` onwards.
    skyline: Vec<f32>,
}

/// How far past the edges the skyline is known, and samples per unit.
const MARGIN: f32 = 12.0;
const SAMPLES: f32 = 4.0;

impl Ground {
    pub(super) fn new(vista: &Vista, width: f32, height: f32) -> Self {
        let mut ground = Self {
            width,
            height,
            horizon: (height * 0.74).floor(),
            seed: vista.seed,
            skyline: Vec::new(),
        };
        let samples = ((width + MARGIN * 2.0) * SAMPLES) as i32;
        ground.skyline = (0..=samples)
            .map(|index| ground.ridge(index as f32 / SAMPLES - MARGIN))
            .collect();
        ground
    }

    /// Top of the mountains at `x`.
    fn peaks(&self, x: f32) -> f32 {
        let at = ((x + MARGIN) * SAMPLES).max(0.0);
        let index = at as usize;
        let last = self.skyline.last().copied().unwrap_or(self.horizon);
        let left = self.skyline.get(index).copied().unwrap_or(last);
        let right = self.skyline.get(index + 1).copied().unwrap_or(last);
        left + (right - left) * at.fract()
    }

    /// Every stretch of the skyline has one peak at its own place and height,
    /// and the highest slope at `x` is the one that shows.
    fn ridge(&self, x: f32) -> f32 {
        const STRETCH: f32 = 11.0;
        let here = (x / STRETCH).floor() as i32;
        let highest = (here - 2..=here + 2)
            .map(|index| {
                let roll = |lane: i32| hash(index, lane, self.seed);
                let top = (index as f32 + 0.15 + roll(1) * 0.7) * STRETCH;
                let tall = 0.42 + roll(2) * 0.58;
                let side = if x < top { roll(3) } else { roll(4) };
                tall - (x - top).abs() * (0.030 + side * 0.028)
            })
            .fold(0.0, f32::max);
        let crags = value(x / 1.9, 0.5, self.seed ^ 0x3) * 0.09 + value(x / 0.8, 0.5, 4) * 0.04;
        self.horizon - self.height * (0.07 + (highest + crags) * 0.36)
    }

    /// Top of the wooded hills in front of the mountains.
    fn hills(&self, x: f32) -> f32 {
        let roll = fbm(x / 13.0 + 7.0, 0.5, self.seed.wrapping_add(11), 2);
        self.horizon - self.height * (0.015 + roll * 0.15)
    }
}

pub(super) fn paint_distance(
    canvas: &mut PixelCanvas,
    vista: &Vista,
    light: &Light,
    ground: &Ground,
) {
    paint_mountains(canvas, vista, light, ground);
    paint_hills(canvas, vista, light, ground);
}

/// Share of a pixel that lies below `edge`, for smooth outlines.
fn below(at: Point, edge: f32) -> f32 {
    (at.y - edge + 0.5).clamp(0.0, 1.0)
}

fn paint_mountains(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let sun = sun_point(vista, canvas, ground);
    let haze = 0.34 + vista.fog * 0.62 + vista.rain * 0.18 + vista.snow * 0.22;
    let snow_line = snow_line(vista);
    let shimmer = smoothstep(27.0, 36.0, vista.temperature_c) * light.daylight * 0.5;
    canvas.cover_box(
        Point { x: 0.0, y: 0.0 },
        Point {
            x: ground.width,
            y: ground.horizon,
        },
        |at| {
            // On hot days the air wobbles just above the ground.
            let wobble = (at.y * 1.9 + vista.slow_seconds * 3.1).sin() * shimmer;
            let x = at.x + wobble * smoothstep(0.0, ground.horizon, at.y);
            let top = ground.peaks(x);
            let solid = below(at, top);
            if solid <= 0.0 {
                return None;
            }
            let lit = slope_light(ground, x, at.y - top, sun.x);
            let share = (ground.horizon - at.y) / (ground.height * 0.43);
            let edge = value(x / 1.3, at.y / 2.0, ground.seed ^ 0x77) * 0.22;
            let snow = smoothstep(snow_line, snow_line + 0.10, share + edge - 0.11);
            let rock = ROCK_SHADE.mix(ROCK, lit).lit_by(light.ambient);
            let white = SNOW_SHADE.mix(SNOW, lit).lit_by(light.ambient);
            let alpenglow = Rgb::hex(0x00ff_9d7a);
            let color = rock
                .mix(white, snow)
                .mix(alpenglow, light.glow * lit * share.clamp(0.0, 1.0) * 0.62);
            // Valleys fill with haze first.
            let depth = haze + smoothstep(0.55, 0.0, share) * 0.34;
            Some((color.mix(light.haze, depth.min(0.96)), solid))
        },
    );
}

/// Height share above which snow stays on the mountains.
fn snow_line(vista: &Vista) -> f32 {
    let mild = ((vista.temperature_c + 6.0) / 32.0).clamp(0.0, 1.0);
    mild * 1.15 - vista.snow * 0.4 - 0.05
}

/// How much light a mountain side gets: ribs run down from each peak and catch
/// it on the side that faces the sun.
fn slope_light(ground: &Ground, x: f32, depth: f32, sun_x: f32) -> f32 {
    let bend = value(x / 3.0, depth / 5.0, ground.seed ^ 0x33) - 0.5;
    let rib = x + bend * depth * 0.9;
    let rise = ground.peaks(rib - 0.8) - ground.peaks(rib + 0.8);
    let facing = if sun_x > x { -rise } else { rise };
    let grain = value(x / 0.9, depth / 1.4, ground.seed ^ 0x44) - 0.5;
    (0.46 + facing * 0.30 + grain * 0.20).clamp(0.0, 1.0)
}

fn paint_hills(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let haze = (0.12 + vista.fog * 0.66 + vista.rain * 0.10 + vista.snow * 0.18).min(0.92);
    let grass = grass(vista);
    let snow = vista.snow_cover();
    canvas.cover_box(
        Point {
            x: 0.0,
            y: ground.horizon - ground.height * 0.3,
        },
        Point {
            x: ground.width,
            y: ground.horizon,
        },
        |at| {
            let top = ground.hills(at.x);
            let woods = top - treetops(ground, at.x);
            let solid = below(at, woods);
            if solid <= 0.0 {
                return None;
            }
            let depth = at.y - top;
            let clearing = smoothstep(
                0.52,
                0.66,
                fbm(at.x / 6.0, at.y / 2.2, ground.seed ^ 0x99, 2),
            ) * smoothstep(0.2, 1.0, depth);
            let grain = value(at.x * 1.7, at.y * 0.9, ground.seed ^ 0xBB);
            let pine = PINE.scale(0.72 + grain * 0.7).mix(SNOW, snow * grain * 0.8);
            let meadow = grass.scale(0.85 + grain * 0.3).mix(SNOW, snow * 0.92);
            let color = pine.mix(meadow, clearing).lit_by(light.ambient);
            Some((color.mix(light.haze, haze), solid))
        },
    );
}

/// Height of the forest above the hill line: a row of small pointed trees.
fn treetops(ground: &Ground, x: f32) -> f32 {
    const SPACING: f32 = 2.2;
    let tree = (x / SPACING).floor();
    let from_trunk = ((x / SPACING - tree) - 0.5).abs() * 2.0;
    let tall = hash(tree as i32, 0, ground.seed ^ 0xCC);
    let wooded = smoothstep(0.35, 0.6, value(x / 8.0, 3.5, ground.seed ^ 0xDD));
    (1.0 - from_trunk * 0.9) * (0.5 + tall * 1.9) * wooded
}

/// Ground colour by season, taken from the month and pulled towards bare earth
/// when it is cold or parched.
fn grass(vista: &Vista) -> Rgb {
    const SEASONS: [Rgb; 4] = [
        Rgb::hex(0x0062_6848),
        Rgb::hex(0x005c_8348),
        Rgb::hex(0x0050_7842),
        Rgb::hex(0x0094_6e3a),
    ];
    let shift = if vista.southern { 6 } else { 0 };
    let season = (((vista.month + shift) % 12) / 3) as usize;
    let dry = smoothstep(26.0, 38.0, vista.temperature_c);
    let cold = smoothstep(6.0, -4.0, vista.temperature_c);
    SEASONS[season]
        .mix(Rgb::hex(0x00b0_9a5c), dry * 0.6)
        .mix(Rgb::hex(0x0072_6a52), cold * 0.5)
}
