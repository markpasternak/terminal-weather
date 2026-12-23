#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use std::f32::consts::{PI, TAU};

use super::land::Ground;
use super::light::Light;
use super::model::{Moon, Vista};
use crate::ui::pixel::{
    PixelCanvas, Rgb,
    canvas::Point,
    noise::{fbm, hash, smoothstep, value},
};

const SUN: Rgb = Rgb::hex(0x00ff_f6d6);
const LOW_SUN: Rgb = Rgb::hex(0x00ff_a14f);
const MOON: Rgb = Rgb::hex(0x00f1_efe2);

pub(super) fn paint(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    paint_gradient(canvas, light, ground);
    if light.daylight < 0.55 {
        paint_stars(canvas, vista, light, ground);
        paint_shooting_star(canvas, vista, light, ground);
    }
    if vista.sun.hours_up > -0.35 {
        paint_sun(canvas, vista, light, ground);
    }
    if let Some(moon) = vista.moon {
        paint_moon(canvas, vista, moon, light, ground);
    }
}

/// Where a body stands after moving `progress` of its way from rise to set.
fn on_arc(vista: &Vista, progress: f32, canvas: &PixelCanvas, ground: &Ground) -> Point {
    if let Some(spot) = vista.stand {
        return Point {
            x: canvas.width() * spot.across,
            y: ground.horizon * spot.down,
        };
    }
    // Seen from the southern hemisphere, the sun moves from right to left.
    let across = if vista.southern {
        1.0 - progress
    } else {
        progress
    };
    let climb = (progress * PI).sin().max(0.0);
    Point {
        x: canvas.width() * (0.12 + across * 0.76),
        y: ground.horizon * (0.72 - climb.powf(0.8) * 0.50),
    }
}

pub(super) fn sun_point(vista: &Vista, canvas: &PixelCanvas, ground: &Ground) -> Point {
    on_arc(vista, vista.sun.progress, canvas, ground)
}

/// The brightest body in the sky: clouds and water catch its light.
pub(super) fn light_source(vista: &Vista, canvas: &PixelCanvas, ground: &Ground) -> Option<Point> {
    if vista.sun.hours_up > -0.35 {
        return Some(sun_point(vista, canvas, ground));
    }
    vista
        .moon
        .map(|moon| on_arc(vista, moon.progress, canvas, ground))
}

fn paint_gradient(canvas: &mut PixelCanvas, light: &Light, ground: &Ground) {
    // The horizon colour starts where the mountains end, so it can be seen.
    let base = ground.horizon * 0.80;
    canvas.shade(|at, _| light.sky.at((1.0 - at.y / base).clamp(0.0, 1.0)));
}

fn paint_sun(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let sun = sun_point(vista, canvas, ground);
    let radius = (canvas.height() * 0.085).clamp(1.5, 3.2);
    let strength = 1.0 - vista.overcast() * 0.88;
    let color = SUN.mix(LOW_SUN, light.glow);
    let reach = (canvas.width() * 0.16).min(16.0);
    canvas.shade(|at, sky| {
        let (dx, dy) = (at.x - sun.x, at.y - sun.y);
        let distance = dx.hypot(dy);
        let edge = (distance - radius).max(0.0);
        let halo = (-edge / 2.6).exp() * 0.62 + (-edge / reach).exp() * 0.34;
        // At sunset the light spreads along the horizon.
        let band = (-(at.y - ground.horizon).abs() / 4.5).exp()
            * (-dx.abs() / (canvas_reach(reach))).exp()
            * light.glow
            * 0.75;
        let rays = sun_rays(dx, dy, edge, vista.slow_seconds) * light.daylight;
        let lit = sky.screen(color, (halo + band + rays) * strength);
        lit.mix(
            color.mix(Rgb::WHITE, 0.35),
            smoothstep(radius + 0.35, radius - 0.35, distance) * strength,
        )
    });
}

fn canvas_reach(reach: f32) -> f32 {
    reach * 2.6
}

/// Faint beams that turn slowly around the sun.
fn sun_rays(dx: f32, dy: f32, edge: f32, seconds: f32) -> f32 {
    let turn = dy.atan2(dx) / TAU * 18.0 + seconds * 0.06;
    let beam = value(turn.rem_euclid(18.0), seconds * 0.08, 5);
    smoothstep(0.45, 0.95, beam) * (-edge / 9.0).exp() * 0.22
}

fn paint_moon(canvas: &mut PixelCanvas, vista: &Vista, moon: Moon, light: &Light, ground: &Ground) {
    let center = on_arc(vista, moon.progress, canvas, ground);
    let radius = (canvas.height() * 0.105).clamp(1.7, 3.6);
    let strength = (1.0 - vista.overcast() * 0.9) * (1.0 - light.daylight * 0.5);
    let look = (moon.phase, vista.southern);
    paint_moon_disc(canvas, center, radius, look, strength);
}

