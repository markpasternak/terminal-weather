//! The paintings and prints, and the weather that each of them goes with. All of
//! them are in the public domain, `assets/gallery/README.md` says where they are
//! from.

use zune_jpeg::{JpegDecoder, zune_core::bytestream::ZCursor};

use crate::ui::pixel::Rgb;

/// What the sky looks like, as far as a painting can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mood {
    ClearDay,
    ClearNight,
    /// The sun is close to the horizon.
    LowSun,
    BrokenClouds,
    Overcast,
    CloudyNight,
    RainyDay,
    RainyNight,
    Thunder,
    Snow,
    Fog,
}

/// A point in shares of the width and the height of a painting.
type Spot = (f32, f32);

#[derive(Debug)]
pub(super) struct Painting {
    pub credit: &'static str,
    file: &'static [u8],
    pub moods: &'static [Mood],
    /// Where the sky ends, from left to right. Clouds drift above it. Without it
    /// the sky stands still, as one with a rainbow or a moon should.
    pub skyline: &'static [Spot],
    /// Water between two heights.
    pub water: Option<(f32, f32)>,
    /// How dark it already is, from 0 for full daylight to 1 for night.
    pub darkness: f32,
}

const FLAT: &[Spot] = &[(0.0, 0.67)];

/// Declares a painting with its file from `assets/gallery`.
macro_rules! painting {
    ($file:literal, $credit:literal, $moods:expr, $skyline:expr, $water:expr, $darkness:expr) => {
        Painting {
            credit: $credit,
            file: include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/gallery/",
                $file,
                ".jpg"
            )),
            moods: &$moods,
            skyline: $skyline,
            water: $water,
            darkness: $darkness,
        }
    };
}

pub(super) static PAINTINGS: [Painting; 16] = [
    painting!(
        "clear-sky",
        "Hokusai, South Wind, Clear Sky, ca. 1830–32",
        [Mood::ClearDay],
        &[
            (0.0, 0.95),
            (0.28, 0.78),
            (0.5, 0.48),
            (0.62, 0.22),
            (0.7, 0.0),
            (0.8, 0.0),
            (0.9, 0.22),
            (1.0, 0.45)
        ],
        None,
        0.0
    ),
    painting!(
        "seba",
        "Hiroshige, Seba, ca. 1835–38",
        [Mood::ClearNight],
        &[],
        Some((0.86, 1.0)),
        0.55
    ),
    painting!(
        "moonlight",
        "Joseph Vernet, Moonlight, 18th century",
        [Mood::ClearNight, Mood::CloudyNight],
        &[],
        Some((0.78, 1.0)),
        1.0
    ),
    painting!(
        "twilight",
        "Frederic Edwin Church, Twilight in the Wilderness, 1860",
        [Mood::LowSun],
        &[
            (0.0, 0.5),
            (0.1, 0.6),
            (0.35, 0.72),
            (0.68, 0.74),
            (0.76, 0.2),
            (0.8, 0.0),
            (1.0, 0.0)
        ],
        None,
        0.8
    ),
    painting!(
        "sunset-sky",
        "John Frederick Kensett, Sunset Sky, 1872",
        [Mood::LowSun],
        &[(0.0, 0.5)],
        Some((0.77, 1.0)),
        0.3
    ),
    painting!(
        "mist-at-sunset",
        "Sanford Robinson Gifford, Mist Rising at Sunset, ca. 1861",
        [Mood::LowSun],
        &[
            (0.0, 0.5),
            (0.2, 0.53),
            (0.32, 0.6),
            (0.4, 0.56),
            (0.55, 0.58),
            (0.7, 0.55),
            (1.0, 0.5)
        ],
        None,
        0.6
    ),
    painting!(
        "cloud-study",
        "John Constable, Cloud Study, 1830–35",
        [Mood::BrokenClouds],
        &[(0.0, 0.92)],
        None,
        0.0
    ),
    painting!(
        "storm",
        "George Inness, The Storm, 1876",
        [Mood::Overcast, Mood::CloudyNight],
        &[
            (0.0, 0.74),
            (0.3, 0.76),
            (0.47, 0.72),
            (0.5, 0.64),
            (0.76, 0.64),
            (0.82, 0.73),
            (1.0, 0.75)
        ],
        None,
        0.1
    ),
    painting!(
        "breaking-storm",
        "Winslow Homer, Breaking Storm, Coast of Maine, 1894",
        [Mood::Overcast],
        FLAT,
        Some((0.69, 0.95)),
        0.0
    ),
    painting!(
        "sunshower",
        "Hiroshige, Sunshower at Nihonbashi, 1833–34",
        [Mood::RainyDay],
        &[],
        None,
        0.0
    ),
    painting!(
        "april-shower",
        "William Turner of Oxford, An April Shower, 1842",
        [Mood::RainyDay],
        &[],
        Some((0.8, 1.0)),
        0.0
    ),
    painting!(
        "night-rain",
        "Hiroshige, Night Rain at Karasaki, ca. 1835",
        [Mood::RainyDay, Mood::RainyNight],
        &[],
        Some((0.76, 1.0)),
        0.3
    ),
    painting!(
        "thunder-storm",
        "Martin Johnson Heade, Approaching Thunder Storm, 1859",
        [Mood::Thunder],
        &[(0.0, 0.56), (1.0, 0.53)],
        Some((0.72, 0.9)),
        0.6
    ),
    painting!(
        "storm-below-fuji",
        "Hokusai, Storm below Mount Fuji, ca. 1830–32",
        [Mood::Thunder],
        &[],
        None,
        0.1
    ),
    painting!(
        "snowy-evening",
        "Hiroshige, A Snowy Evening at Kanbara, ca. 1833–34",
        [Mood::Snow],
        &[],
        None,
        0.4
    ),
    painting!(
        "morning-mist",
        "Hiroshige, Mishima: Morning Mist, ca. 1833–34",
        [Mood::Fog],
        &[],
        None,
        0.0
    ),
];

