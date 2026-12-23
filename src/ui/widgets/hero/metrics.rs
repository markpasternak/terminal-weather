//! The numbers of the hero panel, which both of its layouts print.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
};

use super::shared::{aqi_color, aqi_summary, next_precip_probability};
use crate::{
    domain::weather::{
        ForecastBundle, HourlyForecast, Units, convert_temp, round_temp, round_wind_speed,
    },
    ui::theme::Theme,
};

/// One number with its name.
#[derive(Debug, Clone)]
pub(super) struct Metric {
    label: &'static str,
    value: String,
    color: Color,
}

impl Metric {
    pub(super) fn new(label: &'static str, value: impl Into<String>, color: Color) -> Self {
        Self {
            label,
            value: value.into(),
            color,
        }
    }

    pub(super) fn width(&self) -> usize {
        self.label.chars().count() + 1 + self.value.chars().count()
    }

    pub(super) fn spans(&self, theme: Theme, emphasis: Modifier) -> [Span<'static>; 2] {
        let label = Style::default().fg(theme.muted_text);
        let value = Style::default().fg(self.color).add_modifier(emphasis);
        [
            Span::styled(format!("{} ", self.label), label),
            Span::styled(self.value.clone(), value),
        ]
    }
}

/// The weather right now, in the colours and words of the hero panel.
#[derive(Debug)]
pub(super) struct WeatherMetrics {
    pub(super) feels: Metric,
    pub(super) dew: String,
    pub(super) wind: String,
    pub(super) wind_dir: &'static str,
    pub(super) wind_arrow: char,
    pub(super) visibility: Metric,
    pub(super) pressure: String,
    pub(super) pressure_trend: &'static str,
    pub(super) humidity: Metric,
    pub(super) cloud: Metric,
    pub(super) cloud_layers: String,
    pub(super) uv: Metric,
    pub(super) rain_chance: String,
    pub(super) aqi: Metric,
}

impl WeatherMetrics {
    pub(super) fn new(weather: &ForecastBundle, units: Units, theme: Theme) -> Self {
        let now = &weather.current;
        let degrees = |celsius| format!("{}°", round_temp(convert_temp(celsius, units)));
        let percent = |share: f32| format!("{}%", share.round() as i32);
        let uv = weather.daily.first().and_then(|day| day.uv_index_max);
        let (low, mid, high) =
            cloud_layers_from_hourly(&weather.hourly).unwrap_or((None, None, None));
        let (aqi, category, available) = aqi_summary(weather);
        Self {
            feels: Metric::new("Feels", degrees(now.apparent_temperature_c), theme.text),
            dew: degrees(now.dew_point_2m_c),
            wind: format!(
                "{}/{} m/s",
                round_wind_speed(now.wind_speed_10m),
                round_wind_speed(now.wind_gusts_10m)
            ),
            wind_dir: compass(now.wind_direction_10m),
            wind_arrow: wind_arrow(now.wind_direction_10m),
            visibility: Metric::new(
                "Visibility",
                format_visibility(now.visibility_m),
                theme.accent,
            ),
            pressure: (now.pressure_msl_hpa.round() as i32).to_string(),
            pressure_trend: pressure_trend_marker(&weather.hourly),
            humidity: Metric::new("Humidity", percent(now.relative_humidity_2m), theme.info),
            cloud: Metric::new("Cloud", percent(now.cloud_cover), theme.landmark_neutral),
            cloud_layers: format_cloud_layers(low, mid, high),
            uv: Metric::new(
                "UV",
                uv.map_or_else(|| "--".to_string(), |value| format!("{value:.1}")),
                theme.warning,
            ),
            rain_chance: next_precip_probability(&weather.hourly),
            aqi: Metric::new("AQI", aqi, aqi_color(theme, category, available)),
        }
    }
}

pub fn compass(deg: f32) -> &'static str {
    const DIRS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    DIRS[(deg.rem_euclid(360.0) / 45.0).round() as usize % DIRS.len()]
}

/// Points where the wind blows to. `deg` is where it comes from.
pub fn wind_arrow(deg: f32) -> char {
    match compass(deg) {
        "N" => '↓',
        "NE" => '↙',
        "E" => '←',
        "SE" => '↖',
        "S" => '↑',
        "SW" => '↗',
        "W" => '→',
        _ => '↘',
    }
}

pub fn format_visibility(meters: f32) -> String {
    if !meters.is_finite() || meters <= 0.0 {
        return "--".to_string();
    }
    let km = meters / 1000.0;
    if km >= 20.0 {
        format!("{km:.0}km")
    } else {
        format!("{km:.1}km")
    }
}

pub fn pressure_trend_marker(hourly: &[HourlyForecast]) -> &'static str {
    let mut values = hourly.iter().take(6).filter_map(|h| h.pressure_msl_hpa);
    let Some(start) = values.next() else {
        return "";
    };
    let end = values.next_back().unwrap_or(start);
    let delta = end - start;
    if delta >= 1.2 {
        "↗"
    } else if delta <= -1.2 {
        "↘"
    } else {
        "→"
    }
}