/// The moon with its halo, in a given phase and as seen from one hemisphere.
pub(super) fn paint_moon_disc(
    canvas: &mut PixelCanvas,
    center: Point,
    radius: f32,
    (phase, southern): (f32, bool),
    strength: f32,
) {
    let full = 1.0 - (phase * 2.0 - 1.0).abs();
    canvas.shade(|at, sky| {
        let (dx, dy) = (at.x - center.x, at.y - center.y);
        let distance = dx.hypot(dy);
        let edge = (distance - radius).max(0.0);
        let halo =
            ((-edge / 2.2).exp() * 0.30 + (-edge / 11.0).exp() * 0.13) * (0.35 + full * 0.65);
        let sky = sky.screen(Rgb::hex(0x00b4_c8f0), halo * strength);
        let disc = smoothstep(radius + 0.3, radius - 0.3, distance) * strength;
        if disc <= 0.0 {
            return sky;
        }
        let (u, v) = (dx / radius, dy / radius);
        let face = MOON.scale(0.80 + fbm(u * 2.3 + 9.0, v * 2.3, 77, 2) * 0.30);
        let lit = moon_shading(u, v, phase, southern);
        // The dark side shows faintly, lit by light from the earth.
        sky.mix(sky.mix(face, 0.10 + lit * 0.90), disc)
    });
}

/// How much sunlight reaches a spot on the moon, from 0 to 1. `u` and `v` run
/// from -1 to 1 across the disc.
fn moon_shading(u: f32, v: f32, phase: f32, southern: bool) -> f32 {
    let u = if southern { -u } else { u };
    let limb = (1.0 - v * v).max(0.0).sqrt();
    let terminator = (phase * TAU).cos() * limb;
    // A waxing moon fills from the right, a waning one empties from there.
    let inside = if phase < 0.5 {
        u - terminator
    } else {
        -u - terminator
    };
    smoothstep(-0.16, 0.16, inside)
}

fn paint_stars(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let darkness = 1.0 - light.daylight / 0.55;
    let clearness = darkness * (1.0 - vista.overcast());
    let count = (canvas.full_width() * ground.horizon / 13.0) as i32;
    for star in 0..count {
        let roll = |lane: i32| hash(star, lane, 0x2329 ^ canvas.salt());
        let at = Point {
            x: canvas.left() + roll(0) * canvas.full_width(),
            y: roll(1).powf(1.15) * ground.horizon,
        };
        let magnitude = roll(2).powi(3);
        let twinkle = (vista.slow_seconds * (0.7 + roll(3) * 1.9) + roll(4) * TAU).sin();
        let low_air = smoothstep(0.0, ground.horizon * 0.45, ground.horizon - at.y);
        let brightness = (0.34 + magnitude * 0.66) * (0.84 + twinkle * 0.26) * low_air;
        let tint = Rgb::hex(0x00ff_e3c2).mix(Rgb::hex(0x00bf_d6ff), roll(5));
        canvas.glyph(
            at,
            star_symbol(magnitude, twinkle),
            tint.mix(Rgb::WHITE, magnitude),
            brightness * clearness,
        );
    }
}

fn star_symbol(magnitude: f32, twinkle: f32) -> char {
    if magnitude > 0.62 {
        if twinkle > 0.55 { '✦' } else { '✧' }
    } else if magnitude > 0.22 {
        '•'
    } else {
        '·'
    }
}

/// On clear nights a shooting star crosses the sky now and then.
fn paint_shooting_star(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    const EVERY: f32 = 19.0;
    const LASTS: f32 = 0.9;
    let round = (vista.slow_seconds / EVERY).floor() as i32;
    let age = vista.slow_seconds.rem_euclid(EVERY) - hash(round, 1, 404) * (EVERY - LASTS);
    if !vista.animate || light.daylight > 0.1 || vista.overcast() > 0.3 {
        return;
    }
    if !(0.0..LASTS).contains(&age) {
        return;
    }
    let progress = age / LASTS;
    let start = Point {
        x: canvas.width() * (0.25 + hash(round, 2, 404) * 0.6),
        y: ground.horizon * (0.05 + hash(round, 3, 404) * 0.25),
    };
    for step in 0..7 {
        let back = (progress * 15.0 - step as f32).max(0.0);
        let at = Point {
            x: start.x - back * 1.25,
            y: start.y + back * 0.62,
        };
        if at.y > ground.horizon * 0.8 {
            continue;
        }
        let fade = (1.0 - step as f32 / 7.0) * (progress * PI).sin();
        let symbol = if step == 0 { '✦' } else { '╱' };
        canvas.glyph(at, symbol, Rgb::hex(0x00f4_f8ff), fade);
    }
}

/// A few birds cross the sky in fair weather.
pub(super) fn paint_birds(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let rough = vista.rain + vista.snow + vista.fog + vista.wind.abs();
    if !vista.animate || light.daylight < 0.6 || rough > 0.75 {
        return;
    }
    let color = Rgb::hex(0x0022_2c3e);
    let span = canvas.width() * 1.9;
    // The flock flies with the wind and is out of sight half of the time.
    let lead = (vista.slow_seconds * (1.6 + vista.wind.abs() * 3.0)).rem_euclid(span);
    for bird in 0..5 {
        let roll = |lane: i32| hash(bird, lane, vista.seed ^ 0xB1AD);
        let behind = bird as f32 * 1.9 + roll(1) * 1.4;
        let along = lead - behind;
        let bob = (vista.slow_seconds * 0.8 + roll(2) * TAU).sin() * 0.7;
        let x = if vista.wind < 0.0 {
            canvas.width() - along
        } else {
            along
        };
        let at = Point {
            x,
            y: ground.horizon * 0.34 + (bird % 3) as f32 * 2.0 + bob,
        };
        let beat = (vista.slow_seconds * (3.4 + roll(3)) + roll(4)).fract();
        canvas.glyph(at, if beat < 0.6 { 'v' } else { '-' }, color, 0.75);
    }
}
