//! Made-up forecasts with something of everything.

use chrono::{DateTime, Days, Duration, NaiveDateTime, NaiveTime, Utc};

use crate::domain::weather::{
    AirQualityReading, CurrentConditions, DailyForecast, ForecastBundle, HourlyForecast, Location,
};

struct Place {
    name: &'static str,
    region: &'static str,
    country: &'static str,
    timezone: &'static str,
    at: (f64, f64),
    /// The hour of day there when the walkthrough starts.
    hour: u8,
    /// Coldest and warmest hour of the day.
    degrees: (f32, f32),
    wind_kmh: f32,
    aqi: f32,
    /// Weather codes for three hours each, from now on. They repeat.
    hours: &'static [u8],
    /// Weather codes of the days, from today on.
    week: [u8; 7],
}

const PLACES: [Place; 4] = [
    Place {
        name: "Stockholm",
        region: "Stockholm County",
        country: "Sweden",
        timezone: "Europe/Stockholm",
        at: (59.3293, 18.0686),
        hour: 16,
        degrees: (6.0, 17.0),
        wind_kmh: 14.0,
        aqi: 21.0,
        hours: &[1, 2, 0, 0, 1, 2, 3, 61, 80, 2, 1, 0],
        week: [1, 61, 2, 0, 0, 3, 95],
    },
    Place {
        name: "Reykjavik",
        region: "Capital Region",
        country: "Iceland",
        timezone: "Atlantic/Reykjavik",
        at: (64.1466, -21.9426),
        hour: 11,
        degrees: (3.0, 8.0),
        wind_kmh: 38.0,
        aqi: 12.0,
        hours: &[63, 61, 80, 3, 2, 61, 63, 45],
        week: [63, 80, 61, 3, 2, 71, 61],
    },
    Place {
        name: "Sapporo",
        region: "Hokkaido",
        country: "Japan",
        timezone: "Asia/Tokyo",
        at: (43.0618, 141.3545),
        hour: 21,
        degrees: (-8.0, -1.0),
        wind_kmh: 11.0,
        aqi: 34.0,
        hours: &[73, 71, 73, 3, 2, 1, 0, 71],
        week: [73, 71, 3, 0, 1, 75, 73],
    },
    Place {
        name: "Singapore",
        region: "Singapore",
        country: "Singapore",
        timezone: "Asia/Singapore",
        at: (1.3521, 103.8198),
        hour: 17,
        degrees: (25.0, 32.0),
        wind_kmh: 24.0,
        aqi: 58.0,
        hours: &[95, 95, 80, 2, 3, 2, 1, 95],
        week: [95, 80, 95, 2, 1, 80, 95],
    },
];

/// Hours of forecast, as many as the app fetches.
const HOURS: u8 = 48;

const SUNRISE: (u32, u32) = (6, 20);
const SUNSET: (u32, u32) = (18, 40);

/// Millimetres per hour, and centimetres in the case of snow, by weather code.
const AMOUNTS: [(u8, f32); 7] = [
    (61, 0.9),
    (63, 2.8),
    (71, 0.6),
    (73, 1.4),
    (75, 3.0),
    (80, 1.8),
    (95, 6.5),
];

/// Cloud cover in percent. Everything else is grey.
const CLOUDS: [(u8, f32); 4] = [(0, 3.0), (1, 22.0), (2, 48.0), (45, 88.0)];

/// How much warmer the days of the week are than today.
const TREND: [f32; 7] = [0.0, -1.5, 1.0, 3.0, 4.5, -2.0, 0.5];

fn lookup(table: &[(u8, f32)], code: u8) -> Option<f32> {
    let is_code = |(entry, _): &&(u8, f32)| *entry == code;
    table.iter().find(is_code).map(|(_, value)| *value)
}

pub(super) fn forecasts(now: DateTime<Utc>) -> Vec<ForecastBundle> {
    PLACES.iter().map(|place| place.forecast(now)).collect()
}

impl Place {
    fn forecast(&self, now: DateTime<Utc>) -> ForecastBundle {
        let midnight = now.date_naive().and_time(NaiveTime::MIN);
        let start = midnight + Duration::hours(i64::from(self.hour));
        let hourly: Vec<_> = (0..HOURS).map(|index| self.hour_at(start, index)).collect();
        let daily: Vec<_> = (0..7).map(|day| self.day_at(midnight, day)).collect();
        ForecastBundle {
            location: self.location(),
            current: self.current(&hourly[0]),
            hourly,
            daily,
            air_quality: AirQualityReading::from_indices(Some(self.aqi), None),
            fetched_at: now,
        }
    }

    fn location(&self) -> Location {
        Location {
            name: self.name.to_string(),
            latitude: self.at.0,
            longitude: self.at.1,
            country: Some(self.country.to_string()),
            admin1: Some(self.region.to_string()),
            timezone: Some(self.timezone.to_string()),
            population: None,
        }
    }

