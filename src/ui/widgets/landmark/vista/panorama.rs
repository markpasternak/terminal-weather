//! Scenes of different times side by side, over one skyline.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use std::cell::RefCell;

use chrono::{DateTime, Timelike, Utc};
use ratatui::{buffer::Buffer, layout::Rect};

use super::{
    model::{Moment, Spot, Vista, sun_times},
    paint_backdrop, weather,
};
use crate::domain::weather::{
    DailyForecast, ForecastBundle, HourlyForecast, WeatherCategory, weather_code_to_category,
};
use crate::ui::animation::UiMotionContext;
use crate::ui::pixel::{PixelCanvas, Stage, noise::smoothstep};
use crate::ui::theme::{ColorCapability, Theme};

/// Steps per second. The panels with a panorama are for reading, so it moves
/// less often than the large scene.
const STEPS: f32 = 4.0;

/// Scenes from left to right, all of the same width.
#[derive(Debug, Clone, PartialEq)]
pub struct Panorama {
    scenes: Vec<Vista>,
    /// Share of a scene in which it turns into the next one.
    softness: f32,
}

/// Everything besides the scenes that decides what a panorama looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub theme: Theme,
    pub capability: ColorCapability,
    /// The forecast that the panel draws on top of the scenes.
    pub fetched_at: DateTime<Utc>,
    /// The first part of the forecast on screen.
    pub first: usize,
    /// How much of the panorama shows, from 0 to 1.
    pub revealed: f32,
    /// How colourful it is, from 0 to 1.
    pub saturation: f32,
}

/// Keeps a drawn panorama until its clock, its look or the forecast moves on.
/// The frames in between copy its cells.
#[derive(Debug, Default)]
pub struct PanoramaCache(RefCell<Option<Drawn>>);

#[derive(Debug)]
struct Drawn {
    panorama: Panorama,
    look: Look,
    canvas: PixelCanvas,
    cells: Buffer,
}

impl PanoramaCache {
    /// Draws scenes from left to right. `finish` can paint on the canvas first.
    /// It must depend on nothing but the forecast and the look.
    pub fn draw(
        &self,
        panorama: Panorama,
        look: Look,
        area: Rect,
        buf: &mut Buffer,
        finish: impl FnOnce(&mut PixelCanvas),
    ) {
        let mut slot = self.0.borrow_mut();
        let earlier = slot.take().filter(|old| old.cells.area == area);
        let drawn = match earlier {
            Some(old) if old.panorama == panorama && old.look == look => old,
            old => Drawn::new(panorama, look, area, old.as_ref(), buf, finish),
        };
        for position in area.positions() {
            if let (Some(to), Some(from)) = (buf.cell_mut(position), drawn.cells.cell(position)) {
                to.clone_from(from);
            }
        }
        *slot = Some(drawn);
    }
}

impl Drawn {
    fn new(
        panorama: Panorama,
        look: Look,
        area: Rect,
        earlier: Option<&Self>,
        behind: &Buffer,
        finish: impl FnOnce(&mut PixelCanvas),
    ) -> Self {
        let size = Stage {
            margin: 0,
            columns: area.width,
            rows: area.height,
        };
        let mut canvas = side_by_side(&panorama, size);
        if let Some(earlier) = earlier {
            canvas.settle(&earlier.canvas);
        }
        let mut finished = canvas.clone();
        finish(&mut finished);
        let mut cells = Buffer::empty(area);
        for position in area.positions() {
            if let (Some(to), Some(from)) = (cells.cell_mut(position), behind.cell(position)) {
                to.clone_from(from);
            }
        }
        finished.render(area, &mut cells, look.capability, |_, _| look.revealed);
        Self {
            panorama,
            look,
            canvas,
            cells,
        }
    }
}

/// One scene per day of the forecast.
#[must_use]
pub fn week(bundle: &ForecastBundle, motion: UiMotionContext) -> Panorama {
    let motion = in_steps(motion);
    let days = bundle.daily.len() as f32;
    let scene = |(index, day): (usize, &DailyForecast)| Vista {
        stand: Some(Spot {
            // Left of the warmest hour, which has a label.
            across: (index as f32 + 0.30) / days,
            down: 0.28,
        }),
        ..Vista::at_moment(bundle, &middle_of(day, bundle), motion)
    };
    Panorama {
        scenes: bundle.daily.iter().enumerate().map(scene).collect(),
        softness: 0.22,
    }
}

