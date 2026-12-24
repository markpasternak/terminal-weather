//! The weather in a few words: now, what comes next, and three values. Rain gets
//! a chart of its own when there will be much of it.

use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use super::{
    header::header_lines,
    metrics::{Metric, WeatherMetrics},
    text::{TEXT_COLUMNS, flow, next_sun_turn, spread, strip, trouble, wrap},
};
use crate::{
    app::state::AppState,
    domain::weather::{
        ComingDay, ForecastBundle, HourlyForecast, WetSpell, coming_day, round_wind_speed,
    },
    ui::theme::Theme,
};

/// Water of one day that makes a chart worth its rows.
const MUCH_RAIN_MM: f32 = 3.0;

/// Water of an hour that fills a bar, unless there is more.
const FULL_BAR_MM: f32 = 4.0;

pub(super) fn lines(
    state: &AppState,
    weather: &ForecastBundle,
    theme: Theme,
    (width, rows): (usize, usize),
) -> Vec<Line<'static>> {
    let coming = coming_day(weather);
    let mut sections = vec![
        header_lines(state, weather, theme, width),
        trouble(state, width, theme),
        sentence(coming.as_ref(), width, theme),
        values(state, weather, coming.as_ref(), (width, theme)),
    ];
    let taken: usize = sections.iter().map(Vec::len).sum();
    let chart = coming.map_or_else(Vec::new, |coming| rain_chart(weather, &coming, theme));
    if taken + chart.len() < rows {
        sections.push(chart);
    }
    spread(sections, rows)
}

pub(super) fn sentence(
    coming: Option<&ComingDay>,
    width: usize,
    theme: Theme,
) -> Vec<Line<'static>> {
    let text = coming.map_or("", |coming| coming.sentence.as_str());
    wrap(text, width.min(TEXT_COLUMNS))
        .into_iter()
        .map(|line| Line::styled(line, Style::default().fg(theme.text)))
        .collect()
}

/// Rain, wind and the sun in one row. Narrow panels lose the last ones.
fn values(
    state: &AppState,
    weather: &ForecastBundle,
    coming: Option<&ComingDay>,
    (width, theme): (usize, Theme),
) -> Vec<Line<'static>> {
    let data = WeatherMetrics::new(weather, state.units, theme);
    let is_snow = coming.is_some_and(|it| it.wet.as_ref().is_some_and(WetSpell::is_snow));
    let falls = if is_snow { "Snow" } else { "Rain" };
    let speed = round_wind_speed(weather.current.wind_speed_10m);
    let wind = format!("{speed} m/s {}", data.wind_dir);
    let mut metrics = vec![
        Metric::new(falls, data.rain_chance, theme.text),
        Metric::new("Wind", wind, theme.text),
    ];
    metrics.extend(
        next_sun_turn(weather)
            .map(|turn| Metric::new(turn.name, turn.at.format("%H:%M").to_string(), theme.text)),
    );
    let mut row = flow(&metrics, width, theme);
    row.truncate(1);
    row
}

/// The water of every hour, and below it when it starts and ends.
fn rain_chart(weather: &ForecastBundle, coming: &ComingDay, theme: Theme) -> Vec<Line<'static>> {
    let Some(wet) = coming
        .wet
        .as_ref()
        .filter(|_| coming.total_mm >= MUCH_RAIN_MM)
    else {
        return Vec::new();
    };
    let water = |hour: &HourlyForecast| hour.precipitation_mm;
    let most = weather.hourly.iter().filter_map(water).fold(0.0, f32::max);
    let bars = strip(&weather.hourly, water, (0.0, most.max(FULL_BAR_MM)), theme);
    let total = Span::styled(
        format!("  {:.0} mm", coming.total_mm),
        Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
    );
    vec![
        Line::from(vec![bars, total]),
        Line::styled(
            axis(&weather.hourly, wet),
            Style::default().fg(theme.muted_text),
        ),
    ]
}

