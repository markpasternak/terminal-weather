#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap
)]

use std::f32::consts::TAU;

use super::land::Ground;
use super::light::Light;
use super::model::Vista;
use crate::ui::particles::Strike;
use crate::ui::pixel::{
    PixelCanvas, Rgb,
    canvas::Point,
    noise::{fbm, hash, smoothstep, value},
};

const BOLT: Rgb = Rgb::hex(0x00e6_ecff);

/// Where along the scene a bolt comes down, from 0 to 1.
fn landing(strike: Strike) -> f32 {
    0.22 + hash(strike.id as i32, 1, 71) * 0.56
}

pub(super) fn paint_lightning(canvas: &mut PixelCanvas, vista: &Vista, ground: &Ground) {
    let Some(strike) = vista.strike else {
        return;
    };
    let light = strike.brightness();
    if light < 0.03 {
        return;
    }
    let bolt = bolt_path(strike, ground);
    let fork = fork_path(strike, &bolt);
    let root = bolt.first().copied().unwrap_or(Point { x: 0.0, y: 0.0 });
    canvas.shade(|at, color| {
        // The cloud above the bolt lights up from within.
        let sheet = (-(at.x - root.x).hypot((at.y - root.y) * 1.6) / 9.0).exp();
        let near = distance_to(at, &bolt).min(distance_to(at, &fork) * 1.5);
        let core = smoothstep(0.62, 0.12, near) * smoothstep(0.06, 0.45, light);
        let halo = (-near / 1.5).exp() * 0.75;
        color
            .screen(Rgb::hex(0x00a8_b4ff), (sheet * 0.8 + halo) * light)
            .mix(BOLT, core)
    });
}

/// A jagged way down from the cloud base to the hills.
fn bolt_path(strike: Strike, ground: &Ground) -> Vec<Point> {
    const STEPS: i32 = 9;
    let id = strike.id as i32;
    let start = Point {
        x: ground.width * landing(strike),
        y: ground.horizon * 0.26,
    };
    let lean = (hash(id, 2, 71) - 0.5) * 7.0;
    (0..=STEPS)
        .map(|step| {
            let down = step as f32 / STEPS as f32;
            let jag = (hash(id, step + 10, 71) - 0.5) * 3.4;
            Point {
                x: start.x + lean * down + if step == 0 { 0.0 } else { jag },
                y: start.y + (ground.horizon - start.y) * down,
            }
        })
        .collect()
}

/// A shorter branch that leaves the bolt part of the way down.
fn fork_path(strike: Strike, bolt: &[Point]) -> Vec<Point> {
    let id = strike.id as i32;
    let side = if hash(id, 3, 71) > 0.5 { 1.0 } else { -1.0 };
    let Some(joint) = bolt.get(3) else {
        return Vec::new();
    };
    (0..4)
        .map(|step| {
            let out = step as f32;
            Point {
                x: joint.x + side * out * (1.5 + hash(id, step + 30, 71)),
                y: joint.y + out * (1.0 + hash(id, step + 40, 71) * 0.7),
            }
        })
        .collect()
}

fn distance_to(at: Point, path: &[Point]) -> f32 {
    path.windows(2)
        .map(|leg| distance_to_leg(at, leg[0], leg[1]))
        .fold(f32::INFINITY, f32::min)
}

fn distance_to_leg(at: Point, from: Point, to: Point) -> f32 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = (dx * dx + dy * dy).max(f32::EPSILON);
    let along = (((at.x - from.x) * dx + (at.y - from.y) * dy) / length).clamp(0.0, 1.0);
    (at.x - from.x - dx * along).hypot(at.y - from.y - dy * along)
}

