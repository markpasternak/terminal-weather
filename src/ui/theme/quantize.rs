use ratatui::style::Color;

use super::{ColorCapability, Rgb};

/// Channel levels of the 6x6x6 colour cube in the xterm 256-colour palette.
const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// The 16 base colours, in ANSI order, as most terminals draw them.
const BASE_COLORS: [Rgb; 16] = [
    (0, 0, 0),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (0, 0, 255),
    (255, 0, 255),
    (0, 255, 255),
    (170, 170, 170),
    (85, 85, 85),
    (255, 128, 128),
    (128, 255, 128),
    (255, 255, 128),
    (128, 128, 255),
    (255, 128, 255),
    (128, 255, 255),
    (255, 255, 255),
];

pub fn quantize(color: Color, capability: ColorCapability) -> Color {
    match (capability, color) {
        (ColorCapability::TrueColor, c) => c,
        (ColorCapability::Xterm256, Color::Rgb(r, g, b)) => {
            Color::Indexed(nearest_xterm((r, g, b)))
        }
        (ColorCapability::Basic16, Color::Rgb(r, g, b)) => basic16_from_rgb(r, g, b),
        (_, c) => c,
    }
}

/// The colour that a terminal shows, or `None` for its own default.
pub fn terminal_rgb(color: Color) -> Option<Rgb> {
    match color {
        Color::Rgb(r, g, b) => Some((r, g, b)),
        Color::Indexed(index) => Some(xterm_rgb(index)),
        Color::Reset => None,
        named => Some(BASE_COLORS[named_index(named)]),
    }
}

fn named_index(color: Color) -> usize {
    const NAMED: [Color; 16] = [
        Color::Black,
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::Gray,
        Color::DarkGray,
        Color::LightRed,
        Color::LightGreen,
        Color::LightYellow,
        Color::LightBlue,
        Color::LightMagenta,
        Color::LightCyan,
        Color::White,
    ];
    NAMED
        .iter()
        .position(|named| *named == color)
        .unwrap_or_default()
}

fn xterm_rgb(index: u8) -> Rgb {
    match index {
        0..=15 => BASE_COLORS[usize::from(index)],
        16..=231 => {
            let cube = index - 16;
            (
                CUBE_LEVELS[usize::from(cube / 36)],
                CUBE_LEVELS[usize::from(cube / 6 % 6)],
                CUBE_LEVELS[usize::from(cube % 6)],
            )
        }
        232..=255 => {
            let level = 8 + (index - 232) * 10;
            (level, level, level)
        }
    }
}

/// Picks between the colour cube and the finer grey ramp, whichever is closer.
fn nearest_xterm(rgb: Rgb) -> u8 {
    let cube = 16 + 36 * nearest_level(rgb.0) + 6 * nearest_level(rgb.1) + nearest_level(rgb.2);
    let average = (u16::from(rgb.0) + u16::from(rgb.1) + u16::from(rgb.2)) / 3;
    let grey = 232 + (average.saturating_sub(3) / 10).min(23) as u8;
    if distance(rgb, xterm_rgb(grey)) < distance(rgb, xterm_rgb(cube)) {
        grey
    } else {
        cube
    }
}

fn nearest_level(value: u8) -> u8 {
    CUBE_LEVELS
        .iter()
        .zip(0u8..)
        .min_by_key(|(level, _)| level.abs_diff(value))
        .map_or(0, |(_, index)| index)
}

/// Squared distance that counts a wrong hue more than a wrong brightness, so
/// that dark blues turn navy instead of grey.
fn distance(a: Rgb, b: Rgb) -> f32 {
    const HUE_WEIGHT: f32 = 2.6;
    let delta = |x: u8, y: u8| f32::from(x) - f32::from(y);
    let (red, green, blue) = (delta(a.0, b.0), delta(a.1, b.1), delta(a.2, b.2));
    let brightness = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    let hue = (red - brightness).powi(2) * 0.4 + (blue - brightness).powi(2) * 0.3;
    brightness * brightness + hue * HUE_WEIGHT
}

fn basic16_from_rgb(r: u8, g: u8, b: u8) -> Color {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;

    let max = rf.max(gf.max(bf));
    let min = rf.min(gf.min(bf));
    let delta = max - min;
    let light = (max + min) / 2.0;

    if delta < 0.08 {
        return achromatic_basic16(light);
    }

    let hue = hue_from_rgb_components(rf, gf, bf, max, delta);
    hue_to_basic16(hue, light >= 0.55)
}

fn achromatic_basic16(light: f32) -> Color {
    if light < 0.20 {
        return Color::Black;
    }
    if light < 0.40 {
        return Color::DarkGray;
    }
    if light < 0.72 {
        return Color::Gray;
    }
    Color::White
}

fn hue_from_rgb_components(rf: f32, gf: f32, bf: f32, max: f32, delta: f32) -> f32 {
    if (max - rf).abs() < f32::EPSILON {
        return 60.0 * ((gf - bf) / delta).rem_euclid(6.0);
    }
    if (max - gf).abs() < f32::EPSILON {
        return 60.0 * (((bf - rf) / delta) + 2.0);
    }
    60.0 * (((rf - gf) / delta) + 4.0)
}

fn hue_to_basic16(hue: f32, bright: bool) -> Color {
    let band = if !(30.0..330.0).contains(&hue) {
        0
    } else if hue < 90.0 {
        1
    } else if hue < 150.0 {
        2
    } else if hue < 210.0 {
        3
    } else if hue < 270.0 {
        4
    } else {
        5
    };
    hue_band_color(band, bright)
}

fn hue_band_color(band: usize, bright: bool) -> Color {
    const DIM: [Color; 6] = [
        Color::Red,
        Color::Yellow,
        Color::Green,
        Color::Cyan,
        Color::Blue,
        Color::Magenta,
    ];
    const BRIGHT: [Color; 6] = [
        Color::LightRed,
        Color::LightYellow,
        Color::LightGreen,
        Color::LightCyan,
        Color::LightBlue,
        Color::LightMagenta,
    ];
    if bright { BRIGHT[band] } else { DIM[band] }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn indexed(r: u8, g: u8, b: u8) -> Color {
        quantize(Color::Rgb(r, g, b), ColorCapability::Xterm256)
    }

    #[test]
    fn palette_entries_map_to_themselves() {
        for index in 16..=255 {
            let (r, g, b) = xterm_rgb(index);
            let mapped = terminal_rgb(indexed(r, g, b));
            assert_eq!(mapped, Some((r, g, b)), "entry {index}");
        }
    }

    #[test]
    fn dark_slate_does_not_turn_teal() {
        // The cube starts at 0 and then jumps to 95, so an even spacing would
        // send this to a bright (0, 95, 95).
        let shown = terminal_rgb(indexed(0x22, 0x2e, 0x3b)).expect("a color");
        assert!(shown.1 < 80, "{shown:?}");
    }

    #[test]
    fn navy_stays_blue() {
        let shown = terminal_rgb(indexed(12, 24, 84)).expect("a color");
        assert!(shown.2 > shown.0, "{shown:?}");
    }
}
