//! Top of the hero panel: the temperature, the condition and the place.

use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::ui::widgets::numerals::large_number;
use crate::{
    app::{settings::Details, state::AppState},
    domain::weather::{
        ForecastBundle, Location, Units, convert_temp, round_temp, weather_code_to_category,
        weather_label_for_time,
    },
    ui::{
        pixel::blend,
        theme::{Theme, condition_color, temp_color},
    },
};

/// Narrower panels write the temperature as plain text.
const NUMERALS_NEED: usize = 30;
const GAP: usize = 2;

/// Three lines at most, with the details to the right of the large number.
pub(super) fn header_lines(
    state: &AppState,
    weather: &ForecastBundle,
    theme: Theme,
    width: usize,
) -> Vec<Line<'static>> {
    let temp = weather.current_temp(state.units);
    let unit = match state.units {
        Units::Celsius => "°C",
        Units::Fahrenheit => "°F",
    };
    if width < NUMERALS_NEED {
        return compact_lines(state, weather, theme, &format!("{temp}{unit}"), width);
    }

    let rows = large_number(temp);
    let taken = rows[0].chars().count() + unit.chars().count() + GAP;
    let room = width.saturating_sub(taken);
    let details = [
        condition_span(weather, theme),
        range_span(state, weather, theme, room),
        place_span(state, weather, theme, room),
    ];
    let color = temp_color(&theme, weather.current.temperature_2m_c);
    rows.into_iter()
        .zip(details)
        .enumerate()
        .map(|(row, (numeral, detail))| {
            let suffix = if row == 0 { unit } else { "  " };
            Line::from(vec![
                Span::styled(numeral, numeral_style(color, row)),
                Span::styled(suffix, bold(color)),
                Span::raw(" ".repeat(GAP)),
                detail,
            ])
        })
        .collect()
}

fn compact_lines(
    state: &AppState,
    weather: &ForecastBundle,
    theme: Theme,
    temp: &str,
    width: usize,
) -> Vec<Line<'static>> {
    let color = temp_color(&theme, weather.current.temperature_2m_c);
    vec![
        Line::from(vec![
            Span::styled(format!("{temp}  "), bold(color)),
            condition_span(weather, theme),
        ]),
        Line::from(range_span(state, weather, theme, width)),
        Line::from(place_span(state, weather, theme, width)),
    ]
}

/// The numerals catch light from above.
fn numeral_style(color: Color, row: usize) -> Style {
    const LIGHT: [f32; 3] = [0.45, 0.2, 0.0];
    let white = match color {
        Color::Rgb(..) => Color::Rgb(255, 255, 255),
        Color::Indexed(_) => Color::Indexed(231),
        named => named,
    };
    Style::default().fg(blend(color, white, LIGHT[row.min(2)]))
}

fn bold(color: Color) -> Style {
    Style::default().fg(color).add_modifier(Modifier::BOLD)
}

fn condition_span(weather: &ForecastBundle, theme: Theme) -> Span<'static> {
    let current = &weather.current;
    let color = condition_color(&theme, weather_code_to_category(current.weather_code));
    Span::styled(
        weather_label_for_time(current.weather_code, current.is_day),
        bold(color),
    )
}

fn range_span(
    state: &AppState,
    weather: &ForecastBundle,
    theme: Theme,
    room: usize,
) -> Span<'static> {
    let feels = round_temp(convert_temp(
        weather.current.apparent_temperature_c,
        state.units,
    ));
    let text = weather.high_low(state.units).map_or_else(
        || format!("Feels {feels}°"),
        |(high, low)| {
            let today = if high == low {
                format!("{high}°")
            } else {
                format!("{low}° to {high}°")
            };
            [
                format!("Feels {feels}°, {today} today"),
                format!("Feels {feels}°, {today}"),
            ]
            .into_iter()
            .find(|text| text.chars().count() <= room)
            .unwrap_or(today)
        },
    );
    Span::styled(text, Style::default().fg(theme.text))
}

fn place_span(
    state: &AppState,
    weather: &ForecastBundle,
    theme: Theme,
    room: usize,
) -> Span<'static> {
    let name = match state.settings.details {
        Details::Few => weather.location.name.clone(),
        Details::All => place_name(&weather.location, room),
    };
    Span::styled(name, Style::default().fg(theme.muted_text))
}

/// The most complete name of a place that fits.
fn place_name(location: &Location, room: usize) -> String {
    let short = location.country.as_ref().map_or_else(
        || location.name.clone(),
        |country| format!("{}, {country}", location.name),
    );
    [location.display_name(), short]
        .into_iter()
        .find(|name| name.chars().count() <= room)
        .unwrap_or_else(|| location.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::pixel::Rgb;
    use crate::{
        test_support::{sample_bundle, state_test_cli},
        ui::theme::resolved_theme,
    };

    fn lines(width: usize) -> Vec<String> {
        let state = AppState::new(&state_test_cli());
        let bundle = sample_bundle();
        header_lines(&state, &bundle, resolved_theme(&state), width)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn details_start_in_the_same_column() {
        let lines = lines(60);
        let starts: Vec<_> = ["Feels", "Stockholm"]
            .iter()
            .zip(&lines[1..])
            .map(|(text, line)| line.find(text).map(|at| line[..at].chars().count()))
            .collect();
        assert!(starts[0].is_some(), "{lines:?}");
        assert_eq!(starts[0], starts[1]);
    }

    #[test]
    fn narrow_panels_use_plain_text() {
        assert!(lines(29)[0].contains("°C"));
        assert!(!lines(29)[0].contains('▀'));
        assert!(lines(30)[0].contains('▀') || lines(30)[0].contains('█'));
    }

    #[test]
    fn long_names_lose_the_region_first() {
        let mut location = Location::from_coords(59.3, 18.0);
        location.name = "Stockholm".to_string();
        location.admin1 = Some("Stockholm County".to_string());
        location.country = Some("Sweden".to_string());
        assert_eq!(place_name(&location, 60), location.display_name());
        assert_eq!(place_name(&location, 20), "Stockholm, Sweden");
        assert_eq!(place_name(&location, 10), "Stockholm");
    }

    #[test]
    fn numerals_fade_from_light_to_the_temperature_color() {
        let color = Color::Rgb(40, 90, 200);
        let top = Rgb::from_color(numeral_style(color, 0).fg.unwrap_or_default());
        let base = Rgb::from_color(numeral_style(color, 2).fg.unwrap_or_default());
        assert!(top.map(Rgb::luma) > base.map(Rgb::luma));
        assert_eq!(numeral_style(Color::Cyan, 0).fg, Some(Color::Cyan));
    }
}
