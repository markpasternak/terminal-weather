use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, Timelike, Utc};

use super::dome::hours_up;
use crate::domain::weather::{ForecastBundle, Location, WeatherCategory, weather_code_to_category};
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
    /// Where the sun or the moon stands, if not on its way across the scene.
    pub(super) stand: Option<Spot>,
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

/// A fixed place for the sun or the moon, in shares of the stage width and of
/// the sky from the top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Spot {
    pub across: f32,
    pub down: f32,
}

/// The weather at one time, from whichever part of the forecast knows it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Moment {
    pub date: Option<NaiveDate>,
    /// Hour of day, with minutes as a fraction.
    pub hour: f32,
    pub is_day: bool,
    pub code: u8,
    pub temperature_c: f32,
    pub precipitation_mm: f32,
    pub visibility_m: f32,
    /// Cloud cover in percent: total, low, middle and high.
    pub clouds: [Option<f32>; 4],
    pub wind_speed: f32,
    pub wind_direction: f32,
    pub sunrise: f32,
    pub sunset: f32,
}

impl Moment {
    #[allow(clippy::cast_precision_loss)]
    fn now(bundle: &ForecastBundle) -> Self {
        let current = &bundle.current;
        let hour = bundle.hourly.first();
        let date = hour.map(|hour| hour.time.date());
        let (sunrise, sunset) = sun_times(bundle, date);
        Self {
            date,
            hour: bundle
                .local_now()
                .map_or(12.0, |now| now.hour() as f32 + now.minute() as f32 / 60.0),
            is_day: current.is_day,
            code: current.weather_code,
            temperature_c: current.temperature_2m_c,
            precipitation_mm: current.precipitation_mm,
            visibility_m: current.visibility_m,
            clouds: [
                Some(current.cloud_cover),
                hour.and_then(|hour| hour.cloud_cover_low),
                hour.and_then(|hour| hour.cloud_cover_mid),
                hour.and_then(|hour| hour.cloud_cover_high),
            ],
            wind_speed: current.wind_speed_10m,
            wind_direction: current.wind_direction_10m,
            sunrise,
            sunset,
        }
    }

    fn category(&self) -> WeatherCategory {
        weather_code_to_category(self.code)
    }
}

impl Vista {
    /// The scene right now.
    #[must_use]
    pub fn from_bundle(
        bundle: &ForecastBundle,
        motion: UiMotionContext,
        strike: Option<Strike>,
    ) -> Self {
        let moment = Moment::now(bundle);
        let storm = moment.category() == WeatherCategory::Thunder;
        Self {
            strike: strike.filter(|_| storm),
            ..Self::at_moment(bundle, &moment, motion)
        }
    }

    /// A calm morning at no place in particular, for when there is no forecast to
    /// draw. The sun comes up as `progress` goes from 0 to 1.
    #[must_use]
    pub fn daybreak(motion: UiMotionContext, progress: f32) -> Self {
        let hours_up = -1.7 + progress * 2.5;
        let clouds = CloudCover {
            total: 0.34,
            low: 0.18,
            mid: 0.30,
            high: 0.42,
        };
        Self {
            sun: Sun {
                hours_up,
                progress: 0.5,
            },
            stand: Some(Spot {
                across: 0.5,
                down: 1.12 - progress * 0.42,
            }),
            clouds,
            ..Self::nowhere(motion)
        }
    }

    /// A foggy evening, for when the forecast cannot be reached.
    #[must_use]
    pub fn murk(motion: UiMotionContext) -> Self {
        Self {
            fog: 0.55,
            clouds: CloudCover {
                total: 0.9,
                low: 0.8,
                mid: 0.6,
                high: 0.4,
            },
            ..Self::nowhere(motion)
        }
    }

    /// The sky over a place right now, for when only its position is known.
    #[must_use]
    pub fn clear_above(location: &Location, now: DateTime<Utc>, motion: UiMotionContext) -> Self {
        let hours_up = hours_up(location, now);
        Self {
            sun: Sun {
                hours_up,
                progress: 0.5,
            },
            stand: (hours_up > -0.5).then_some(Spot {
                across: 0.68,
                down: (0.9 - hours_up * 0.2).max(0.3),
            }),
            clouds: cloud_cover([None; 4], WeatherCategory::Clear),
            ..Self::nowhere(motion)
        }
    }

    fn nowhere(motion: UiMotionContext) -> Self {
        Self {
            seconds: motion.elapsed_seconds,
            slow_seconds: slow_clock(motion.elapsed_seconds),
            seed: 0x7E44_A1D0,
            southern: false,
            month: 6,
            sun: Sun {
                hours_up: -0.9,
                progress: 1.0,
            },
            moon: None,
            stand: None,
            clouds: cloud_cover([None; 4], WeatherCategory::Clear),
            wind: 0.18,
            temperature_c: 12.0,
            rain: 0.0,
            snow: 0.0,
            hail: 0.0,
            fog: 0.0,
            storm: false,
            strike: None,
            density: 1.0,
            animate: motion.animate,
        }
    }

