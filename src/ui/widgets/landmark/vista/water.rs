#![allow(clippy::cast_possible_truncation)]

use super::land::Ground;
use super::light::Light;
use super::model::Vista;
use super::sky::light_source;
use crate::ui::pixel::{
    PixelCanvas, Rgb,
    canvas::Point,
    noise::{fbm, hash, smoothstep, value},
};

const DEEP: Rgb = Rgb::hex(0x0016_3a52);
const ICE: Rgb = Rgb::hex(0x00c9_dbe8);

/// Mirrors the land and sky in the lake, broken up by waves or covered by ice.
pub(super) fn paint(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let above = canvas.clone();
    let source = light_source(vista, canvas, ground);
    let ice = smoothstep(-2.0, -8.0, vista.temperature_c);
    let chop = (0.35 + vista.wind.abs() * 1.3 + vista.rain * 0.4) * (1.0 - ice);
    let from = Point {
        x: 0.0,
        y: ground.horizon,
    };
    let to = Point {
        x: ground.width,
        y: ground.height,
    };
    canvas.cover_box(from, to, |at| {
        let depth = at.y - ground.horizon;
        let near = depth / (ground.height - ground.horizon);
        let ripple = wave(at, near, vista) * chop;
        let mirrored = above.sample(Point {
            x: at.x + ripple * (0.5 + near * 1.6),
            // A flat lake seen from the bank squeezes what it reflects.
            y: ground.horizon - depth * 1.9 - 0.4 + ripple * 0.6,
        });
        let water = mirrored
            .scale(0.80 + ripple * 0.10)
            .mix(DEEP.lit_by(light.ambient), 0.16 + near * 0.26);
        let frozen = ice_color(at, ground, light).mix(mirrored, 0.22);
        let glint = source.map_or(0.0, |source| glitter(at, near, source, vista)) * (1.0 - ice);
        let far_edge = smoothstep(1.2 + vista.fog * 5.0, 0.0, depth) * (0.22 + vista.fog * 0.7);
        let color = water
            .mix(frozen, ice)
            .screen(light.cloud_lit, glint * (1.0 - vista.overcast() * 0.9))
            .mix(light.sky.horizon, far_edge);
        Some((color, 1.0))
    });
}

fn wave(at: Point, near: f32, vista: &Vista) -> f32 {
    let pace = vista.slow_seconds * (0.7 + vista.wind.abs());
    let long = (at.y * 2.3 - pace * 1.9 + at.x * 0.13).sin();
    let short = value(
        at.x * (0.55 - near * 0.2) - pace * vista.wind.signum() * 0.6,
        at.y * 1.4 + pace * 0.5,
        61,
    );
    long * 0.45 + (short * 2.0 - 1.0) * 0.75
}

/// The path of light that the sun or moon lays on the water.
fn glitter(at: Point, near: f32, source: Point, vista: &Vista) -> f32 {
    let spread = 1.4 + near * 4.5;
    let path = (-((at.x - source.x) / spread).powi(2)).exp();
    let tick = (vista.slow_seconds * 5.0) as i32;
    let sparkle = hash(
        (at.x * 2.0) as i32,
        at.y as i32 * 97 + tick.div_euclid(2),
        vista.seed,
    );
    path * (0.24 + smoothstep(0.62, 0.95, sparkle) * 0.76)
}

fn ice_color(at: Point, ground: &Ground, light: &Light) -> Rgb {
    let drift = fbm(at.x / 7.0, at.y / 1.6, 303, 3);
    let crack = (fbm(at.x / 5.0, at.y / 2.4, 909, 2) - 0.5).abs();
    let near = (at.y - ground.horizon) / (ground.height - ground.horizon);
    ICE.scale(0.80 + drift * 0.26 - near * 0.05)
        .mix(Rgb::hex(0x006f_93ad), smoothstep(0.022, 0.0, crack) * 0.5)
        .lit_by(light.ambient)
}
