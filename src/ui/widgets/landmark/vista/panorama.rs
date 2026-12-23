//! Scenes of different times side by side, over one skyline.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use std::cell::RefCell;

use chrono::{DateTime, Utc};
use ratatui::{buffer::Buffer, layout::Rect};

use super::{
    model::{Moment, Spot, Vista, sun_times},
    paint_backdrop, weather,
};
use crate::domain::weather::{
    DailyForecast, ForecastBundle, WeatherCategory, weather_code_to_category,
};
use crate::ui::animation::UiMotionContext;
use crate::ui::pixel::{PixelCanvas, Stage, noise::smoothstep};
use crate::ui::theme::{ColorCapability, Theme};

/// Steps per second. The panels with a panorama are for reading, so it moves
/// less often than the large scene.
const STEPS: f32 = 4.0;
/// Share of a scene in which it turns into the next one.
const SOFTNESS: f32 = 0.22;

/// Everything besides the scenes that decides what a panorama looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub theme: Theme,
    pub capability: ColorCapability,
    /// Which forecast the panel shows on top of the scenes.
    pub fetched_at: DateTime<Utc>,
    /// How much of the panorama shows, from 0 to 1.
    pub revealed: f32,
}

/// Keeps a drawn panorama until its clock, its look or the forecast moves on.
/// The frames in between copy its cells.
#[derive(Debug, Default)]
pub struct PanoramaCache(RefCell<Option<Drawn>>);

#[derive(Debug)]
struct Drawn {
    scenes: Vec<Vista>,
    look: Look,
    canvas: PixelCanvas,
    cells: Buffer,
}

impl PanoramaCache {
    /// Draws scenes from left to right. `finish` can paint on the canvas first.
    /// It must depend on nothing but the forecast and the look.
    pub fn draw(
        &self,
        scenes: Vec<Vista>,
        look: Look,
        area: Rect,
        buf: &mut Buffer,
        finish: impl FnOnce(&mut PixelCanvas),
    ) {
        let mut slot = self.0.borrow_mut();
        let earlier = slot.take().filter(|old| old.cells.area == area);
        let drawn = match earlier {
            Some(old) if old.scenes == scenes && old.look == look => old,
            old => Drawn::new(scenes, look, area, old.as_ref(), buf, finish),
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
        scenes: Vec<Vista>,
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
        let mut canvas = side_by_side(&scenes, size);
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
            scenes,
            look,
            canvas,
            cells,
        }
    }
}

/// One scene per day of the forecast.
#[must_use]
pub fn week_scenes(bundle: &ForecastBundle, motion: UiMotionContext) -> Vec<Vista> {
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
    bundle.daily.iter().enumerate().map(scene).collect()
}

fn in_steps(motion: UiMotionContext) -> UiMotionContext {
    UiMotionContext {
        elapsed_seconds: (motion.elapsed_seconds * STEPS).floor() / STEPS,
        ..motion
    }
}

fn side_by_side(scenes: &[Vista], stage: Stage) -> PixelCanvas {
    let mut canvas = PixelCanvas::on_stage(stage);
    let share = canvas.width() / scenes.len().max(1) as f32;
    let blend = share * SOFTNESS;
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
            revealed: 1.0,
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
            let scenes = week_scenes(&two_days(codes), motion(0.0));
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
            let scenes = week_scenes(&bundle, motion(seconds));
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
            ..look(&bundle)
        };
        assert_ne!(first, draw(0.6, faded));
        assert_eq!(draws.get(), 3);
    }
}
