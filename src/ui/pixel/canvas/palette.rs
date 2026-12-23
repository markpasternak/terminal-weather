//! From the colours of a scene to those that the terminal has.

use ratatui::style::Color;

use crate::ui::{
    pixel::{Rgb, noise::smoothstep},
    theme::ColorCapability,
};

/// Rounds true colour to steps the eye cannot tell apart. Cells that barely
/// change then stay equal between frames and are not sent to the terminal again.
pub(super) fn to_cell_color(color: Rgb, capability: ColorCapability) -> Color {
    const STEP: f32 = 3.0;
    let round = |value: f32| (value / STEP).round() * STEP;
    match capability {
        ColorCapability::TrueColor => {
            Rgb::new(round(color.r), round(color.g), round(color.b)).to_color(capability)
        }
        ColorCapability::SteppedTrueColor => color.to_color(capability),
        _ => for_palette(color).to_color(capability),
    }
}

/// Small palettes have no muted or dark colours to speak of. Clear hues get
/// stronger and brighter so they survive, and near greys turn into clean greys
/// instead of a patchwork of pastels.
pub(super) fn for_palette(color: Rgb) -> Rgb {
    let lift = |value: f32| (value / 255.0).powf(0.84) * 255.0;
    Rgb::new(lift(color.r), lift(color.g), lift(color.b)).saturate(hue_strength(color) * 1.75)
}

/// From 0 for greys to 1 for colours with a clear hue.
fn hue_strength(color: Rgb) -> f32 {
    let brightest = color.r.max(color.g).max(color.b);
    smoothstep(13.0, 34.0, brightest - color.r.min(color.g).min(color.b))
}

/// Mixes colours that the terminal lacks from two that it has, in a fine
/// pattern. Skies get smooth gradients instead of broad bands.
pub(super) fn dither(
    pixels: [Rgb; 4],
    (column, row): (usize, usize),
    capability: ColorCapability,
) -> [Rgb; 4] {
    /// Order in which the pixels of a 4x4 tile flip to the next colour.
    const TILE: [[f32; 4]; 4] = [
        [0.0, 8.0, 2.0, 10.0],
        [12.0, 4.0, 14.0, 6.0],
        [3.0, 11.0, 1.0, 9.0],
        [15.0, 7.0, 13.0, 5.0],
    ];
    const PLACES: [(usize, usize); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];

    let mut places = PLACES.into_iter();
    pixels.map(|pixel| {
        let (x, y) = places.next().unwrap_or_default();
        let order = (TILE[(row * 2 + y) % 4][(column * 2 + x) % 4] + 0.5) / 16.0;
        if capability == ColorCapability::SteppedTrueColor {
            pixel.on_steps(order)
        } else {
            in_palette(pixel, order)
        }
    })
}

/// A colour of the 256, brighter or darker than `color` by its place in the
/// pattern, from 0 to 1.
fn in_palette(color: Rgb, order: f32) -> Rgb {
    /// How far apart the shades of a hue are. Steps in blue are hardest to see.
    const HUE_REACH: Rgb = Rgb::new(24.0, 24.0, 44.0);
    /// Greys are only this far apart.
    const GREY_REACH: Rgb = Rgb::new(9.0, 9.0, 9.0);
    let reach = GREY_REACH.mix(HUE_REACH, hue_strength(color));
    let shifted = for_palette(color).plus(reach.scale_raw(order - 0.5));
    Rgb::from_color(shifted.to_color(ColorCapability::Xterm256)).unwrap_or(color)
}
