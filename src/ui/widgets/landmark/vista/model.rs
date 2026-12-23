use chrono::{Datelike, Timelike};

use crate::domain::weather::{
    CurrentConditions, ForecastBundle, HourlyForecast, WeatherCategory, weather_code_to_category,
};
use crate::ui::animation::{UiMotionContext, stable_hash};
use crate::ui::particles::Strike;
use crate::ui::pixel::noise::smoothstep;
use crate::ui::widgets::landmark::moon::moon_phase;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Sun {
    /// Hours since sunrise or until sunset, whichever is less. Negative at
    /// night, when it counts the hours to the nearest daylight.
    pub hours_up: f32,
    /// Way across the sky from sunrise at 0 to sunset at 1.
    pub progress: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Moon {
    /// Way across the sky from moonrise at 0 to moonset at 1.
    pub progress: f32,
    pub phase: f32,
}

/// Share of the sky covered at each height, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CloudCover {
    pub total: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

/// Steps per second of the slow clock.
const SLOW_STEPS: f32 = 6.0;

/// What the scene shows, in plain numbers from 0 to 1 unless noted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vista {
    /// Clock for rain, snow and hail.
    pub(super) seconds: f32,
    /// Clock for everything behind them. It moves in small steps, so the frames
    /// in between can reuse the backdrop.
    pub(super) slow_seconds: f32,
    /// Stays the same for one place, so its skyline does too.
    pub(super) seed: u32,
    pub(super) southern: bool,
    pub(super) month: u32,
    pub(super) sun: Sun,
    pub(super) moon: Option<Moon>,
    pub(super) clouds: CloudCover,
    /// From -1 to 1, positive when it blows to the right.
    pub(super) wind: f32,
    pub(super) temperature_c: f32,
    pub(super) rain: f32,
    pub(super) snow: f32,
    pub(super) hail: f32,
    pub(super) fog: f32,
    pub(super) storm: bool,
    pub(super) strike: Option<Strike>,
    /// Share of particles to draw, lower with reduced motion.
    pub(super) density: f32,
    pub(super) animate: bool,
}

impl Vista {
    #[must_use]
    pub fn from_bundle(
        bundle: &ForecastBundle,
        motion: UiMotionContext,
        strike: Option<Strike>,
    ) -> Self {
        let current = &bundle.current;
        let category = weather_code_to_category(current.weather_code);
        let hour = local_hour(bundle);
        let (sunrise, sunset) = sun_times(bundle);
        let southern = bundle.location.latitude < 0.0;
        let date = bundle.hourly.first().map(|hour| hour.time.date());
        Self {
            seconds: motion.elapsed_seconds,
            slow_seconds: (motion.elapsed_seconds * SLOW_STEPS).floor() / SLOW_STEPS,
            seed: place_seed(bundle),
            southern,
            month: date.map_or(6, |date| date.month()),
            sun: sun_position(hour, sunrise, sunset, current.is_day),
            moon: date
                .filter(|_| !current.is_day)
                .and_then(|date| moon_position(hour, sunrise, sunset, moon_phase(date))),
            clouds: cloud_cover(current, bundle.hourly.first(), category),
            wind: wind_across(current),
            temperature_c: current.temperature_2m_c,
            rain: rain_strength(current, category),
            snow: snow_strength(current, category),
            hail: hail_strength(current.weather_code),
            fog: fog_strength(current, category),
            storm: category == WeatherCategory::Thunder,
            strike: strike.filter(|_| category == WeatherCategory::Thunder),
            density: if motion.animate {
                motion.motion_mode.particle_density_scale()
            } else {
                0.6
            },
            animate: motion.animate,
        }
    }

    /// Whether both scenes look the same apart from what falls through them.
    pub(super) fn same_backdrop(&self, other: &Self) -> bool {
        *self
            == Self {
                seconds: self.seconds,
                ..*other
            }
    }

    /// How much snow or frost lies on the ground.
    pub(super) fn snow_cover(&self) -> f32 {
        let frost = smoothstep(-1.0, -7.0, self.temperature_c) * 0.65;
        frost.max(if self.snow > 0.0 { 0.95 } else { 0.0 })
    }

    /// Share of the sky where neither the sun nor the stars get through.
    pub(super) fn overcast(&self) -> f32 {
        smoothstep(0.55, 0.95, self.clouds.total).max(self.fog * 0.9)
    }
}

/// The forecast only knows hail as part of a thunderstorm.
fn hail_strength(weather_code: u8) -> f32 {
    match weather_code {
        96 => 0.5,
        99 => 1.0,
        _ => 0.0,
    }
}

/// The hour of day at the place, with minutes as a fraction.
#[allow(clippy::cast_precision_loss)]
fn local_hour(bundle: &ForecastBundle) -> f32 {
    let minute = bundle.fetched_at.minute() as f32 / 60.0;
    bundle
        .hourly
        .first()
        .map_or(12.0, |hour| hour.time.hour() as f32 + minute)
}

