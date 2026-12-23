use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use super::super::metrics::{Metric, WeatherMetrics};
use crate::ui::theme::Theme;

/// The metrics in rows of two, for panels without room for the grid.
pub(super) fn metric_lines(
    data: &WeatherMetrics,
    theme: Theme,
    gap: &'static str,
    compact: bool,
) -> Vec<Line<'static>> {
    let row = |metrics: &[&Metric]| {
        let mut spans = Vec::with_capacity(metrics.len() * 3);
        for metric in metrics {
            if !spans.is_empty() {
                spans.push(Span::raw(gap));
            }
            spans.extend(metric.spans(theme, Modifier::empty()));
        }
        Line::from(spans)
    };
    let wind = Metric::new(
        "Wind",
        format!("{} {}", data.wind, data.wind_dir),
        theme.success,
    );
    let pressure = |unit: &str| {
        let value = format!("{}{unit}{}", data.pressure, data.pressure_trend);
        Metric::new("Pressure", value, theme.warning)
    };
    let dew = |color| Metric::new("Dew", data.dew.clone(), color);
    let rain = Metric::new("Precip chance", data.rain_chance.clone(), theme.info);
    if compact {
        return vec![
            row(&[&wind, &data.visibility]),
            row(&[&pressure("")]),
            row(&[&dew(theme.text), &data.humidity]),
            row(&[&rain, &data.aqi]),
        ];
    }
    let mut clouds = row(&[&data.cloud, &data.uv]);
    let layers = Style::default().fg(theme.muted_text);
    clouds
        .spans
        .insert(2, Span::styled(format!(" {}", data.cloud_layers), layers));
    vec![
        row(&[&data.feels, &dew(theme.info)]),
        row(&[&wind, &data.visibility]),
        row(&[&pressure("hPa"), &data.humidity]),
        clouds,
        row(&[&rain, &data.aqi]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::state::AppState,
        test_support::{sample_bundle, state_test_cli},
        ui::theme::resolved_theme,
    };

    fn text(compact: bool) -> Vec<String> {
        let state = AppState::new(&state_test_cli());
        let theme = resolved_theme(&state);
        let data = WeatherMetrics::new(&sample_bundle(), state.units, theme);
        let lines = metric_lines(&data, theme, "  ", compact);
        lines.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn small_panels_get_the_essentials_in_four_rows() {
        let rows = text(true);
        assert_eq!(rows.len(), 4);
        assert!(rows[0].starts_with("Wind ") && rows[0].contains("  Visibility "));
        assert!(rows[1].starts_with("Pressure ") && !rows[1].contains("hPa"));
        assert!(rows[3].contains("AQI "));
    }

    #[test]
    fn larger_panels_add_comfort_and_clouds() {
        let rows = text(false);
        assert_eq!(rows.len(), 5);
        assert!(rows[0].starts_with("Feels ") && rows[0].contains("  Dew "));
        assert!(rows[2].contains("hPa"));
        assert!(rows[3].starts_with("Cloud ") && rows[3].contains("%  UV "));
    }
}