/// Fog lies on the land and drifts in banks. It also takes the far shore when
/// rain or snow is heavy.
pub(super) fn paint_mist(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let amount = vista.fog.max(vista.snow * 0.35).max(vista.rain * 0.22);
    if amount < 0.03 {
        return;
    }
    let color = light.sky.horizon.mix(light.cloud_lit, 0.30);
    let drift = vista.slow_seconds * vista.wind * 0.12;
    canvas.cover_softly(|at| {
        let bank = fbm(at.x / 14.0 - drift, at.y / 3.4, vista.seed ^ 0xF0, 3);
        let wisp = fbm(at.x / 6.0 - drift * 2.3, at.y / 1.7 + 30.0, 0xF1, 2);
        let low = smoothstep(0.0, ground.horizon, at.y);
        let thick = 0.25 + vista.fog * 0.30 + low * 0.55 + (bank - 0.5) * 1.5 + (wisp - 0.5) * 0.5;
        Some((color, (thick * amount).clamp(0.0, 0.93))).filter(|(_, fog)| *fog > 0.01)
    });
}

/// Rain and fog in the air that are too fine to see as drops.
pub(super) fn paint_air(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    if vista.rain > 0.0 {
        paint_rain_curtain(canvas, vista, light);
        paint_ripples(canvas, vista, light, ground);
    }
    if vista.fog > 0.05 {
        paint_near_fog(canvas, vista, light, ground);
    }
}

pub(super) fn paint_falling(canvas: &mut PixelCanvas, vista: &Vista) {
    if vista.rain + vista.snow <= 0.0 {
        return;
    }
    let light = Light::new(vista);
    if vista.rain > 0.0 {
        paint_rain(canvas, vista, &light);
    }
    if vista.snow > 0.0 {
        paint_snow(canvas, vista, &light);
    }
    if vista.hail > 0.0 {
        paint_hail(canvas, vista, &light);
    }
}

/// Fine rain too far away to see as drops: slanted streaks that sweep past.
fn paint_rain_curtain(canvas: &mut PixelCanvas, vista: &Vista, light: &Light) {
    let color = light.sky.horizon.mix(Rgb::hex(0x00a9_bdd4), 0.4);
    let slant = vista.wind * 0.8;
    canvas.cover_softly(|at| {
        let lane = at.x - at.y * slant;
        let streak = value(lane * 1.5, at.y * 0.10 - vista.slow_seconds * 2.6, 0xD1);
        let sweep = fbm(
            lane / 11.0 - vista.slow_seconds * vista.wind * 0.5,
            2.5,
            0xD2,
            2,
        );
        let strength = smoothstep(0.50, 0.95, streak) * smoothstep(0.25, 0.7, sweep);
        (strength > 0.03).then_some((color, strength * (0.12 + vista.rain * 0.30)))
    });
}

struct Drop {
    at: Point,
    /// 0 far away, 1 close by.
    nearness: f32,
}

/// Drops at repeatable places. Each falls on its own lane and starts again at
/// the top, so there is nothing to keep between frames.
fn drops(
    canvas: &PixelCanvas,
    vista: &Vista,
    count: f32,
    seed: u32,
    fall: impl Fn(f32) -> f32,
    slant: f32,
) -> Vec<Drop> {
    let (width, height) = (canvas.full_width(), canvas.height());
    let seed = seed ^ canvas.salt();
    (0..(count * vista.density) as i32)
        .map(|index| {
            let nearness = hash(index, 1, seed);
            let travel = hash(index, 2, seed) + vista.seconds * fall(nearness) / height;
            // A new lane on every pass keeps drops from falling in columns.
            let lane = hash(index, travel.floor() as i32 + 7, seed);
            let y = travel.fract() * height;
            let x = canvas.left() + (lane * width + y * slant).rem_euclid(width);
            Drop {
                at: Point { x, y },
                nearness,
            }
        })
        .collect()
}

fn paint_rain(canvas: &mut PixelCanvas, vista: &Vista, light: &Light) {
    let slant = vista.wind * 0.8;
    let symbol = rain_symbol(slant);
    let count = canvas.full_width() * canvas.height() * (0.022 + vista.rain * 0.055);
    let color = Rgb::hex(0x00d4_e4f8).lit_by(light.ambient.mix(Rgb::WHITE, 0.45));
    let speed = |nearness: f32| 26.0 + nearness * 22.0;
    for drop in drops(canvas, vista, count, 0xE1, speed, slant) {
        let opacity = 0.26 + drop.nearness * 0.58;
        canvas.glyph(drop.at, symbol, color, opacity);
        if drop.nearness > 0.72 {
            // Close drops leave a trail one row long.
            let tail = Point {
                x: drop.at.x - slant * 2.0,
                y: drop.at.y - 2.0,
            };
            canvas.glyph(tail, symbol, color, opacity * 0.45);
        }
    }
}