    pub(super) fn at_moment(
        bundle: &ForecastBundle,
        moment: &Moment,
        motion: UiMotionContext,
    ) -> Self {
        let category = moment.category();
        let (hour, sunrise, sunset) = (moment.hour, moment.sunrise, moment.sunset);
        Self {
            seconds: motion.elapsed_seconds,
            slow_seconds: slow_clock(motion.elapsed_seconds),
            seed: place_seed(bundle),
            southern: bundle.location.latitude < 0.0,
            month: moment.date.map_or(6, |date| date.month()),
            sun: sun_position(hour, sunrise, sunset, moment.is_day),
            moon: moment
                .date
                .filter(|_| !moment.is_day)
                .and_then(|date| moon_position(hour, sunrise, sunset, moon_phase(date))),
            stand: None,
            clouds: cloud_cover(moment.clouds, category),
            wind: wind_across(moment),
            temperature_c: moment.temperature_c,
            rain: rain_strength(moment.precipitation_mm, category),
            snow: snow_strength(moment.precipitation_mm, category),
            hail: hail_strength(moment.code),
            fog: fog_strength(moment.visibility_m, category),
            storm: category == WeatherCategory::Thunder,
            strike: None,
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

fn slow_clock(seconds: f32) -> f32 {
    (seconds * SLOW_STEPS).floor() / SLOW_STEPS
}

/// The forecast only knows hail as part of a thunderstorm.
fn hail_strength(weather_code: u8) -> f32 {
    match weather_code {
        96 => 0.5,
        99 => 1.0,
        _ => 0.0,
    }
}

/// Hours of sunrise and sunset on a date, or on the nearest day that has them.
pub(super) fn sun_times(bundle: &ForecastBundle, date: Option<NaiveDate>) -> (f32, f32) {
    let first = bundle.daily.first().map(|day| day.date);
    date.and_then(|date| known_sun_times(bundle, date))
        .or_else(|| known_sun_times(bundle, first?))
        .map_or((6.0, 18.0), |[sunrise, sunset]| (sunrise, sunset))
}

/// Hours of sunrise and sunset on a date. In polar day and night there are none.
#[allow(clippy::cast_precision_loss)]
pub(super) fn known_sun_times(bundle: &ForecastBundle, date: NaiveDate) -> Option<[f32; 2]> {
    let hours = |time: NaiveDateTime| time.hour() as f32 + time.minute() as f32 / 60.0;
    let day = bundle.daily.iter().find(|day| day.date == date)?;
    let times = [hours(day.sunrise?), hours(day.sunset?)];
    (times[0] < times[1]).then_some(times)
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

fn cloud_cover(percent: [Option<f32>; 4], category: WeatherCategory) -> CloudCover {
    let share = |value: Option<f32>, fallback: f32| {
        value.map_or(fallback, |percent| (percent / 100.0).clamp(0.0, 1.0))
    };
    let wet = matches!(
        category,
        WeatherCategory::Rain | WeatherCategory::Snow | WeatherCategory::Thunder
    );
    // Rain and snow need a cloud to fall from, whatever the hourly mean says.
    let floor = if wet { 0.7 } else { 0.0 };
    let [total, low, mid, high] = percent;
    let total = share(total, 0.0).max(floor);
    // The layers come from the hourly forecast. Together they should not look
    // thicker than the cover measured now.
    let layer = |value: Option<f32>, fallback: f32| share(value, fallback).min(total);
    CloudCover {
        total,
        low: layer(low, total * 0.7).max(floor),
        mid: layer(mid, total * 0.6),
        high: layer(high, total * 0.6),
    }
}

/// Wind comes *from* its direction, so a westerly blows to the right.
fn wind_across(moment: &Moment) -> f32 {
    let strength = (moment.wind_speed / 50.0).clamp(0.05, 1.0);
    let across = -moment.wind_direction.to_radians().sin();
    // Wind straight towards or away still moves clouds a little.
    strength
        * if across.abs() < 0.35 {
            0.35_f32.copysign(across)
        } else {
            across
        }
}

fn rain_strength(precipitation_mm: f32, category: WeatherCategory) -> f32 {
    match category {
        WeatherCategory::Rain => (0.25 + precipitation_mm / 6.0).clamp(0.25, 1.0),
        WeatherCategory::Thunder => (0.55 + precipitation_mm / 12.0).clamp(0.55, 1.0),
        _ => 0.0,
    }
}

fn snow_strength(precipitation_mm: f32, category: WeatherCategory) -> f32 {
    if category == WeatherCategory::Snow {
        (0.35 + precipitation_mm / 4.0).clamp(0.35, 1.0)
    } else {
        0.0
    }
}

fn fog_strength(visibility_m: f32, category: WeatherCategory) -> f32 {
    let murk = smoothstep(6_000.0, 300.0, visibility_m);
    if category == WeatherCategory::Fog {
        murk.max(0.6)
    } else {
        murk * 0.6
    }
}

#[allow(clippy::cast_possible_truncation)]
pub(super) fn place_seed(bundle: &ForecastBundle) -> u32 {
    let tenth = |degrees: f64| (degrees * 10.0).round() as i32;
    let place = (
        tenth(bundle.location.latitude),
        tenth(bundle.location.longitude),
    );
    (stable_hash(&place) >> 32) as u32
}
