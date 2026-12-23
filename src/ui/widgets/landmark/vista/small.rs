//! The weather in a window of a few cells, where a landscape would be a blur.

#![allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]

use super::{light::Light, model::Vista};
use crate::ui::pixel::{
    PixelCanvas, Rgb, Stage,
    canvas::Point,
    noise::{hash, smoothstep, value},
};

const SUN: Rgb = Rgb::hex(0x00ff_f3c4);
const MOON: Rgb = Rgb::hex(0x00e6_ebfa);
const STAR: Rgb = Rgb::hex(0x00d5_def8);
const DROP: Rgb = Rgb::hex(0x009c_c4ee);
const FLAKE: Rgb = Rgb::hex(0x00f4_f8ff);
const GRASS: Rgb = Rgb::hex(0x0047_6b3c);
const SNOW: Rgb = Rgb::hex(0x00dc_e6f2);

/// How fast drops and flakes come down, in points per second.
const RAINFALL: f32 = 7.0;
const SNOWFALL: f32 = 1.6;

/// Paints the sky at the given size, with a strip of land below it.
#[must_use]
pub fn paint_small(vista: &Vista, stage: Stage) -> PixelCanvas {
    let mut canvas = PixelCanvas::on_stage(stage);
    let light = Light::new(vista);
    paint_sky(&mut canvas, vista, &light);
    let is_dark = light.daylight < 0.3;
    if is_dark && vista.overcast() < 0.6 {
        paint_stars(&mut canvas, vista);
    }
    paint_fall(&mut canvas, vista);
    canvas
}

fn paint_sky(canvas: &mut PixelCanvas, vista: &Vista, light: &Light) {
    let (width, height) = (canvas.width(), canvas.height());
    let is_up = vista.sun.hours_up > -0.6;
    let (disc, color) = if is_up { (0.72, SUN) } else { (0.28, MOON) };
    // A low sun stands on the horizon.
    let sink = if is_up {
        smoothstep(1.6, 0.0, vista.sun.hours_up)
    } else {
        0.0
    };
    let shine = if is_up { 0.4 } else { 0.16 };
    let shows = 1.0 - smoothstep(0.55, 0.95, vista.overcast());
    let ground = GRASS.mix(SNOW, vista.snow_cover()).lit_by(light.ambient);
    let clouds = vista.clouds.total.clamp(0.0, 1.0);
    let drift = vista.slow_seconds * (0.1 + vista.wind * 0.4);

    canvas.shade(|at, _| {
        let up = 1.0 - at.y / height;
        // A low hill on one side keeps the strip of land from being a line.
        let hill = 0.9 + 0.7 * smoothstep(width * 0.35, 0.0, at.x);
        if height - at.y < hill {
            return ground;
        }
        let sky = light.sky.at(up);
        let away = (at.x - width * disc).hypot(at.y - height * (0.32 + sink * 0.34));
        let glow = shows * smoothstep(4.2, 0.6, away);
        let core = shows * smoothstep(1.4, 1.0, away);
        let sky = sky.screen(color, glow * shine).mix(color, core);

        let puff = value((at.x + drift) * 0.42, at.y * 0.55, vista.seed);
        let cover = smoothstep(1.02 - clouds, 1.3 - clouds, puff + 0.1);
        let cloud = light.cloud_shade.mix(light.cloud_lit, 0.35 + up * 0.5);
        sky.mix(cloud, cover * 0.85)
    });
}

fn paint_stars(canvas: &mut PixelCanvas, vista: &Vista) {
    let (columns, rows) = (canvas.width() as i32, canvas.height() as i32 / 2);
    for row in 0..(rows - 1).max(1) {
        for column in 0..columns {
            if hash(column, row, vista.seed) < 0.8 {
                continue;
            }
            let at = Point {
                x: column as f32 + 0.5,
                y: row as f32 * 2.0 + 0.5,
            };
            let phase = hash(column, row, vista.seed ^ 1) * 6.0;
            let twinkle = 0.6 + 0.35 * (vista.slow_seconds * 1.3 + phase).sin();
            canvas.glyph(at, '·', STAR, twinkle);
        }
    }
}

fn paint_fall(canvas: &mut PixelCanvas, vista: &Vista) {
    let snows = vista.snow > 0.0;
    let amount = vista.rain.max(vista.snow).max(vista.hail);
    if amount <= 0.0 {
        return;
    }
    let (symbol, color, speed) = if snows {
        ('•', FLAKE, SNOWFALL)
    } else {
        ('╱', DROP, RAINFALL)
    };
    let height = canvas.height();
    for column in 0..canvas.width() as i32 {
        if hash(column, 7, vista.seed) > 0.25 + amount * 0.45 {
            continue;
        }
        let start = hash(column, 8, vista.seed) * height;
        let at = Point {
            x: column as f32 + 0.5,
            y: (start + vista.seconds * speed).rem_euclid(height),
        };
        canvas.glyph(at, symbol, color, 0.8);
    }
}