/// Times below the hours that they belong to, as far as they do not touch.
fn axis(hourly: &[HourlyForecast], wet: &WetSpell) -> String {
    let mut line = "Now".to_string();
    for time in [wet.from, wet.to] {
        let column = hourly.iter().position(|hour| hour.time == time);
        let taken = line.chars().count();
        if let Some(column) = column.filter(|column| *column > taken && *column < 24) {
            line.push_str(&" ".repeat(column - taken));
            line.push_str(&time.format("%H:%M").to_string());
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        resilience::freshness::FreshnessState,
        test_support::{sample_bundle, sample_hourly, state_test_cli, test_theme},
    };
    use chrono::Duration;

    /// A day from 10:00 with rain from 14:00 to 19:00.
    fn rainy_day(water: f32) -> ForecastBundle {
        let mut bundle = sample_bundle();
        bundle.hourly = (0..24_i64)
            .map(|index| {
                let mut hour = sample_hourly();
                hour.time += Duration::hours(index);
                if (4..9).contains(&index) {
                    hour.weather_code = Some(61);
                    hour.precipitation_mm = Some(water);
                    hour.precipitation_probability = Some(90.0);
                }
                hour
            })
            .collect();
        bundle
    }

    fn text(state: &AppState, bundle: &ForecastBundle, size: (usize, usize)) -> Vec<String> {
        lines(state, bundle, test_theme(), size)
            .iter()
            .map(|line| line.to_string().trim_end().to_string())
            .collect()
    }

    fn state() -> AppState {
        let mut state = AppState::new(&state_test_cli());
        state.refresh_meta.state = FreshnessState::Fresh;
        state
    }

    #[test]
    fn a_day_with_little_rain_takes_five_rows_of_text() {
        let shown = text(&state(), &rainy_day(0.2), (44, 16));
        assert_eq!(shown.iter().filter(|line| !line.is_empty()).count(), 5);
        assert!(shown[1].contains("Overcast"), "{shown:?}");
        assert!(shown[2].ends_with("Feels 5°, 1° to 8° today"), "{shown:?}");
        assert!(shown[3].ends_with("Stockholm"), "{shown:?}");
        assert_eq!(shown[5], "Light rain from 14:00 to 19:00.");
        assert_eq!(shown[7], "Rain 90%  Wind 3 m/s S");
    }

    #[test]
    fn much_rain_gets_a_chart() {
        let shown = text(&state(), &rainy_day(2.4), (44, 16));
        let chart = &shown[shown.len() - 2..];
        assert_eq!(chart[0], "▁▁▁▁▅▅▅▅▅▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁  12 mm");
        assert_eq!(chart[1], "Now 14:00");
        let short = text(&state(), &rainy_day(2.4), (44, 6));
        assert!(!short.join("\n").contains("12 mm"), "{short:?}");
    }

    #[test]
    fn times_stand_below_their_hours() {
        let mut bundle = rainy_day(2.4);
        for hour in &mut bundle.hourly[9..15] {
            hour.precipitation_mm = Some(1.0);
        }
        let coming = coming_day(&bundle).expect("hours");
        let wet = coming.wet.expect("rain");
        assert_eq!(axis(&bundle.hourly, &wet), "Now 14:00      01:00");
    }

    #[test]
    fn snow_is_not_called_rain() {
        let mut bundle = rainy_day(1.0);
        for hour in &mut bundle.hourly[4..9] {
            hour.weather_code = Some(73);
        }
        let shown = text(&state(), &bundle, (44, 16));
        assert_eq!(shown[5], "Snow from 14:00 to 19:00.");
        assert!(shown[7].starts_with("Snow 90%"), "{shown:?}");
    }

    #[test]
    fn an_old_forecast_says_so_first() {
        let mut state = state();
        state.refresh_meta.state = FreshnessState::Stale;
        let shown = text(&state, &rainy_day(0.2), (44, 16));
        assert_eq!(shown[5], "⚠ Stale · not updated yet");
    }
}
