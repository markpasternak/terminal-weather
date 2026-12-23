#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use ratatui::style::Color;

use crate::ui::theme::{ColorCapability, quantize, terminal_rgb};

/// A colour with channels from 0 to 255, kept as floats so blends stay smooth.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Rgb {
    pub const WHITE: Self = Self::hex(0x00ff_ffff);

    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    #[must_use]
    pub const fn hex(value: u32) -> Self {
        Self::new(
            ((value >> 16) & 0xff) as u8 as f32,
            ((value >> 8) & 0xff) as u8 as f32,
            (value & 0xff) as u8 as f32,
        )
    }

    #[must_use]
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let t = amount.clamp(0.0, 1.0);
        self.zip(other, |a, b| a + (b - a) * t)
    }

    /// Adds light: the result never gets darker and never clips hard.
    #[must_use]
    pub fn screen(self, light: Self, amount: f32) -> Self {
        let t = amount.clamp(0.0, 1.0);
        self.zip(light, |a, b| a + (255.0 - a) * (b / 255.0) * t)
    }

    /// Filters this colour through a light colour, where white leaves it as is.
    #[must_use]
    pub fn lit_by(self, light: Self) -> Self {
        self.zip(light, |a, b| a * b / 255.0)
    }

    #[must_use]
    pub fn scale(self, factor: f32) -> Self {
        self.zip(self, |a, _| (a * factor).clamp(0.0, 255.0))
    }

    /// Moves away from grey at the same brightness. `amount` 1 changes nothing.
    #[must_use]
    pub fn saturate(self, amount: f32) -> Self {
        let grey = self.luma();
        self.zip(self, |a, _| (grey + (a - grey) * amount).clamp(0.0, 255.0))
    }

    /// Perceived brightness from 0 to 255.
    #[must_use]
    pub fn luma(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    #[must_use]
    pub fn from_color(color: Color) -> Option<Self> {
        terminal_rgb(color).map(Self::from_u8)
    }

    /// Converts to the closest colour that the terminal can show.
    #[must_use]
    pub fn to_color(self, capability: ColorCapability) -> Color {
        if capability == ColorCapability::SteppedTrueColor {
            return self.on_steps(0.5).to_color(ColorCapability::TrueColor);
        }
        let color = Color::Rgb(channel(self.r), channel(self.g), channel(self.b));
        quantize(color, capability)
    }

    /// The closest of a few colours, with steps in brightness and in hue. What
    /// is in between goes up from the share `threshold` of the way on, so that a
    /// pattern of thresholds mixes the steps.
    pub(super) fn on_steps(self, threshold: f32) -> Self {
        let luma = self.luma();
        let stepped = step(luma, 18.0, threshold);
        // Hue goes the other way than brightness, which makes the pattern calm.
        let hue = |difference: f32| step(difference, 12.0, 1.0 - threshold);
        let red = stepped + hue(self.r - luma);
        let blue = stepped + hue(self.b - luma);
        let green = (stepped - 0.2126 * red - 0.0722 * blue) / 0.7152;
        Self::new(red, green, blue)
    }

    pub(super) fn plus(self, other: Self) -> Self {
        self.zip(other, |a, b| a + b)
    }

    pub(super) fn minus(self, other: Self) -> Self {
        self.zip(other, |a, b| a - b)
    }

    pub(super) fn dot(self, other: Self) -> f32 {
        self.r * other.r + self.g * other.g + self.b * other.b
    }

    /// Multiplies without a clamp, for sums of several colours.
    pub(super) fn scale_raw(self, factor: f32) -> Self {
        self.zip(self, |a, _| a * factor)
    }

    /// Whether the two colours look the same next to each other.
    /// The largest difference in any channel.
    pub(in crate::ui) fn differs_by(self, other: Self) -> f32 {
        let red = (self.r - other.r).abs();
        red.max((self.g - other.g).abs())
            .max((self.b - other.b).abs())
    }

    pub(super) fn is_near(self, other: Self) -> bool {
        self.differs_by(other) < 1.6
    }

    fn from_u8((r, g, b): (u8, u8, u8)) -> Self {
        Self::new(f32::from(r), f32::from(g), f32::from(b))
    }

    fn zip(self, other: Self, f: impl Fn(f32, f32) -> f32) -> Self {
        Self::new(f(self.r, other.r), f(self.g, other.g), f(self.b, other.b))
    }
}