fn rain_symbol(slant: f32) -> char {
    if slant > 0.22 {
        '╲'
    } else if slant < -0.22 {
        '╱'
    } else {
        '│'
    }
}

/// Rings that open on the lake where drops land.
fn paint_ripples(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    const LASTS: f32 = 0.8;
    if vista.temperature_c < -5.0 {
        return;
    }
    let lake = ground.height - ground.horizon;
    let count = (canvas.full_width() * (0.18 + vista.rain * 0.42) * vista.density) as i32;
    for index in 0..count {
        let clock = vista.slow_seconds / LASTS + hash(index, 1, 0xB1);
        let (round, age) = (clock.floor() as i32, clock.fract());
        let center = Point {
            x: canvas.left() + hash(index, round, 0xB2) * canvas.full_width(),
            y: ground.horizon + 0.8 + hash(index, round, 0xB3) * (lake - 1.0),
        };
        let size = 0.4 + age * 2.1;
        let from = Point {
            x: center.x - size - 0.5,
            y: center.y - 1.0,
        };
        let to = Point {
            x: center.x + size + 0.5,
            y: center.y + 1.0,
        };
        canvas.cover_box(from, to, |at| {
            let ring = ((at.x - center.x) / size).hypot((at.y - center.y) / (size * 0.4 + 0.3));
            let edge = smoothstep(0.42, 0.0, (ring - 0.85).abs()) * (1.0 - age) * 0.5;
            (edge > 0.02).then_some((light.cloud_lit, edge))
        });
    }
}

fn paint_snow(canvas: &mut PixelCanvas, vista: &Vista, light: &Light) {
    let count = canvas.full_width() * canvas.height() * (0.035 + vista.snow * 0.060);
    let color = Rgb::WHITE.lit_by(light.ambient.mix(Rgb::WHITE, 0.55));
    let speed = |nearness: f32| 1.7 + nearness * 3.6;
    for (index, flake) in (0..).zip(drops(canvas, vista, count, 0xC1, speed, vista.wind * 1.6)) {
        let own = hash(index, 3, 0xC2);
        let sway = (vista.seconds * (0.6 + own) + own * TAU).sin() * (0.4 + flake.nearness);
        let at = Point {
            x: flake.at.x + sway,
            y: flake.at.y,
        };
        let symbol = snow_symbol(flake.nearness, own);
        canvas.glyph(at, symbol, color, 0.34 + flake.nearness * 0.62);
    }
}

fn snow_symbol(nearness: f32, own: f32) -> char {
    if nearness > 0.80 {
        if own > 0.5 { '❅' } else { '*' }
    } else if nearness > 0.38 {
        '•'
    } else {
        '·'
    }
}

fn paint_hail(canvas: &mut PixelCanvas, vista: &Vista, light: &Light) {
    let count = canvas.full_width() * canvas.height() * 0.022 * vista.hail;
    let color = Rgb::WHITE.lit_by(light.ambient.mix(Rgb::WHITE, 0.6));
    let speed = |nearness: f32| 32.0 + nearness * 14.0;
    for stone in drops(canvas, vista, count, 0xA1, speed, vista.wind * 0.4) {
        let symbol = if stone.nearness > 0.6 { '●' } else { '•' };
        canvas.glyph(stone.at, symbol, color, 0.55 + stone.nearness * 0.4);
    }
}

/// Thin banks of fog in front of everything, so the shore fades in and out.
fn paint_near_fog(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let color = light.sky.horizon.mix(light.cloud_lit, 0.4);
    let drift = vista.slow_seconds * vista.wind * 0.22;
    canvas.cover_softly(|at| {
        let bank = fbm(at.x / 10.0 - drift, at.y / 2.6 + 11.0, 0xF7, 3);
        let low = smoothstep(ground.horizon * 0.5, ground.horizon * 1.05, at.y);
        let fog = smoothstep(0.42, 0.78, bank) * low * vista.fog * 0.78;
        (fog > 0.02).then_some((color, fog))
    });
}
