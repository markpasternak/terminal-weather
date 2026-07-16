//! JSON serialization for `--one-shot --format json`.
//!
//! The emitted schema is versioned (`schema_version`) and treated as a public
//! contract for scripts: only add fields; never rename or repurpose existing
//! ones without bumping the version.

use anyhow::{Context, Result};
use serde::Serialize;

use super::{HOURLY_STRIP_HOURS, JSON_SCHEMA_VERSION, RenderOptions, compass_label};
use crate::domain::alerts::{AlertSeverity, WeatherAlert, scan_alerts};
use crate::domain::weather::{
    ForecastBundle, Location, Units, convert_temp, convert_wind_speed, weather_label,
};

pub(crate) fn render_json(bundle: &ForecastBundle, options: &RenderOptions) -> Result<String> {
    let report = OneShotReport::build(bundle, options);
    serde_json::to_string_pretty(&report).context("serializing one-shot JSON failed")
}

fn rounded(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

fn temp_out(celsius: f32, units: Units) -> f32 {
    rounded(convert_temp(celsius, units))
}

fn wind_out(kmh: f32) -> f32 {
    rounded(convert_wind_speed(kmh))
}

#[derive(Serialize)]
struct OneShotReport {
    schema_version: u32,
    location: LocationOut,
    fetched_at: String,
    units: UnitsOut,
    current: CurrentOut,
    hourly: Vec<HourlyOut>,
    daily: Vec<DailyOut>,
    air_quality: Option<AirQualityOut>,
    alerts: Vec<AlertOut>,
}

impl OneShotReport {
    fn build(bundle: &ForecastBundle, options: &RenderOptions) -> Self {
        let units = options.units;
        Self {
            schema_version: JSON_SCHEMA_VERSION,
            location: LocationOut::from(&bundle.location),
            fetched_at: bundle.fetched_at.to_rfc3339(),
            units: UnitsOut::for_units(units),
            current: CurrentOut::build(bundle, units),
            hourly: bundle
                .hourly
                .iter()
                .take(HOURLY_STRIP_HOURS)
                .map(|hour| HourlyOut::build(hour, units))
                .collect(),
            daily: bundle
                .daily
                .iter()
                .take(options.days)
                .map(|day| DailyOut::build(day, units))
                .collect(),
            air_quality: bundle.air_quality.as_ref().map(AirQualityOut::from),
            alerts: scan_alerts(bundle, units)
                .iter()
                .map(AlertOut::from)
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct LocationOut {
    name: String,
    latitude: f64,
    longitude: f64,
    country: Option<String>,
    admin1: Option<String>,
    timezone: Option<String>,
}

impl From<&Location> for LocationOut {
    fn from(location: &Location) -> Self {
        Self {
            name: location.name.clone(),
            latitude: location.latitude,
            longitude: location.longitude,
            country: location.country.clone(),
            admin1: location.admin1.clone(),
            timezone: location.timezone.clone(),
        }
    }
}

#[derive(Serialize)]
struct UnitsOut {
    temperature: &'static str,
    wind_speed: &'static str,
    precipitation: &'static str,
    pressure: &'static str,
    visibility: &'static str,
}

impl UnitsOut {
    const fn for_units(units: Units) -> Self {
        Self {
            temperature: match units {
                Units::Celsius => "celsius",
                Units::Fahrenheit => "fahrenheit",
            },
            wind_speed: "m/s",
            precipitation: "mm",
            pressure: "hPa",
            visibility: "km",
        }
    }
}

#[derive(Serialize)]
struct CurrentOut {
    temperature: f32,
    apparent_temperature: f32,
    weather_code: u8,
    condition: &'static str,
    humidity: f32,
    dew_point: f32,
    precipitation: f32,
    cloud_cover: f32,
    pressure: f32,
    visibility_km: f32,
    wind_speed: f32,
    wind_gusts: f32,
    wind_direction_deg: f32,
    wind_direction: &'static str,
    is_day: bool,
    high_today: Option<f32>,
    low_today: Option<f32>,
}

impl CurrentOut {
    fn build(bundle: &ForecastBundle, units: Units) -> Self {
        let current = &bundle.current;
        Self {
            temperature: temp_out(current.temperature_2m_c, units),
            apparent_temperature: temp_out(current.apparent_temperature_c, units),
            weather_code: current.weather_code,
            condition: weather_label(current.weather_code),
            humidity: rounded(current.relative_humidity_2m),
            dew_point: temp_out(current.dew_point_2m_c, units),
            precipitation: rounded(current.precipitation_mm),
            cloud_cover: rounded(current.cloud_cover),
            pressure: rounded(current.pressure_msl_hpa),
            visibility_km: rounded(current.visibility_m / 1000.0),
            wind_speed: wind_out(current.wind_speed_10m),
            wind_gusts: wind_out(current.wind_gusts_10m),
            wind_direction_deg: rounded(current.wind_direction_10m),
            wind_direction: compass_label(current.wind_direction_10m),
            is_day: current.is_day,
            high_today: current.high_today_c.map(|t| temp_out(t, units)),
            low_today: current.low_today_c.map(|t| temp_out(t, units)),
        }
    }
}

#[derive(Serialize)]
struct HourlyOut {
    time: String,
    temperature: Option<f32>,
    weather_code: Option<u8>,
    condition: Option<&'static str>,
    precipitation_probability: Option<f32>,
    precipitation: Option<f32>,
    wind_speed: Option<f32>,
    wind_gusts: Option<f32>,
    humidity: Option<f32>,
    cloud_cover: Option<f32>,
}

impl HourlyOut {
    fn build(hour: &crate::domain::weather::HourlyForecast, units: Units) -> Self {
        Self {
            time: hour.time.format("%Y-%m-%dT%H:%M").to_string(),
            temperature: hour.temperature_2m_c.map(|t| temp_out(t, units)),
            weather_code: hour.weather_code,
            condition: hour.weather_code.map(weather_label),
            precipitation_probability: hour.precipitation_probability.map(rounded),
            precipitation: hour.precipitation_mm.map(rounded),
            wind_speed: hour.wind_speed_10m.map(wind_out),
            wind_gusts: hour.wind_gusts_10m.map(wind_out),
            humidity: hour.relative_humidity_2m.map(rounded),
            cloud_cover: hour.cloud_cover.map(rounded),
        }
    }
}

#[derive(Serialize)]
struct DailyOut {
    date: String,
    weather_code: Option<u8>,
    condition: Option<&'static str>,
    temperature_min: Option<f32>,
    temperature_max: Option<f32>,
    sunrise: Option<String>,
    sunset: Option<String>,
    uv_index_max: Option<f32>,
    precipitation_probability_max: Option<f32>,
    precipitation_sum: Option<f32>,
    wind_gusts_max: Option<f32>,
}

impl DailyOut {
    fn build(day: &crate::domain::weather::DailyForecast, units: Units) -> Self {
        Self {
            date: day.date.format("%Y-%m-%d").to_string(),
            weather_code: day.weather_code,
            condition: day.weather_code.map(weather_label),
            temperature_min: day.temperature_min_c.map(|t| temp_out(t, units)),
            temperature_max: day.temperature_max_c.map(|t| temp_out(t, units)),
            sunrise: day.sunrise.map(|t| t.format("%Y-%m-%dT%H:%M").to_string()),
            sunset: day.sunset.map(|t| t.format("%Y-%m-%dT%H:%M").to_string()),
            uv_index_max: day.uv_index_max.map(rounded),
            precipitation_probability_max: day.precipitation_probability_max.map(rounded),
            precipitation_sum: day.precipitation_sum_mm.map(rounded),
            wind_gusts_max: day.wind_gusts_10m_max.map(wind_out),
        }
    }
}

#[derive(Serialize)]
struct AirQualityOut {
    us_aqi: Option<u16>,
    european_aqi: Option<u16>,
    category: &'static str,
}

impl From<&crate::domain::weather::AirQualityReading> for AirQualityOut {
    fn from(reading: &crate::domain::weather::AirQualityReading) -> Self {
        Self {
            us_aqi: reading.us_aqi,
            european_aqi: reading.european_aqi,
            category: reading.category.label(),
        }
    }
}

#[derive(Serialize)]
struct AlertOut {
    severity: &'static str,
    message: String,
    eta_hours: Option<usize>,
}

impl From<&WeatherAlert> for AlertOut {
    fn from(alert: &WeatherAlert) -> Self {
        Self {
            severity: match alert.severity {
                AlertSeverity::Danger => "danger",
                AlertSeverity::Warning => "warning",
                AlertSeverity::Info => "info",
            },
            message: alert.message.clone(),
            eta_hours: alert.eta_hours,
        }
    }
}