/// One scene per hour, from `first` onwards. The sun rises, stands high and
/// sets where its hours are, and the moon stands over the middle of the night.
#[must_use]
pub fn hours(
    bundle: &ForecastBundle,
    first: usize,
    count: usize,
    motion: UiMotionContext,
) -> Panorama {
    let motion = in_steps(motion);
    let scene = |(index, hour): (usize, &HourlyForecast)| {
        let moment = at_hour(hour, bundle);
        let (hours_away, down) = light_overhead(&moment);
        Vista {
            stand: Some(Spot {
                across: (index as f32 + 0.5 + hours_away) / count as f32,
                down,
            }),
            ..Vista::at_moment(bundle, &moment, motion)
        }
    };
    let hours = bundle.hourly.iter().skip(first).take(count);
    Panorama {
        scenes: hours.enumerate().map(scene).collect(),
        softness: 1.0,
    }
}

/// Separate scenes for single hours, given by index and weather code.
#[must_use]
pub fn cards(
    bundle: &ForecastBundle,
    picks: impl ExactSizeIterator<Item = (usize, u8)>,
    motion: UiMotionContext,
) -> Panorama {
    let motion = in_steps(motion);
    let count = picks.len() as f32;
    let scene = |(index, (hour, code)): (usize, (usize, u8))| {
        let moment = Moment {
            code,
            ..at_hour(bundle.hourly.get(hour)?, bundle)
        };
        Some(Vista {
            // The left of a card has the text.
            stand: Some(Spot {
                across: (index as f32 + 0.80) / count,
                down: light_overhead(&moment).1,
            }),
            ..Vista::at_moment(bundle, &moment, motion)
        })
    };
    Panorama {
        scenes: picks.enumerate().filter_map(scene).collect(),
        softness: 0.0,
    }
}

/// Hours from a moment to where the sun or the moon stands, and its height in
/// shares of the sky from the top.
fn light_overhead(moment: &Moment) -> (f32, f32) {
    const NEAR_HORIZON: f32 = 1.5;
    let (sunrise, sunset) = (moment.sunrise, moment.sunset);
    let noon = f32::midpoint(sunrise, sunset);
    let target = if (moment.hour - sunrise).abs() < NEAR_HORIZON {
        (sunrise, 0.80)
    } else if (moment.hour - sunset).abs() < NEAR_HORIZON {
        (sunset, 0.80)
    } else if moment.is_day {
        (noon, 0.30)
    } else if moment.hour > noon {
        (noon + 12.0, 0.34)
    } else {
        (noon - 12.0, 0.34)
    };
    (target.0 - moment.hour, target.1)
}

fn at_hour(hour: &HourlyForecast, bundle: &ForecastBundle) -> Moment {
    let (sunrise, sunset) = sun_times(bundle, Some(hour.time.date()));
    let time = hour.time.hour() as f32;
    Moment {
        date: Some(hour.time.date()),
        hour: time,
        is_day: hour
            .is_day
            .unwrap_or_else(|| (sunrise..sunset).contains(&time)),
        code: hour.weather_code.unwrap_or(bundle.current.weather_code),
        temperature_c: hour
            .temperature_2m_c
            .unwrap_or(bundle.current.temperature_2m_c),
        precipitation_mm: hour.precipitation_mm.unwrap_or(0.0),
        visibility_m: hour.visibility_m.unwrap_or(24_000.0),
        clouds: [
            hour.cloud_cover,
            hour.cloud_cover_low,
            hour.cloud_cover_mid,
            hour.cloud_cover_high,
        ],
        // The clouds of all hours drift together, or they would tear apart.
        wind_speed: bundle.current.wind_speed_10m,
        wind_direction: bundle.current.wind_direction_10m,
        sunrise,
        sunset,
    }
}

fn in_steps(motion: UiMotionContext) -> UiMotionContext {
    UiMotionContext {
        elapsed_seconds: (motion.elapsed_seconds * STEPS).floor() / STEPS,
        ..motion
    }
}

fn side_by_side(panorama: &Panorama, stage: Stage) -> PixelCanvas {
    let mut canvas = PixelCanvas::on_stage(stage);
    let scenes = &panorama.scenes;
    let share = canvas.width() / scenes.len().max(1) as f32;
    let blend = share * panorama.softness;
    for (index, scene) in scenes.iter().enumerate() {
        let start = share * index as f32;
        // Every scene covers the edge of the one before it.
        let first = if index == 0 {
            0.0
        } else {
            (start - blend / 2.0).floor()
        };
        let last = (start + share + blend / 2.0).ceil().min(canvas.width());
        let window = PixelCanvas::window(stage, first as i32, (last - first) as u16);
        let mut window = paint_backdrop(scene, window);
        weather::paint_falling(&mut window, scene);
        canvas.overlay(&window, |x| {
            if index == 0 {
                1.0
            } else {
                smoothstep(start - blend / 2.0, start + blend / 2.0, x)
            }
        });
    }
    canvas
}