#[allow(clippy::cast_precision_loss)]
fn sun_times(bundle: &ForecastBundle) -> (f32, f32) {
    let hours = |time: chrono::NaiveDateTime| time.hour() as f32 + time.minute() as f32 / 60.0;
    bundle
        .daily
        .first()
        .and_then(|day| Some((hours(day.sunrise?), hours(day.sunset?))))
        .filter(|(sunrise, sunset)| sunrise < sunset)
        .unwrap_or((6.0, 18.0))
}

/// The forecast decides whether it is day. The clock only says how far along,
/// so the scene never disagrees with the rest of the screen.
fn sun_position(hour: f32, sunrise: f32, sunset: f32, is_day: bool) -> Sun {
    let since_rise = hour - sunrise;
    let until_set = sunset - hour;
    let hours_up = since_rise.min(until_set);
    let hours_up = if hours_up < 0.0 {
        // After midnight the next sunrise is closer than the last sunset.
        -(-hours_up).min(24.0 + hours_up)
    } else {
        hours_up
    };
    Sun {
        hours_up: if is_day {
            hours_up.max(0.15)
        } else {
            hours_up.min(-0.15)
        },
        progress: (since_rise / (sunset - sunrise)).clamp(0.0, 1.0),
    }
}

/// The moon trails the sun by its phase: a new moon crosses the sky with it, a
/// full moon rises as it sets.
fn moon_position(hour: f32, sunrise: f32, sunset: f32, phase: f32) -> Option<Moon> {
    const HOURS_UP: f32 = 12.4;
    let noon = f32::midpoint(sunrise, sunset);
    let rises = noon + phase * 24.0 - HOURS_UP / 2.0;
    let progress = (hour - rises).rem_euclid(24.0) / HOURS_UP;
    // A sliver this close to the sun cannot be seen.
    let visible = progress <= 1.0 && (0.04..=0.96).contains(&phase);
    visible.then_some(Moon { progress, phase })
}

fn cloud_cover(
    current: &CurrentConditions,
    hour: Option<&HourlyForecast>,
    category: WeatherCategory,
) -> CloudCover {
    let share = |value: Option<f32>, fallback: f32| {
        value.map_or(fallback, |percent| (percent / 100.0).clamp(0.0, 1.0))
    };
    let wet = matches!(
        category,
        WeatherCategory::Rain | WeatherCategory::Snow | WeatherCategory::Thunder
    );
    // Rain and snow need a cloud to fall from, whatever the hourly mean says.
    let floor = if wet { 0.7 } else { 0.0 };
    let total = share(Some(current.cloud_cover), 0.0).max(floor);
    // The layers come from the hourly forecast. Together they should not look
    // thicker than the cover measured now.
    let layer = |value: Option<f32>, fallback: f32| share(value, fallback).min(total);
    CloudCover {
        total,
        low: layer(hour.and_then(|h| h.cloud_cover_low), total * 0.7).max(floor),
        mid: layer(hour.and_then(|h| h.cloud_cover_mid), total * 0.6),
        high: layer(hour.and_then(|h| h.cloud_cover_high), total * 0.6),
    }
}

/// Wind comes *from* its direction, so a westerly blows to the right.
fn wind_across(current: &CurrentConditions) -> f32 {
    let strength = (current.wind_speed_10m / 50.0).clamp(0.05, 1.0);
    let across = -current.wind_direction_10m.to_radians().sin();
    // Wind straight towards or away still moves clouds a little.
    strength
        * if across.abs() < 0.35 {
            0.35_f32.copysign(across)
        } else {
            across
        }
}

fn rain_strength(current: &CurrentConditions, category: WeatherCategory) -> f32 {
    match category {
        WeatherCategory::Rain => (0.25 + current.precipitation_mm / 6.0).clamp(0.25, 1.0),
        WeatherCategory::Thunder => (0.55 + current.precipitation_mm / 12.0).clamp(0.55, 1.0),
        _ => 0.0,
    }
}

fn snow_strength(current: &CurrentConditions, category: WeatherCategory) -> f32 {
    if category == WeatherCategory::Snow {
        (0.35 + current.precipitation_mm / 4.0).clamp(0.35, 1.0)
    } else {
        0.0
    }
}

fn fog_strength(current: &CurrentConditions, category: WeatherCategory) -> f32 {
    let murk = smoothstep(6_000.0, 300.0, current.visibility_m);
    if category == WeatherCategory::Fog {
        murk.max(0.6)
    } else {
        murk * 0.6
    }
}

#[allow(clippy::cast_possible_truncation)]
fn place_seed(bundle: &ForecastBundle) -> u32 {
    let tenth = |degrees: f64| (degrees * 10.0).round() as i32;
    let place = (
        tenth(bundle.location.latitude),
        tenth(bundle.location.longitude),
    );
    (stable_hash(&place) >> 32) as u32
}
