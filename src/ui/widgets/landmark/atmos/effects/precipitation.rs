use super::WeatherEffectsContext;
use crate::ui::animation::MotionMode;

/// Characters of the sky that something may fall through.
const SKY: [char; 5] = [' ', '·', '░', '▒', '▓'];
const FLAKES: [char; 6] = ['*', '✶', '✦', '❅', '❆', '*'];

/// Whether there is any sky to fall through.
fn has_sky(ctx: WeatherEffectsContext) -> bool {
    ctx.width > 0 && ctx.horizon_y >= 3
}

/// Puts `glyph` into the sky, unless something else is there or the row is below
/// the horizon.
fn put(
    canvas: &mut [Vec<char>],
    ctx: WeatherEffectsContext,
    (x, y): (usize, usize),
    glyph: char,
    over: &[char],
) {
    let row = canvas.get_mut(y).filter(|_| y < ctx.horizon_y);
    if let Some(cell) = row
        .and_then(|row| row.get_mut(x))
        .filter(|c| over.contains(c))
    {
        *cell = glyph;
    }
}

/// Puts `glyph` on every place of the row that `lands` picks, over characters
/// from `over`.
fn mark_row(
    row: Option<&mut Vec<char>>,
    width: usize,
    glyph: char,
    over: &[char],
    lands: impl Fn(usize) -> bool,
) {
    let cells = row.into_iter().flatten().take(width).enumerate();
    for (_, cell) in cells.filter(|(x, cell)| over.contains(cell) && lands(*x)) {
        *cell = glyph;
    }
}

pub(in super::super) fn paint_rain(canvas: &mut [Vec<char>], ctx: WeatherEffectsContext) {
    if !has_sky(ctx) {
        return;
    }
    let (density, drops, glyph) = rain_strength(ctx.precip_mm);
    let phase = ctx.phase / 3;
    let spacing = rain_spacing(density, ctx.motion_mode);
    let columns = (0..ctx.width).filter(|x| {
        let shift = (ctx.seed.unit(*x as u64 + 5) * spacing as f32) as usize;
        (x + phase + shift).is_multiple_of(spacing)
    });
    for x in columns {
        for drop in 0..drops {
            put(canvas, ctx, (x, rain_row(ctx, x, drop)), glyph, &SKY);
        }
    }
    let splash = |x: usize| {
        let lane = (ctx.seed.unit(x as u64 + 41) * 3.0) as usize;
        (x + phase / 5 + lane).is_multiple_of(spacing + 1)
    };
    let ground = canvas.get_mut(ctx.horizon_y);
    mark_row(ground, ctx.width, '≈', &['─', ' '], splash);
}

/// Columns between drops, drops per column and how each looks.
fn rain_strength(millimeters: f32) -> (usize, usize, char) {
    match millimeters {
        5.0.. => (2, 3, '/'),
        1.0.. => (3, 2, '╱'),
        _ => (5, 1, '╱'),
    }
}

/// The row of one of the drops in column `x`.
fn rain_row(ctx: WeatherEffectsContext, x: usize, drop: usize) -> usize {
    let fallen = ctx.elapsed_seconds * (10.0 + drop as f32 * 1.8);
    let start = (ctx.seed.unit((x + drop) as u64 + 17) * 7.0) as usize;
    let y = ctx.phase / 3 + fallen.round() as usize + x * 3 + drop * 4 + start;
    1 + y % ctx.horizon_y
}

fn rain_spacing(density: usize, motion_mode: MotionMode) -> usize {
    match motion_mode {
        MotionMode::Cinematic => density.max(2),
        MotionMode::Standard => (density + 1).max(3),
        MotionMode::Reduced => (density + 2).max(4),
        MotionMode::Off => (density + 4).max(8),
    }
}

pub(in super::super) fn paint_snowfall(canvas: &mut [Vec<char>], ctx: WeatherEffectsContext) {
    if !has_sky(ctx) {
        return;
    }
    let layers = if ctx.motion_mode.is_cinematic() { 3 } else { 2 };
    for layer in 0..layers {
        paint_snow_layer(canvas, ctx, layer);
    }
    // What has fallen lies on the ground.
    let ground = canvas.get_mut(ctx.horizon_y - 1);
    mark_row(ground, ctx.width, '·', &['▁', ' '], |_| true);
}

/// Layers further back are denser and fall more slowly.
fn paint_snow_layer(canvas: &mut [Vec<char>], ctx: WeatherEffectsContext, layer: usize) {
    let phase = ctx.phase / 20;
    let spacing = 5 + layer * 2;
    let sway = (ctx.elapsed_seconds * (1.6 + layer as f32 * 0.4)).sin() * 2.0;
    for x in 0..ctx.width {
        let lane = (ctx.seed.unit((x + layer) as u64 + 31) * 3.0) as usize;
        if !(x + layer * 7 + lane).is_multiple_of(spacing) {
            continue;
        }
        let y = phase * (1 + layer) + x * 5 + layer * 11 + sway.round() as usize;
        let flake = FLAKES[(x + layer + phase + lane) % FLAKES.len()];
        let over = &[' ', '░', '▒', '▓'];
        put(canvas, ctx, (x, 1 + y % ctx.horizon_y), flake, over);
    }
}

pub(in super::super) fn paint_hail(canvas: &mut [Vec<char>], ctx: WeatherEffectsContext) {
    if !has_sky(ctx) {
        return;
    }
    let phase = ctx.phase / 2;
    let shift = |x: usize, lane: u64, reach: f32| (ctx.seed.unit(x as u64 + lane) * reach) as usize;
    let spacing = if ctx.motion_mode.is_cinematic() { 3 } else { 4 };
    for x in (0..ctx.width).filter(|x| (x + phase + shift(*x, 3, 2.0)).is_multiple_of(spacing)) {
        let y = phase + (ctx.elapsed_seconds * 12.0) as usize + x * 3 + shift(x, 7, 5.0);
        let over = &[' ', '░', '▒'];
        put(canvas, ctx, (x, 1 + y % ctx.horizon_y), '●', over);
    }
    // Some stones bounce off the ground.
    mark_row(
        canvas.get_mut(ctx.horizon_y),
        ctx.width,
        '●',
        &['─'],
        |x| (x + phase / 4 + shift(x, 13, 2.0)).is_multiple_of(5),
    );
}
