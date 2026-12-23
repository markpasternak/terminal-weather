use super::model::Vista;
use crate::ui::{particles::Strike, pixel::Rgb};

/// Sky colours from straight up, through the middle, down to the horizon.
#[derive(Debug, Clone, Copy)]
pub(super) struct SkyColors {
    pub zenith: Rgb,
    pub middle: Rgb,
    pub horizon: Rgb,
}

impl SkyColors {
    const fn hex(zenith: u32, middle: u32, horizon: u32) -> Self {
        Self {
            zenith: Rgb::hex(zenith),
            middle: Rgb::hex(middle),
            horizon: Rgb::hex(horizon),
        }
    }

    fn mix(self, other: Self, amount: f32) -> Self {
        Self {
            zenith: self.zenith.mix(other.zenith, amount),
            middle: self.middle.mix(other.middle, amount),
            horizon: self.horizon.mix(other.horizon, amount),
        }
    }

    fn lit_up(self, amount: f32) -> Self {
        Self {
            zenith: self.zenith.screen(FLASH, amount),
            middle: self.middle.screen(FLASH, amount),
            horizon: self.horizon.screen(FLASH, amount),
        }
    }

    /// Colour at `height`, from 0 at the horizon to 1 at the top.
    pub(super) fn at(&self, height: f32) -> Rgb {
        const MIDDLE: f32 = 0.42;
        if height < MIDDLE {
            self.horizon.mix(self.middle, height / MIDDLE)
        } else {
            self.middle
                .mix(self.zenith, (height - MIDDLE) / (1.0 - MIDDLE))
        }
    }
}

/// Clear skies by hours that the sun has been up. Between two entries the
/// colours blend.
const CLEAR_SKIES: [(f32, SkyColors); 8] = [
    (-2.2, SkyColors::hex(0x0004_0817, 0x0009_1128, 0x0013_1f40)),
    (-1.2, SkyColors::hex(0x000a_1130, 0x001b_2150, 0x0043_3a68)),
    (-0.5, SkyColors::hex(0x0016_2150, 0x0048_3a74, 0x00c9_6468)),
    (0.0, SkyColors::hex(0x0027_3d78, 0x0084_6194, 0x00ff_8f55)),
    (0.6, SkyColors::hex(0x0030_58a0, 0x00a5_86ae, 0x00ff_a660)),
    (1.5, SkyColors::hex(0x0032_6cba, 0x0086_a2cc, 0x00ff_cf98)),
    (3.0, SkyColors::hex(0x0026_69c4, 0x005b_9be0, 0x00bb_dcf2)),
    (6.0, SkyColors::hex(0x001f_62c2, 0x004f_96e2, 0x00ac_d6f5)),
];

/// Colour of light from a lightning bolt.
const FLASH: Rgb = Rgb::hex(0x00c4_ccff);

const GREY_DAY: SkyColors = SkyColors::hex(0x0077_8391, 0x0093_9eaa, 0x00b4_bcc4);
const GREY_DUSK: SkyColors = SkyColors::hex(0x0039_4052, 0x0052_5566, 0x0083_7478);
const GREY_NIGHT: SkyColors = SkyColors::hex(0x000c_111b, 0x0014_1a27, 0x0020_2938);
const SNOW_DAY: SkyColors = SkyColors::hex(0x006d_7e95, 0x008a_9ab0, 0x00b4_c1d0);
const STORM_DAY: SkyColors = SkyColors::hex(0x001e_2433, 0x0035_3d4f, 0x005f_6a78);

/// Light that falls on the scene, worked out once per frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Light {
    pub sky: SkyColors,
    /// Air between the viewer and the far land.
    pub haze: Rgb,
    /// Colour that land and trees are seen in, where white is full daylight.
    pub ambient: Rgb,
    /// Colour of cloud sides that face the sun or moon.
    pub cloud_lit: Rgb,
    /// Colour of cloud undersides.
    pub cloud_shade: Rgb,
    /// 0 at night, 1 in full daylight.
    pub daylight: f32,
    /// How strong the sunrise or sunset is, from 0 to 1.
    pub glow: f32,
}

