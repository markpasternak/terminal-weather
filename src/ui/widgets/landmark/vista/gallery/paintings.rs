//! What there is to know about a painting, and how one is chosen and opened. All of
//! them are in the public domain, `assets/gallery/README.md` says where they are
//! from.

use zune_jpeg::{JpegDecoder, zune_core::bytestream::ZCursor};

use super::collection::PAINTINGS;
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
    SnowyDay,
    SnowyNight,
    Fog,
}

#[derive(Debug)]
pub(super) struct Painting {
    pub credit: &'static str,
    pub file: &'static [u8],
    pub moods: &'static [Mood],
    /// How far down the sky goes, at even steps from the left edge to the right one.
    /// Clouds drift above it. Without it the sky stands still, as one with a
    /// rainbow or a moon should.
    pub skyline: &'static [f32],
    /// Water between two heights.
    pub water: Option<(f32, f32)>,
    /// How dark it already is, from 0 for full daylight to 1 for night.
    pub darkness: f32,
}

/// A painting for a mood. `turn` picks another one of those that fit.
pub(super) fn choose(mood: Mood, turn: u32) -> Option<&'static Painting> {
    let fitting = || PAINTINGS.iter().filter(|it| it.moods.contains(&mood));
    let count = fitting().count().max(1);
    fitting().nth(turn as usize % count)
}

impl Painting {
    /// Height of the skyline at a share of the width.
    pub(super) fn sky_ends(&self, x: f32) -> Option<f32> {
        let last = self.skyline.len().checked_sub(1)?;
        let at = x.clamp(0.0, 1.0) * last as f32;
        let left = at as usize;
        let (from, to) = (self.skyline[left], self.skyline[(left + 1).min(last)]);
        Some(from + (to - from) * at.fract())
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

    const MOODS: [Mood; 12] = [
        Mood::ClearDay,
        Mood::ClearNight,
        Mood::LowSun,
        Mood::BrokenClouds,
        Mood::Overcast,
        Mood::CloudyNight,
        Mood::RainyDay,
        Mood::RainyNight,
        Mood::Thunder,
        Mood::SnowyDay,
        Mood::SnowyNight,
        Mood::Fog,
    ];

    #[test]
    fn all_weather_has_paintings_for_some_days_in_a_row() {
        for mood in MOODS {
            let credits: Vec<_> = (0..3)
                .filter_map(|turn| choose(mood, turn))
                .map(|painting| {
                    assert!(painting.moods.contains(&mood), "{mood:?}");
                    painting.credit
                })
                .collect();
            assert_eq!(credits.len(), 3, "{mood:?}");
            assert!(
                credits[0] != credits[1] && credits[1] != credits[2] && credits[0] != credits[2]
            );
        }
    }

    #[test]
    fn every_painting_opens() {
        for painting in PAINTINGS {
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
        for painting in PAINTINGS {
            assert!(sources.contains(painting.credit), "{}", painting.credit);
        }
        assert_eq!(sources.matches("| CC0 |").count(), PAINTINGS.len());
    }

    #[test]
    fn skylines_run_from_left_to_right() {
        let fuji = &PAINTINGS[0];
        assert_eq!(fuji.sky_ends(0.0), Some(fuji.skyline[0]));
        assert_eq!(fuji.sky_ends(1.0), fuji.skyline.last().copied());
        assert_eq!(fuji.sky_ends(0.75), Some(0.0));
        let between = fuji.sky_ends(0.39).expect("a sky");
        assert!((0.48..0.78).contains(&between));
        let without = PAINTINGS.iter().find(|it| it.skyline.is_empty());
        assert_eq!(without.and_then(|it| it.sky_ends(0.5)), None);
        for painting in PAINTINGS {
            assert!(painting.skyline.iter().all(|y| (0.0..=1.0).contains(y)));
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