/// The closest of some `levels` up to 255, on either side of 0. They are close
/// to each other near 0, because small steps show most in the dark.
fn step(value: f32, levels: f32, threshold: f32) -> f32 {
    const CURVE: f32 = 1.5;
    let level = (value.abs() / 255.0).powf(1.0 / CURVE) * levels;
    let closest = (level + 1.0 - threshold).floor() / levels;
    (closest.powf(CURVE) * 255.0).copysign(value)
}

fn channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// Mixes two terminal colours and stays within the palette they came from.
/// With the 16 named colours there is nothing in between, so the nearer one wins.
#[must_use]
pub fn blend(from: Color, to: Color, amount: f32) -> Color {
    let capability = match (from, to) {
        (Color::Rgb(..), Color::Rgb(..)) => ColorCapability::TrueColor,
        (Color::Rgb(..) | Color::Indexed(_), Color::Rgb(..) | Color::Indexed(_)) => {
            ColorCapability::Xterm256
        }
        _ => return if amount < 0.5 { from } else { to },
    };
    match (Rgb::from_color(from), Rgb::from_color(to)) {
        (Some(a), Some(b)) => a.mix(b, amount).to_color(capability),
        _ => from,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_and_screen_stay_in_range() {
        let dark = Rgb::hex(0x0010_2030);
        assert_eq!(dark.mix(Rgb::WHITE, 0.0), dark);
        assert_eq!(dark.mix(Rgb::WHITE, 2.0), Rgb::WHITE);
        let lit = dark.screen(Rgb::hex(0x00ff_8000), 0.5);
        assert!(lit.r > dark.r && lit.g > dark.g);
        assert!((lit.b - dark.b).abs() < f32::EPSILON);
    }

    #[test]
    fn white_light_keeps_a_color() {
        let color = Rgb::hex(0x0040_8020);
        assert_eq!(color.lit_by(Rgb::WHITE), color);
        assert!(color.lit_by(Rgb::hex(0x0080_8080)).luma() < color.luma());
    }

    #[test]
    fn steps_stay_close_and_keep_greys_grey() {
        for value in [0.0, 3.0, 40.0, 128.0, 200.0, 255.0] {
            let grey = Rgb::new(value, value, value);
            let stepped = grey.on_steps(0.5);
            assert!(stepped.differs_by(grey) < 14.0, "{value}: {stepped:?}");
            assert!((stepped.r - stepped.b).abs() < 0.01);
        }
        let sky = Rgb::hex(0x0050_90e0);
        let shown = sky.to_color(ColorCapability::SteppedTrueColor);
        let again = Rgb::from_color(shown).expect("true colour");
        assert!(again.differs_by(sky) < 24.0, "{again:?}");
        assert!(again.b > again.g && again.g > again.r);
    }

    #[test]
    fn converts_terminal_colors_both_ways() {
        let exact = Rgb::hex(0x005f_87af);
        assert_eq!(
            exact.to_color(ColorCapability::TrueColor),
            Color::Rgb(0x5f, 0x87, 0xaf)
        );
        let indexed = exact.to_color(ColorCapability::Xterm256);
        assert_eq!(indexed, Color::Indexed(67));
        assert_eq!(Rgb::from_color(indexed), Some(exact));
        assert_eq!(Rgb::from_color(Color::White), Some(Rgb::WHITE));
        assert_eq!(Rgb::from_color(Color::Reset), None);
    }

    #[test]
    fn blend_stays_in_the_palette() {
        let halfway = blend(Color::Rgb(0, 0, 0), Color::Rgb(100, 200, 40), 0.5);
        assert_eq!(halfway, Color::Rgb(50, 100, 20));
        let indexed = blend(Color::Indexed(16), Color::Indexed(231), 0.5);
        assert!(matches!(indexed, Color::Indexed(_)));
        assert_eq!(blend(Color::Blue, Color::Red, 0.4), Color::Blue);
        assert_eq!(blend(Color::Blue, Color::Red, 0.6), Color::Red);
    }

    #[test]
    fn saturate_keeps_brightness() {
        let dull = Rgb::new(90.0, 100.0, 120.0);
        let vivid = dull.saturate(1.5);
        assert!((vivid.luma() - dull.luma()).abs() < 0.5);
        assert!(vivid.b - vivid.r > dull.b - dull.r);
        assert_eq!(dull.saturate(1.0), dull);
    }
}
