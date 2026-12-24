//! Every value once, those that change with their course over the next day.

use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use super::{
    calm::sentence,
    header::header_lines,
    metrics::{Metric, WeatherMetrics},
    shared as hero_shared,
    text::{TEXT_COLUMNS, flow, next_sun_turn, spread, strip, trouble},
};
use crate::{
    app::state::AppState,
    domain::weather::{
        ForecastBundle, HourlyForecast, coming_day, convert_temp, round_temp, round_wind_speed,
    },
    ui::{blocks::value_bounds, theme::Theme},
};

/// The smallest area that this layout fits into, as columns and rows.
pub(super) const NEEDS: (u16, u16) = (48, 11);

/// Rows from which on the strips get a heading.
const HEADING_NEEDS: usize = 15;

const LABEL_COLUMNS: usize = 12;
const VALUE_COLUMNS: usize = 12;

/// Values that fill a strip, unless there are higher ones.
const MUCH_RAIN_MM: f32 = 4.0;
const STRONG_WIND_KMH: f32 = 54.0;
const FAR_VIEW_M: f32 = 24_000.0;

/// The least difference between the ends of a strip.
const DEGREES: f32 = 12.0;
const HECTOPASCALS: f32 = 24.0;

pub(super) fn lines(
    state: &AppState,
    weather: &ForecastBundle,
    theme: Theme,
    (width, rows): (usize, usize),
) -> Vec<Line<'static>> {
    let coming = coming_day(weather);
    let water = coming.as_ref().map_or(0.0, |coming| coming.total_mm);
    let mut strips = course(state, weather, water, theme);
    if rows >= HEADING_NEEDS {
        let heading = Style::default().fg(theme.muted_text);
        strips.insert(0, Line::styled("Next 24 hours", heading));
    }
    let sections = vec![
        header_lines(state, weather, theme, width),
        trouble(state, width, theme),
        sentence(coming.as_ref(), width, theme),
        strips,
        details(state, weather, width, theme),
        vec![Line::styled(
            capitalized(&hero_shared::updated_age_label(state)),
            Style::default().fg(theme.muted_text),
        )],
    ];
    spread(sections, rows)
}

/// The values that change over a day, each with a strip of the next 24 hours.
fn course(
    state: &AppState,
    weather: &ForecastBundle,
    water_mm: f32,
    theme: Theme,
) -> Vec<Line<'static>> {
    let hourly = &weather.hourly;
    let data = WeatherMetrics::new(weather, state.units, theme);
    let speed = round_wind_speed(weather.current.wind_speed_10m);
    let row = |label: &'static str, value: String, bars: Span<'static>| {
        let bold = Style::default().fg(theme.text).add_modifier(Modifier::BOLD);
        Line::from(vec![
            Span::styled(
                format!("{label:<LABEL_COLUMNS$}"),
                Style::default().fg(theme.muted_text),
            ),
            Span::styled(format!("{value:<VALUE_COLUMNS$}"), bold),
            bars,
        ])
    };
    let degrees: fn(&HourlyForecast) -> Option<f32> = |hour| hour.temperature_2m_c;
    let rain: fn(&HourlyForecast) -> Option<f32> = |hour| hour.precipitation_mm;
    let wind: fn(&HourlyForecast) -> Option<f32> = |hour| hour.wind_speed_10m;
    let pressure: fn(&HourlyForecast) -> Option<f32> = |hour| hour.pressure_msl_hpa;
    let view: fn(&HourlyForecast) -> Option<f32> = |hour| hour.visibility_m;
    let bars =
        |value: fn(&HourlyForecast) -> Option<f32>, scale| strip(hourly, value, scale, theme);
    let up_to = |value, most: f32| (0.0, bounds(hourly, value).map_or(most, |it| it.1.max(most)));
    vec![
        row(
            "Temperature",
            temperatures(state, hourly),
            bars(degrees, around(bounds(hourly, degrees), DEGREES)),
        ),
        row(
            "Rain",
            format!("{}, {}", data.rain_chance, millimetres(water_mm)),
            bars(rain, up_to(rain, MUCH_RAIN_MM)),
        ),
        row(
            "Wind",
            format!("{speed} m/s {}", data.wind_dir),
            bars(wind, up_to(wind, STRONG_WIND_KMH)),
        ),
        row(
            "Pressure",
            format!("{} hPa {}", data.pressure, data.pressure_trend),
            bars(pressure, around(bounds(hourly, pressure), HECTOPASCALS)),
        ),
        row(
            "Visibility",
            data.visibility.value().to_string(),
            bars(view, up_to(view, FAR_VIEW_M)),
        ),
    ]
}