    fn hour_at(&self, start: NaiveDateTime, index: u8) -> HourlyForecast {
        let code = self.hours[usize::from(index / 3) % self.hours.len()];
        let (low, high) = self.degrees;
        let of_day = (self.hour + index) % 24;
        // Warmest at three in the afternoon.
        let warmth = ((f32::from(of_day) - 15.0) / 24.0 * std::f32::consts::TAU).cos();
        let wave = (f32::from(index) * 0.7).sin();
        let amount = lookup(&AMOUNTS, code).map_or(0.0, |amount| amount * (1.0 + 0.3 * wave));
        let is_snow = (71..=75).contains(&code);
        let clouds = lookup(&CLOUDS, code).unwrap_or(94.0);
        HourlyForecast {
            time: start + Duration::hours(i64::from(index)),
            temperature_2m_c: Some(low + (high - low) * f32::midpoint(1.0, warmth)),
            weather_code: Some(code),
            is_day: Some((7..19).contains(&of_day)),
            relative_humidity_2m: Some(72.0 - 14.0 * warmth),
            precipitation_probability: Some(if amount > 0.0 { 82.0 } else { clouds * 0.2 }),
            precipitation_mm: Some(amount),
            rain_mm: Some(if is_snow { 0.0 } else { amount }),
            snowfall_cm: Some(if is_snow { amount } else { 0.0 }),
            wind_speed_10m: Some(self.wind_kmh * (1.0 + 0.25 * wave)),
            wind_gusts_10m: Some(self.wind_kmh * (1.7 + 0.4 * wave)),
            pressure_msl_hpa: Some(1012.0 + 6.0 * (f32::from(index) * 0.12).cos()),
            visibility_m: Some(if amount > 0.0 { 7_000.0 } else { 24_000.0 }),
            cloud_cover: Some(clouds),
            cloud_cover_low: Some(clouds * 0.8),
            cloud_cover_mid: Some(clouds * 0.6),
            cloud_cover_high: Some(clouds * 0.5),
        }
    }

    fn day_at(&self, midnight: NaiveDateTime, day: u8) -> DailyForecast {
        let index = usize::from(day);
        let code = self.week[index];
        let date = midnight.date() + Days::new(u64::from(day));
        let rain = lookup(&AMOUNTS, code).map_or(0.0, |amount| amount * 3.0);
        let is_snow = (71..=75).contains(&code);
        let clouds = lookup(&CLOUDS, code).unwrap_or(94.0);
        DailyForecast {
            date,
            weather_code: Some(code),
            temperature_max_c: Some(self.degrees.1 + TREND[index]),
            temperature_min_c: Some(self.degrees.0 + TREND[index] * 0.7),
            sunrise: date.and_hms_opt(SUNRISE.0, SUNRISE.1, 0),
            sunset: date.and_hms_opt(SUNSET.0, SUNSET.1, 0),
            uv_index_max: Some(6.0 - clouds * 0.05),
            precipitation_probability_max: Some(if rain > 0.0 { 85.0 } else { clouds * 0.2 }),
            precipitation_sum_mm: Some(rain),
            rain_sum_mm: Some(if is_snow { 0.0 } else { rain }),
            snowfall_sum_cm: Some(if is_snow { rain } else { 0.0 }),
            precipitation_hours: Some(if rain > 0.0 { 5.0 } else { 0.0 }),
            wind_gusts_10m_max: Some(self.wind_kmh * (1.6 + 0.1 * TREND[index])),
            daylight_duration_s: Some(44_400.0),
            sunshine_duration_s: Some(40_000.0 * (1.0 - clouds / 100.0)),
        }
    }

    fn current(&self, hour: &HourlyForecast) -> CurrentConditions {
        let value = |value: Option<f32>| value.unwrap_or_default();
        let temperature = value(hour.temperature_2m_c);
        CurrentConditions {
            temperature_2m_c: temperature,
            relative_humidity_2m: value(hour.relative_humidity_2m),
            apparent_temperature_c: temperature - self.wind_kmh * 0.08,
            dew_point_2m_c: temperature - 5.0,
            weather_code: hour.weather_code.unwrap_or_default(),
            precipitation_mm: value(hour.precipitation_mm),
            cloud_cover: value(hour.cloud_cover),
            pressure_msl_hpa: value(hour.pressure_msl_hpa),
            visibility_m: value(hour.visibility_m),
            wind_speed_10m: value(hour.wind_speed_10m),
            wind_gusts_10m: value(hour.wind_gusts_10m),
            wind_direction_10m: 240.0,
            is_day: hour.is_day.unwrap_or(true),
            high_today_c: Some(self.degrees.1),
            low_today_c: Some(self.degrees.0),
        }
    }
}