/// A painting for a mood. `turn` picks another one of those that fit.
pub(super) fn choose(mood: Mood, turn: u32) -> Option<&'static Painting> {
    let fitting = || PAINTINGS.iter().filter(|it| it.moods.contains(&mood));
    let count = fitting().count().max(1);
    fitting().nth(turn as usize % count)
}

impl Painting {
    /// Height of the skyline at a share of the width.
    pub(super) fn sky_ends(&self, x: f32) -> Option<f32> {
        let after = self.skyline.partition_point(|(at, _)| *at <= x);
        let left = self.skyline.get(after.wrapping_sub(1));
        let right = self.skyline.get(after);
        match (left, right) {
            (Some((from, a)), Some((to, b))) => Some(a + (b - a) * (x - from) / (to - from)),
            (Some((_, only)), None) | (None, Some((_, only))) => Some(*only),
            (None, None) => None,
        }
    }

    /// `None` if the file cannot be read.
    pub(super) fn open(&self) -> Option<Picture> {
        let mut decoder = JpegDecoder::new(ZCursor::new(self.file));
        let bytes = decoder.decode().ok()?;
        let (width, height) = decoder.dimensions()?;
        let colors: Vec<_> = bytes
            .chunks_exact(3)
            .map(|rgb| Rgb {
                r: f32::from(rgb[0]),
                g: f32::from(rgb[1]),
                b: f32::from(rgb[2]),
            })
            .collect();
        (width > 0 && colors.len() == width * height).then_some(Picture {
            width,
            height,
            colors,
        })
    }
}

#[derive(Debug)]
pub(super) struct Picture {
    pub width: usize,
    pub height: usize,
    /// Row by row, from the top.
    pub colors: Vec<Rgb>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOODS: [Mood; 11] = [
        Mood::ClearDay,
        Mood::ClearNight,
        Mood::LowSun,
        Mood::BrokenClouds,
        Mood::Overcast,
        Mood::CloudyNight,
        Mood::RainyDay,
        Mood::RainyNight,
        Mood::Thunder,
        Mood::Snow,
        Mood::Fog,
    ];

    #[test]
    fn there_is_a_painting_for_all_weather() {
        for mood in MOODS {
            for turn in 0..5 {
                let painting = choose(mood, turn).expect("a painting");
                assert!(painting.moods.contains(&mood), "{mood:?} {turn}");
            }
        }
    }

    #[test]
    fn every_painting_opens() {
        for painting in &PAINTINGS {
            let picture = painting.open().expect(painting.credit);
            assert_eq!((picture.width, picture.height), (576, 252));
            let light = picture
                .colors
                .iter()
                .map(|it| it.luma())
                .fold(0.0, f32::max);
            assert!(light > 40.0, "{} is black", painting.credit);
        }
    }

    #[test]
    fn every_painting_is_credited_where_its_source_stands() {
        let sources = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/gallery/README.md"
        ));
        for painting in &PAINTINGS {
            assert!(sources.contains(painting.credit), "{}", painting.credit);
        }
        assert_eq!(sources.matches("| CC0 |").count(), PAINTINGS.len());
    }

    #[test]
    fn skylines_run_from_left_to_right() {
        let fuji = &PAINTINGS[0];
        assert_eq!(fuji.sky_ends(0.0), Some(0.95));
        assert_eq!(fuji.sky_ends(0.75), Some(0.0));
        let between = fuji.sky_ends(0.39).expect("a sky");
        assert!((0.48..0.78).contains(&between));
        assert_eq!(PAINTINGS[1].sky_ends(0.5), None);
        for painting in &PAINTINGS {
            assert!(painting.skyline.is_sorted_by_key(|(x, _)| *x));
        }
    }

    #[test]
    fn broken_files_are_no_painting() {
        let broken = Painting {
            file: &[0xff, 0xd8, 1, 2, 3],
            credit: "",
            moods: &[],
            skyline: &[],
            water: None,
            darkness: 0.0,
        };
        assert!(broken.open().is_none());
    }
}
