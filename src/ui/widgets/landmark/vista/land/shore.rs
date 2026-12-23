#![allow(clippy::cast_precision_loss)]

//! The near shore: a bank with a cabin and pines, on the right.

use super::{Ground, PINE, SNOW, below, grass};
use crate::ui::pixel::{
    PixelCanvas, Rgb,
    canvas::Point,
    noise::{smoothstep, value},
};
use crate::ui::widgets::landmark::vista::{light::Light, model::Vista};

const LAMP: Rgb = Rgb::hex(0x00ff_c870);

/// Pines on the bank: place across the scene, and height in scene shares.
const PINES: [(f32, f32); 6] = [
    (0.655, 0.20),
    (0.70, 0.30),
    (0.735, 0.24),
    (0.925, 0.36),
    (0.965, 0.28),
    (0.995, 0.33),
];

/// Scenes narrower or lower than this have no room for the cabin.
const CABIN_NEEDS: (f32, f32) = (38.0, 18.0);

pub(in super::super) fn paint(
    canvas: &mut PixelCanvas,
    vista: &Vista,
    light: &Light,
    ground: &Ground,
) {
    paint_bank(canvas, vista, light, ground);
    for (index, (x, height)) in PINES.iter().enumerate() {
        let foot = Point {
            x: ground.width * x,
            y: bank(ground, ground.width * x) + 0.6,
        };
        let sway = (vista.slow_seconds * 1.7 + index as f32 * 1.9).sin() * 0.6 + 0.6;
        paint_pine(
            canvas,
            vista,
            light,
            foot,
            ground.height * height,
            vista.wind * sway,
        );
    }
    if ground.width >= CABIN_NEEDS.0 && ground.height >= CABIN_NEEDS.1 {
        paint_cabin(canvas, vista, light, ground);
    }
}

/// Top of the near bank. It rises towards the right edge.
fn bank(ground: &Ground, x: f32) -> f32 {
    let across = x / ground.width;
    let right = smoothstep(0.52, 0.86, across) * 0.155;
    let left = smoothstep(0.30, 0.02, across) * 0.055;
    let bumps = (value(x / 4.0, 8.5, ground.seed) - 0.5) * 0.02;
    ground.height * (1.012 - right - left + bumps)
}

fn paint_bank(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let grass = grass(vista).scale(0.72);
    let snow = vista.snow_cover();
    let from = Point {
        x: 0.0,
        y: ground.height * 0.78,
    };
    let to = Point {
        x: ground.width,
        y: ground.height,
    };
    canvas.cover_box(from, to, |at| {
        let depth = at.y - bank(ground, at.x);
        let grain = value(at.x * 1.4, at.y * 1.1, ground.seed ^ 0x21);
        let color = grass
            .scale(0.78 + grain * 0.5 - (depth * 0.05).clamp(0.0, 0.3))
            .mix(SNOW.scale(0.92 + grain * 0.08), snow)
            .lit_by(light.ambient);
        Some((color, below(at, bank(ground, at.x)))).filter(|(_, solid)| *solid > 0.0)
    });
}

fn paint_pine(
    canvas: &mut PixelCanvas,
    vista: &Vista,
    light: &Light,
    foot: Point,
    height: f32,
    sway: f32,
) {
    let snow = vista.snow_cover();
    let reach = height * 0.24;
    let from = Point {
        x: foot.x - reach - 1.0,
        y: foot.y - height,
    };
    let to = Point {
        x: foot.x + reach + 1.0,
        y: foot.y,
    };
    canvas.cover_box(from, to, |at| {
        let up = (foot.y - at.y) / height;
        let from_trunk = (at.x - foot.x - sway * up * up).abs();
        if up < 0.12 {
            let trunk = smoothstep(0.65, 0.25, from_trunk);
            return (trunk > 0.0).then(|| (Rgb::hex(0x0042_3226).lit_by(light.ambient), trunk));
        }
        // Three skirts of branches, each narrower than the one below.
        let skirt = ((1.0 - up) * 3.2).fract();
        let half = (1.0 - up) * reach * (0.62 + skirt * 0.55);
        let solid = smoothstep(half + 0.25, half - 0.25, from_trunk);
        let side = 0.86 + (at.x - foot.x) / reach.max(0.1) * 0.16;
        let color = PINE
            .scale(side * (1.18 - skirt * 0.4))
            .mix(SNOW, snow * smoothstep(0.55, 0.05, skirt) * 0.9)
            .lit_by(light.ambient);
        (solid > 0.0).then_some((color, solid))
    });
}