impl Light {
    pub(super) fn new(vista: &Vista) -> Self {
        let hours = vista.sun.hours_up;
        let daylight = ((hours + 0.9) / 1.9).clamp(0.0, 1.0);
        let overcast = vista.overcast();
        let glow = (1.0 - (hours - 0.1).abs() / 1.3).clamp(0.0, 1.0) * (1.0 - overcast * 0.85);
        let grey = grey_sky(vista, daylight);
        let sky = clear_sky(hours).mix(grey, overcast * 0.94);
        let ambient = Rgb::hex(0x0026_3354)
            .mix(Rgb::hex(0x00ff_fbf2), daylight)
            .mix(Rgb::hex(0x00c8_8a90), glow * 0.55)
            .mix(Rgb::hex(0x00d8_e2f2), overcast * daylight * 0.8)
            .scale(1.0 - overcast * 0.24 - if vista.storm { 0.22 } else { 0.0 });
        let flash = vista.strike.map_or(0.0, Strike::brightness);
        let sky = sky.lit_up(flash * 0.34);
        let ambient = ambient.screen(FLASH, flash * 0.55);
        Self {
            sky,
            // Against a low sun the land turns into a cool silhouette.
            haze: sky.horizon.mix(sky.zenith, 0.10 + glow * 0.42),
            ambient,
            cloud_lit: cloud_lit(vista, &sky, daylight, glow),
            cloud_shade: cloud_shade(vista, &sky, daylight, glow),
            daylight,
            glow,
        }
    }
}

/// The sky without clouds, by the hours that the sun has been up.
pub(super) fn clear_sky(hours: f32) -> SkyColors {
    let after = CLEAR_SKIES.partition_point(|(at, _)| *at <= hours);
    match (
        CLEAR_SKIES.get(after.wrapping_sub(1)),
        CLEAR_SKIES.get(after),
    ) {
        (Some((from, a)), Some((to, b))) => a.mix(*b, (hours - from) / (to - from)),
        (Some((_, only)), None) | (None, Some((_, only))) => *only,
        (None, None) => GREY_NIGHT,
    }
}

fn grey_sky(vista: &Vista, daylight: f32) -> SkyColors {
    let day = if vista.storm {
        STORM_DAY
    } else if vista.snow > 0.0 {
        SNOW_DAY
    } else {
        GREY_DAY.mix(STORM_DAY, vista.rain * 0.38)
    };
    // Two steps, so that dusk under cloud turns mauve before it turns black.
    if daylight > 0.5 {
        GREY_DUSK.mix(day, daylight * 2.0 - 1.0)
    } else {
        GREY_NIGHT.mix(GREY_DUSK, daylight * 2.0)
    }
}

fn cloud_lit(vista: &Vista, sky: &SkyColors, daylight: f32, glow: f32) -> Rgb {
    let moonlight = vista
        .moon
        .map_or(0.0, |moon| 1.0 - (moon.phase * 2.0 - 1.0).abs());
    let night = sky
        .horizon
        .mix(Rgb::hex(0x0093_a4cc), 0.16 + moonlight * 0.34);
    let day = if vista.storm {
        Rgb::hex(0x0071_7c8e)
    } else {
        Rgb::hex(0x00ff_ffff).mix(sky.horizon, vista.overcast() * 0.55)
    };
    night
        .mix(day, daylight)
        .mix(Rgb::hex(0x00ff_a873), glow * 0.72)
}

fn cloud_shade(vista: &Vista, sky: &SkyColors, daylight: f32, glow: f32) -> Rgb {
    let night = sky.zenith.mix(Rgb::hex(0x001b_2438), 0.7);
    let day = if vista.storm {
        Rgb::hex(0x001d_2230)
    } else {
        Rgb::hex(0x008a_9ab2)
            .mix(sky.middle, 0.25)
            .scale(1.0 - vista.rain * 0.3 - vista.overcast() * 0.12)
    };
    night
        .mix(day, daylight)
        .mix(Rgb::hex(0x0070_4a78), glow * 0.55)
}