pub fn cloud_layers_from_hourly(
    hourly: &[HourlyForecast],
) -> Option<(Option<f32>, Option<f32>, Option<f32>)> {
    let mut low = Vec::new();
    let mut mid = Vec::new();
    let mut high = Vec::new();
    for hour in hourly.iter().take(8) {
        if let Some(v) = hour.cloud_cover_low {
            low.push(v);
        }
        if let Some(v) = hour.cloud_cover_mid {
            mid.push(v);
        }
        if let Some(v) = hour.cloud_cover_high {
            high.push(v);
        }
    }

    let low_avg = average(&low);
    let mid_avg = average(&mid);
    let high_avg = average(&high);
    if low_avg.is_none() && mid_avg.is_none() && high_avg.is_none() {
        None
    } else {
        Some((low_avg, mid_avg, high_avg))
    }
}

pub fn format_cloud_layers(low: Option<f32>, mid: Option<f32>, high: Option<f32>) -> String {
    format!(
        "{}/{}/{}%",
        format_pct(low),
        format_pct(mid),
        format_pct(high)
    )
}

fn format_pct(value: Option<f32>) -> String {
    value.map_or_else(
        || "--".to_string(),
        |percent| format!("{:>2}", percent.round() as i32),
    )
}

fn average(values: &[f32]) -> Option<f32> {
    if values.is_empty() {
        None
    } else {
        Some(values.iter().sum::<f32>() / values.len() as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::weather::HourlyForecast;
    use chrono::NaiveDate;

    fn hour_with_pressure(pressure: Option<f32>) -> HourlyForecast {
        let time = NaiveDate::from_ymd_opt(2026, 2, 12)
            .unwrap()
            .and_hms_opt(8, 0, 0)
            .unwrap();
        HourlyForecast {
            time,
            pressure_msl_hpa: pressure,
            ..HourlyForecast::default()
        }
    }

    fn hour_with_clouds(low: Option<f32>, mid: Option<f32>, high: Option<f32>) -> HourlyForecast {
        let mut h = hour_with_pressure(None);
        h.cloud_cover_low = low;
        h.cloud_cover_mid = mid;
        h.cloud_cover_high = high;
        h
    }

    #[test]
    fn compass_maps_all_eight_directions() {
        assert_eq!(compass(0.0), "N");
        assert_eq!(compass(45.0), "NE");
        assert_eq!(compass(90.0), "E");
        assert_eq!(compass(135.0), "SE");
        assert_eq!(compass(180.0), "S");
        assert_eq!(compass(225.0), "SW");
        assert_eq!(compass(270.0), "W");
        assert_eq!(compass(315.0), "NW");
        assert_eq!(compass(360.0), "N");
    }

    #[test]
    fn format_visibility_handles_edge_cases() {
        assert_eq!(format_visibility(0.0), "--");
        assert_eq!(format_visibility(-10.0), "--");
        assert_eq!(format_visibility(f32::INFINITY), "--");
        assert_eq!(format_visibility(f32::NAN), "--");
        assert_eq!(format_visibility(500.0), "0.5km");
        assert_eq!(format_visibility(5000.0), "5.0km");
        assert_eq!(format_visibility(25_000.0), "25km");
    }

    #[test]
    fn pressure_trend_marker_returns_correct_arrows() {
        // No data → empty string
        assert_eq!(pressure_trend_marker(&[]), "");

        // Rising: +1.2 or more
        let rising: Vec<HourlyForecast> = vec![
            hour_with_pressure(Some(1000.0)),
            hour_with_pressure(Some(1001.5)),
        ];
        assert_eq!(pressure_trend_marker(&rising), "↗");

        // Falling: -1.2 or less
        let falling: Vec<HourlyForecast> = vec![
            hour_with_pressure(Some(1005.0)),
            hour_with_pressure(Some(1003.5)),
        ];
        assert_eq!(pressure_trend_marker(&falling), "↘");

        // Stable: within ±1.2
        let stable: Vec<HourlyForecast> = vec![
            hour_with_pressure(Some(1010.0)),
            hour_with_pressure(Some(1010.5)),
        ];
        assert_eq!(pressure_trend_marker(&stable), "→");
    }

    #[test]
    fn cloud_layers_all_none_returns_none() {
        let hourly = vec![hour_with_clouds(None, None, None)];
        assert!(cloud_layers_from_hourly(&hourly).is_none());
    }

    #[test]
    fn cloud_layers_with_data_returns_some() {
        let hourly = vec![hour_with_clouds(Some(20.0), Some(40.0), Some(60.0))];
        let result = cloud_layers_from_hourly(&hourly);
        let Some((low, mid, high)) = result else {
            panic!("Expected cloud layers to be returned");
        };
        assert!(low.is_some());
        assert!(mid.is_some());
        assert!(high.is_some());
    }

    #[test]
    fn format_cloud_layers_formats_correctly() {
        let out = format_cloud_layers(Some(20.0), None, Some(60.0));
        assert!(out.contains("--"));
        assert!(out.contains('%'));
    }

    #[test]
    fn compass_rounds_directions() {
        assert_eq!(compass(0.0), "N");
        assert_eq!(compass(44.0), "NE");
        assert_eq!(compass(225.0), "SW");
    }

    #[test]
    fn wind_arrow_points_downwind() {
        assert_eq!(wind_arrow(270.0), '→');
        assert_eq!(wind_arrow(0.0), '↓');
        assert_eq!(wind_arrow(-45.0), '↘');
    }

    #[test]
    fn format_visibility_formats_km() {
        assert_eq!(format_visibility(12_345.0), "12.3km");
        assert_eq!(format_visibility(20_100.0), "20km");
        assert_eq!(format_visibility(-1.0), "--");
    }
}