fn paint_cabin(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let x = ground.width * 0.82;
    let floor = bank(ground, x) + 0.4;
    let dusk = 1.0 - light.daylight;
    let lamp = smoothstep(0.25, 0.7, dusk).max(vista.overcast() * 0.55);
    if vista.temperature_c < 14.0 {
        paint_smoke(
            canvas,
            vista,
            light,
            Point {
                x: x + 1.9,
                y: floor - 5.6,
            },
        );
    }
    let snow = vista.snow_cover();
    let from = Point {
        x: x - 5.0,
        y: floor - 6.0,
    };
    let to = Point {
        x: x + 5.0,
        y: floor,
    };
    canvas.cover_box(from, to, |at| {
        let spot = Point {
            x: at.x - x,
            y: floor - at.y,
        };
        cabin_color(spot, snow, lamp, light).map(|color| (color, 1.0))
    });
    let light_need = 0.10 + dusk * 0.34;
    // Light spills from the window onto the bank and the trees.
    canvas.shade(|at, color| {
        let distance = (at.x - x + 1.1).hypot((at.y - floor + 1.4) * 1.3);
        color.screen(LAMP, (-distance / 3.2).exp() * lamp * light_need)
    });
}

/// Top of the walls, where the roof begins.
const EAVES: f32 = 2.6;

/// Colour of the cabin at a spot measured from the middle of its floor.
fn cabin_color(spot: Point, snow: f32, lamp: f32, light: &Light) -> Option<Rgb> {
    if spot.y > EAVES {
        return roof_color(spot, snow, light);
    }
    (spot.x.abs() <= 3.7).then(|| wall_color(spot, lamp, light))
}

fn roof_color(spot: Point, snow: f32, light: &Light) -> Option<Rgb> {
    let half_width = 4.6 - (spot.y - EAVES) * 1.55;
    if spot.x.abs() < half_width {
        let tiles = Rgb::hex(0x0055_3a38).scale(1.0 - spot.x * 0.03);
        return Some(tiles.mix(SNOW, snow).lit_by(light.ambient));
    }
    let chimney = (1.5..2.4).contains(&spot.x) && spot.y < 5.4;
    chimney.then(|| Rgb::hex(0x006a_5a56).lit_by(light.ambient))
}

fn wall_color(spot: Point, lamp: f32, light: &Light) -> Rgb {
    let window = (-2.0..-0.4).contains(&spot.x) && (0.9..2.2).contains(&spot.y);
    if window {
        let glass = Rgb::hex(0x0034_465a).lit_by(light.ambient);
        return glass.mix(LAMP, lamp);
    }
    let door = (1.0..2.2).contains(&spot.x) && spot.y < 2.0;
    let boards = if door { 0x0045_2c20 } else { 0x0082_5a3c };
    Rgb::hex(boards).lit_by(light.ambient)
}

/// Someone lit the stove. The smoke leans with the wind.
fn paint_smoke(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, chimney: Point) {
    const PUFFS: u8 = 9;
    let calm = 1.0 - vista.wind.abs() * 0.7;
    let color = Rgb::hex(0x00c4_c8d0)
        .lit_by(light.ambient)
        .mix(light.sky.horizon, 0.25);
    for puff in 0..PUFFS {
        let age = (vista.slow_seconds * 0.11 + f32::from(puff) / f32::from(PUFFS)).fract();
        let curl = (age * 9.0 + f32::from(puff)).sin() * age * 0.8;
        let center = Point {
            x: chimney.x + vista.wind * age * 17.0 + curl,
            y: chimney.y - age * 8.0 * calm,
        };
        let size = 0.45 + age * 1.7;
        let from = Point {
            x: center.x - size,
            y: center.y - size,
        };
        let to = Point {
            x: center.x + size,
            y: center.y + size,
        };
        canvas.cover_box(from, to, |at| {
            let distance = (at.x - center.x).hypot(at.y - center.y) / size;
            let soft = smoothstep(1.0, 0.1, distance) * (1.0 - age) * 0.42;
            (soft > 0.0).then_some((color, soft))
        });
    }
}