fn bounds(
    hourly: &[HourlyForecast],
    value: fn(&HourlyForecast) -> Option<f32>,
) -> Option<(f32, f32)> {
    value_bounds(hourly.iter().take(24).filter_map(value))
}

/// A scale with the values in its middle, and at least `least` between its ends.
fn around(bounds: Option<(f32, f32)>, least: f32) -> (f32, f32) {
    let (low, high) = bounds.unwrap_or_default();
    let more = ((least - (high - low)) / 2.0).max(0.0);
    (low - more, high + more)
}

fn temperatures(state: &AppState, hourly: &[HourlyForecast]) -> String {
    let shown = |celsius| round_temp(convert_temp(celsius, state.units));
    match bounds(hourly, |hour| hour.temperature_2m_c) {
        None => "--".to_string(),
        Some((low, high)) if shown(low) == shown(high) => format!("{}°", shown(low)),
        Some((low, high)) => format!("{}° to {}°", shown(low), shown(high)),
    }
}

fn millimetres(water: f32) -> String {
    if water > 0.0 && water < 9.95 {
        format!("{water:.1} mm")
    } else {
        format!("{water:.0} mm")
    }
}

/// The values without a strip, and the sun.
fn details(
    state: &AppState,
    weather: &ForecastBundle,
    width: usize,
    theme: Theme,
) -> Vec<Line<'static>> {
    let data = WeatherMetrics::new(weather, state.units, theme);
    let gusts = round_wind_speed(weather.current.wind_gusts_10m);
    let mut metrics = vec![
        Metric::new("Gusts", format!("{gusts} m/s"), theme.text),
        data.humidity.in_color(theme.text),
        Metric::new("Dew point", data.dew, theme.text),
        data.cloud.in_color(theme.text),
        data.uv.in_color(theme.text),
        data.aqi,
    ];
    metrics.extend(next_sun_turn(weather).map(|turn| {
        let (hours, minutes) = (turn.left.num_hours(), turn.left.num_minutes() % 60);
        let value = format!("{}, in {hours}h {minutes:02}m", turn.at.format("%H:%M"));
        Metric::new(turn.name, value, theme.text)
    }));
    flow(&metrics, width.min(TEXT_COLUMNS + 14), theme)
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sample_bundle, sample_hourly, state_test_cli, test_theme};
    use chrono::Duration;

    fn text(size: (usize, usize)) -> Vec<String> {
        let mut bundle = sample_bundle();
        bundle.hourly = (0..24_i64)
            .map(|index| {
                let mut hour = sample_hourly();
                hour.time += Duration::hours(index);
                hour.temperature_2m_c = Some(if index < 12 { 7.0 } else { 9.0 });
                hour
            })
            .collect();
        let state = AppState::new(&state_test_cli());
        lines(&state, &bundle, test_theme(), size)
            .iter()
            .map(|line| line.to_string().trim_end().to_string())
            .collect()
    }

    #[test]
    fn every_value_is_there_once() {
        let shown = text((60, 20)).join("\n");
        for label in [
            "Temperature",
            "Rain",
            "Wind",
            "Gusts",
            "Pressure",
            "Visibility",
            "Humidity",
            "Dew point",
            "Cloud",
            "UV",
            "AQI",
        ] {
            assert_eq!(shown.matches(label).count(), 1, "{label} in\n{shown}");
        }
    }

    #[test]
    fn strips_start_in_the_same_column() {
        let shown = text((48, 20));
        let row = |label: &str| shown.iter().find(|line| line.starts_with(label));
        assert_eq!(
            row("Temperature").map(String::as_str),
            Some("Temperature 7° to 9°    ▄▄▄▄▄▄▄▄▄▄▄▄▅▅▅▅▅▅▅▅▅▅▅▅")
        );
        assert_eq!(
            row("Rain").map(String::as_str),
            Some("Rain        35%, 0 mm   ▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁")
        );
    }

    #[test]
    fn short_areas_lose_the_least_important_rows() {
        let rows = usize::from(NEEDS.1);
        let shown = text((48, rows));
        assert_eq!(shown.len(), rows);
        assert!(shown.iter().any(|line| line.starts_with("Visibility")));
    }

    #[test]
    fn scales_grow_only_if_they_must() {
        assert_eq!(around(Some((4.0, 6.0)), 12.0), (-1.0, 11.0));
        assert_eq!(around(Some((-10.0, 20.0)), 12.0), (-10.0, 20.0));
        assert_eq!(millimetres(0.0), "0 mm");
        assert_eq!(millimetres(0.34), "0.3 mm");
        assert_eq!(millimetres(12.4), "12 mm");
    }
}
