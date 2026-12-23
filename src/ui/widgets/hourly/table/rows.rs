//! The rows of the hourly table.

use super::*;
use crate::domain::weather::round_wind_speed;

type CellText = fn(&HourlyForecast) -> String;

/// The rows that fit into `height`, the most important ones first.
pub(super) fn table_rows(
    height: u16,
    slice: &[&HourlyForecast],
    cursor: Option<usize>,
    (state, bundle): (&AppState, &ForecastBundle),
    theme: Theme,
) -> Vec<Row<'static>> {
    let offset = state.hourly_offset;
    let mut rows = vec![time_row(slice, offset, cursor, theme)];
    rows.extend(date_row(slice, offset, theme));
    rows.push(weather_row(slice, bundle, state, theme));
    rows.push(temperature_row(slice, state.units, cursor, theme));
    let metrics = metric_rows(theme).into_iter();
    rows.extend(
        metrics
            .filter(|(needs, ..)| height >= *needs)
            .map(|(_, label, color, text)| {
                let cells = slice.iter().map(|hour| (text(hour), Style::from(color)));
                row(label, cells, theme)
            }),
    );
    rows
}

fn row(
    label: &'static str,
    cells: impl Iterator<Item = (String, Style)>,
    theme: Theme,
) -> Row<'static> {
    let label = Cell::from(label).style(theme.muted_text);
    let cells = cells.map(|(text, style)| Cell::from(text).style(style));
    Row::new(std::iter::once(label).chain(cells))
}

fn time_row(
    slice: &[&HourlyForecast],
    offset: usize,
    cursor: Option<usize>,
    theme: Theme,
) -> Row<'static> {
    let cells = slice.iter().enumerate().map(|(index, hour)| {
        let is_now = index + offset == 0;
        let text = if is_now {
            "Now".to_string()
        } else {
            hour.time.format("%H:%M").to_string()
        };
        let marked = Style::from(theme.accent).add_modifier(Modifier::BOLD);
        let style = match cursor {
            Some(at) if at == index => marked.add_modifier(Modifier::UNDERLINED),
            _ if is_now => marked,
            _ => Style::from(theme.muted_text),
        };
        (text, style)
    });
    row("Time", cells, theme)
}

/// Names the days, if the table shows more than the start of today.
pub(in super::super) fn date_row(
    slice: &[&HourlyForecast],
    offset: usize,
    theme: Theme,
) -> Option<Row<'static>> {
    let changes_day = slice
        .windows(2)
        .any(|pair| pair[0].time.date() != pair[1].time.date());
    if !changes_day && offset == 0 {
        return None;
    }
    let mut shown = None;
    let cells = slice.iter().map(|hour| {
        let date = hour.time.date();
        if shown.replace(date) == Some(date) {
            return ("│".to_string(), Style::from(theme.muted_text));
        }
        let style = Style::from(theme.accent).add_modifier(Modifier::BOLD);
        (format!("▌{}", date.format("%a %d")), style)
    });
    Some(row("Date", cells, theme))
}

fn weather_row(
    slice: &[&HourlyForecast],
    bundle: &ForecastBundle,
    state: &AppState,
    theme: Theme,
) -> Row<'static> {
    let cells = slice.iter().map(|hour| {
        let code = hour.weather_code.unwrap_or(bundle.current.weather_code);
        let is_day = hour.is_day.unwrap_or(bundle.current.is_day);
        let icon = weather_icon(code, state.settings.icon_mode, is_day);
        let color = icon_color(&theme, weather_code_to_category(code));
        (icon.to_string(), Style::from(color))
    });
    row("Wx", cells, theme)
}

fn temperature_row(
    slice: &[&HourlyForecast],
    units: Units,
    cursor: Option<usize>,
    theme: Theme,
) -> Row<'static> {
    let cells = slice.iter().enumerate().map(|(index, hour)| {
        let (text, color) = hour.temperature_2m_c.map_or_else(
            || ("--".to_string(), theme.muted_text),
            |celsius| {
                let degrees = round_temp(convert_temp(celsius, units));
                (format!("{degrees}°"), temp_color(&theme, celsius))
            },
        );
        let mut style = Style::from(color).add_modifier(Modifier::BOLD);
        if cursor == Some(index) {
            style = style.add_modifier(Modifier::UNDERLINED);
        }
        (text, style)
    });
    row("Temp", cells, theme)
}

/// All other rows, each with the panel height from which on it shows.
pub(in super::super) fn metric_rows(theme: Theme) -> [(u16, &'static str, Color, CellText); 8] {
    [
        (5, "P mm", theme.info, precipitation),
        (6, "Gust", theme.warning, gusts),
        (7, "Vis", theme.success, visibility),
        (8, "Cloud", theme.landmark_neutral, clouds),
        (9, "Press", theme.info, pressure),
        (10, "RH", theme.info, humidity),
        (11, "P%", theme.warning, precipitation_chance),
        (12, "Wind", theme.success, wind),
    ]
}

fn precipitation(hour: &HourlyForecast) -> String {
    hour.precipitation_mm.map_or_else(
        || "--.-".to_string(),
        |amount| format!("{:>4.1}", sanitize_precip_mm(amount)),
    )
}

fn gusts(hour: &HourlyForecast) -> String {
    whole(hour.wind_gusts_10m.map(round_wind_speed))
}

fn wind(hour: &HourlyForecast) -> String {
    whole(hour.wind_speed_10m.map(round_wind_speed))
}

fn visibility(hour: &HourlyForecast) -> String {
    let kilometers = |meters: f32| (meters / 1000.0).round() as i32;
    whole(hour.visibility_m.map(kilometers))
}

fn pressure(hour: &HourlyForecast) -> String {
    hour.pressure_msl_hpa
        .map_or_else(|| " -- ".to_string(), |hpa| format!("{hpa:>4.0}"))
}

fn clouds(hour: &HourlyForecast) -> String {
    percent(hour.cloud_cover)
}

fn humidity(hour: &HourlyForecast) -> String {
    percent(hour.relative_humidity_2m)
}

fn precipitation_chance(hour: &HourlyForecast) -> String {
    percent(hour.precipitation_probability)
}

fn whole(value: Option<i32>) -> String {
    value.map_or_else(|| "-- ".to_string(), |value| format!("{value:>3}"))
}

fn percent(value: Option<f32>) -> String {
    value.map_or_else(
        || "-- ".to_string(),
        |value| format!("{:>3}%", value.round() as i32),
    )
}

/// Leaves no negative amounts, nor a negative zero that would print a minus.
pub(in super::super) fn sanitize_precip_mm(value: f32) -> f32 {
    if value > 0.0 { value } else { 0.0 }
}
