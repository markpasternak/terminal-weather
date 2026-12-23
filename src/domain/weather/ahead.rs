//! The weather some hours from now, in the shape of the weather now.

use chrono::{Duration, Timelike};

use super::{CurrentConditions, ForecastBundle, HourlyForecast};

impl ForecastBundle {
    /// The last hour that [`Self::ahead`] can reach.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn hours_ahead(&self) -> f32 {
        self.hourly.len().saturating_sub(2) as f32
    }

    /// The forecast as it will read when it is `hours` later. Between two hours
    /// the weather changes gradually.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn ahead(&self, hours: f32) -> Self {
        let hours = hours.clamp(0.0, self.hours_ahead());
        let minutes = self.fetched_at.minute() as f32 + hours * 60.0;
        let index = (minutes / 60.0) as usize;
        let mut later = self.clone();
        let (Some(from), true) = (self.hourly.get(index), hours > 0.0) else {
            return later;
        };
        let to = self.hourly.get(index + 1).unwrap_or(from);
        let share = (minutes / 60.0).fract();
        // The first hour starts from what was measured, not from the forecast.
        let forecast = conditions(&self.current, from, to, share);
        later.current = blend(&self.current, &forecast, hours.min(1.0));
        later.fetched_at += Duration::seconds((hours * 3600.0) as i64);
        later.hourly.drain(..index);
        later.daily.retain(|day| day.date >= from.time.date());
        if let Some(day) = later.daily.first() {
            later.current.high_today_c = day.temperature_max_c;
            later.current.low_today_c = day.temperature_min_c;
        }
        later
    }
}

/// The conditions between two hours. What the forecast leaves out stays as it is
/// now.
fn conditions(
    now: &CurrentConditions,
    from: &HourlyForecast,
    to: &HourlyForecast,
    share: f32,
) -> CurrentConditions {
    let between = |value: fn(&HourlyForecast) -> Option<f32>, now: f32| {
        let start = value(from).unwrap_or(now);
        start + (value(to).unwrap_or(start) - start) * share
    };
    let nearest = if share < 0.5 { from } else { to };
    let temperature = between(|hour| hour.temperature_2m_c, now.temperature_2m_c);
    CurrentConditions {
        temperature_2m_c: temperature,
        relative_humidity_2m: between(|hour| hour.relative_humidity_2m, now.relative_humidity_2m),
        // The forecast has no such hours, so these keep their distance.
        apparent_temperature_c: temperature + now.apparent_temperature_c - now.temperature_2m_c,
        dew_point_2m_c: temperature + now.dew_point_2m_c - now.temperature_2m_c,
        weather_code: nearest.weather_code.unwrap_or(now.weather_code),
        precipitation_mm: between(|hour| hour.precipitation_mm, 0.0),
        cloud_cover: between(|hour| hour.cloud_cover, now.cloud_cover),
        pressure_msl_hpa: between(|hour| hour.pressure_msl_hpa, now.pressure_msl_hpa),
        visibility_m: between(|hour| hour.visibility_m, now.visibility_m),
        wind_speed_10m: between(|hour| hour.wind_speed_10m, now.wind_speed_10m),
        wind_gusts_10m: between(|hour| hour.wind_gusts_10m, now.wind_gusts_10m),
        wind_direction_10m: now.wind_direction_10m,
        is_day: nearest.is_day.unwrap_or(now.is_day),
        high_today_c: now.high_today_c,
        low_today_c: now.low_today_c,
    }
}

fn blend(now: &CurrentConditions, later: &CurrentConditions, share: f32) -> CurrentConditions {
    let mix = |from: f32, to: f32| from + (to - from) * share;
    CurrentConditions {
        temperature_2m_c: mix(now.temperature_2m_c, later.temperature_2m_c),
        apparent_temperature_c: mix(now.apparent_temperature_c, later.apparent_temperature_c),
        precipitation_mm: mix(now.precipitation_mm, later.precipitation_mm),
        cloud_cover: mix(now.cloud_cover, later.cloud_cover),
        visibility_m: mix(now.visibility_m, later.visibility_m),
        wind_speed_10m: mix(now.wind_speed_10m, later.wind_speed_10m),
        wind_gusts_10m: mix(now.wind_gusts_10m, later.wind_gusts_10m),
        ..later.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sample_bundle, sample_daily, sample_hourly};
    use chrono::{Days, TimeZone, Utc};

    /// Six hours from 21:00 on, one degree warmer each, with rain from midnight.
    fn evening() -> ForecastBundle {
        let start = sample_hourly().time.with_hour(21).expect("evening");
        let mut bundle = sample_bundle();
        bundle.fetched_at = Utc.with_ymd_and_hms(2026, 2, 12, 20, 30, 0).unwrap();
        bundle.hourly = (0..6_u8)
            .map(|index| HourlyForecast {
                time: start + Duration::hours(i64::from(index)),
                temperature_2m_c: Some(10.0 + f32::from(index)),
                weather_code: Some(if index < 3 { 3 } else { 61 }),
                ..sample_hourly()
            })
            .collect();
        let today = sample_daily();
        let mut tomorrow = today.clone();
        tomorrow.date = today.date + Days::new(1);
        tomorrow.temperature_max_c = Some(20.0);
        bundle.daily = vec![today, tomorrow];
        bundle
    }

    #[test]
    fn nothing_changes_now() {
        let bundle = evening();
        let now = bundle.ahead(0.0);
        assert_eq!(now.hourly.len(), 6);
        assert!((now.current.temperature_2m_c - bundle.current.temperature_2m_c).abs() < 0.01);
    }

    #[test]
    fn temperatures_pass_from_hour_to_hour() {
        // 22:45, three quarters of the way from 11 to 12 degrees.
        let later = evening().ahead(1.25);
        assert!((later.current.temperature_2m_c - 11.75).abs() < 0.01);
        assert_eq!(later.current.weather_code, 3);
        let clock = later.local_now().expect("time");
        assert_eq!((clock.hour(), clock.minute()), (22, 45));
    }

    #[test]
    fn after_midnight_it_is_the_next_day() {
        let later = evening().ahead(3.0);
        assert_eq!(later.current.weather_code, 61);
        assert_eq!(later.daily.len(), 1);
        assert_eq!(later.current.high_today_c, Some(20.0));
    }

    #[test]
    fn the_trip_ends_with_the_forecast() {
        let bundle = evening();
        assert!((bundle.hours_ahead() - 4.0).abs() < f32::EPSILON);
        assert_eq!(bundle.ahead(99.0).hourly.len(), 2);
        let mut short = sample_bundle();
        assert_eq!(short.ahead(5.0).hourly.len(), 1);
        short.hourly.clear();
        assert!(short.ahead(5.0).hourly.is_empty());
    }
}