/// The weather of a day, seen in the late morning.
fn middle_of(day: &DailyForecast, bundle: &ForecastBundle) -> Moment {
    let (sunrise, sunset) = sun_times(bundle, Some(day.date));
    let code = day.weather_code.unwrap_or(3);
    let category = weather_code_to_category(code);
    let wet_hours = day.precipitation_hours.unwrap_or(4.0).max(1.0);
    let low = day.temperature_min_c.or(day.temperature_max_c);
    let high = day.temperature_max_c.or(low);
    Moment {
        date: Some(day.date),
        hour: sunrise + (sunset - sunrise) * 0.42,
        is_day: true,
        code,
        temperature_c: high
            .zip(low)
            .map_or(10.0, |(high, low)| high * 0.7 + low * 0.3),
        precipitation_mm: day.precipitation_sum_mm.unwrap_or(0.0) / wet_hours,
        visibility_m: if category == WeatherCategory::Fog {
            800.0
        } else {
            24_000.0
        },
        clouds: [Some(cloud_percent(code, category)), None, None, None],
        // The clouds of all days drift together, or they would tear apart.
        wind_speed: bundle.current.wind_speed_10m,
        wind_direction: bundle.current.wind_direction_10m,
        sunrise,
        sunset,
    }
}

fn cloud_percent(code: u8, category: WeatherCategory) -> f32 {
    match (code, category) {
        (0, _) => 6.0,
        (1, _) => 26.0,
        (2, _) => 52.0,
        (_, WeatherCategory::Fog) => 70.0,
        _ => 94.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::state::AppState,
        test_support::{sample_bundle, state_test_cli},
        ui::{
            pixel::canvas::Point, theme::resolved_theme, widgets::landmark::vista::tests::motion,
        },
    };

    const AREA: Rect = Rect::new(0, 0, 60, 8);

    fn two_days(codes: [u8; 2]) -> ForecastBundle {
        let mut bundle = sample_bundle();
        let first = bundle.daily[0].clone();
        bundle.daily = codes
            .into_iter()
            .map(|code| DailyForecast {
                weather_code: Some(code),
                ..first.clone()
            })
            .collect();
        bundle
    }

    fn look(bundle: &ForecastBundle) -> Look {
        Look {
            theme: resolved_theme(&AppState::new(&state_test_cli())),
            capability: ColorCapability::TrueColor,
            fetched_at: bundle.fetched_at,
            first: 0,
            revealed: 1.0,
            saturation: 1.0,
        }
    }

    #[test]
    fn every_day_brings_its_own_weather() {
        let stage = Stage {
            margin: 0,
            columns: AREA.width,
            rows: AREA.height,
        };
        let sky = |codes, x| {
            let scenes = week(&two_days(codes), motion(0.0));
            side_by_side(&scenes, stage).sample(Point { x, y: 1.5 })
        };
        // The second day changes the right half and leaves the left as it was.
        assert_eq!(sky([0, 0], 20.0), sky([0, 95], 20.0));
        assert!(sky([0, 0], 50.0).luma() > sky([0, 95], 50.0).luma() + 10.0);
    }

    #[test]
    fn cells_are_kept_until_something_changes() {
        let cache = PanoramaCache::default();
        let bundle = two_days([3, 61]);
        let draws = std::cell::Cell::new(0);
        let draw = |seconds, look| {
            let mut buf = Buffer::empty(AREA);
            let scenes = week(&bundle, motion(seconds));
            cache.draw(scenes, look, AREA, &mut buf, |_| draws.set(draws.get() + 1));
            buf
        };
        let first = draw(0.0, look(&bundle));
        assert_eq!(first, draw(0.1, look(&bundle)));
        assert_eq!(draws.get(), 1);
        draw(0.6, look(&bundle));
        assert_eq!(draws.get(), 2);
        let faded = Look {
            revealed: 0.5,
            saturation: 1.0,
            ..look(&bundle)
        };
        assert_ne!(first, draw(0.6, faded));
        assert_eq!(draws.get(), 3);
    }

    #[test]
    fn the_sun_and_the_moon_stand_over_their_hours() {
        let at = |hour: f32| {
            let bundle = sample_bundle();
            let hourly = bundle.hourly[0].clone();
            let moment = Moment {
                hour,
                is_day: (6.0..20.0).contains(&hour),
                sunrise: 6.0,
                sunset: 20.0,
                ..at_hour(&hourly, &bundle)
            };
            light_overhead(&moment)
        };
        assert_eq!(at(10.0), (3.0, 0.30), "noon is three hours ahead");
        assert_eq!(at(17.0), (-4.0, 0.30));
        assert_eq!(at(20.5), (-0.5, 0.80), "the sun has just set");
        assert_eq!(at(23.0), (2.0, 0.34), "the night is half over at one");
        assert_eq!(at(3.0), (-2.0, 0.34));
    }
}
