use super::{
    super::metrics::{Metric, WeatherMetrics},
    HeroScale, Line, Modifier, Rect, Span, Style, Theme,
};

/// Blank cells kept between two columns.
const MIN_COLUMN_GAP: usize = 2;
/// Rows used by the grid itself. The daylight track and the cloud layers follow
/// when there is room.
const GRID_ROWS: usize = 3;

/// Lays the metrics out in columns sized to their content, so no value runs into
/// the next one or falls off the edge.
pub(super) fn build_metric_grid(
    data: &WeatherMetrics,
    daylight: Option<Line<'static>>,
    theme: Theme,
    area: Rect,
    scale: HeroScale,
) -> Vec<Line<'static>> {
    let mut columns = metric_columns(data, theme);
    let width = usize::from(area.width);
    while columns.len() > 1 && required_width(&columns) > width {
        columns.pop();
    }
    let max_gap = if matches!(scale, HeroScale::Deluxe) {
        8
    } else {
        5
    };
    let gap = column_gap(&columns, width, max_gap);
    let mut lines = (0..GRID_ROWS)
        .map(|row| grid_row(&columns, row, gap, theme))
        .collect::<Vec<_>>();
    lines.extend(daylight);
    lines.push(cloud_layer_line(data, theme));
    lines.truncate(usize::from(area.height));
    lines
}

/// Columns in order of importance: narrow areas drop them from the right.
fn metric_columns(data: &WeatherMetrics, theme: Theme) -> Vec<[Metric; GRID_ROWS]> {
    let rain = Metric::new("Rain", data.rain_chance.clone(), theme.info);
    let wind = format!("{} {} {}", data.wind_arrow, data.wind, data.wind_dir);
    let pressure = format!("{}hPa{}", data.pressure, data.pressure_trend);
    vec![
        [rain, data.humidity.clone(), data.cloud.clone()],
        [
            Metric::new("Wind", wind, theme.success),
            Metric::new("Pressure", pressure, theme.warning),
            data.visibility.clone(),
        ],
        [
            data.uv.clone(),
            Metric::new("Dew point", data.dew.clone(), theme.info),
            data.aqi.clone(),
        ],
    ]
}

fn column_width(column: &[Metric; GRID_ROWS]) -> usize {
    column.iter().map(Metric::width).max().unwrap_or(0)
}

fn required_width(columns: &[[Metric; GRID_ROWS]]) -> usize {
    let content = columns.iter().map(column_width).sum::<usize>();
    content + MIN_COLUMN_GAP * columns.len().saturating_sub(1)
}

fn column_gap(columns: &[[Metric; GRID_ROWS]], width: usize, max_gap: usize) -> usize {
    let gaps = columns.len().saturating_sub(1).max(1);
    let spare = width.saturating_sub(required_width(columns)) / gaps;
    (MIN_COLUMN_GAP + spare).min(max_gap)
}

fn grid_row(
    columns: &[[Metric; GRID_ROWS]],
    row: usize,
    gap: usize,
    theme: Theme,
) -> Line<'static> {
    let mut spans = Vec::with_capacity(columns.len() * 3);
    for column in columns {
        let metric = &column[row];
        let padding = column_width(column) - metric.width() + gap;
        spans.extend(metric.spans(theme, Modifier::BOLD));
        spans.push(Span::raw(" ".repeat(padding)));
    }
    Line::from(spans)
}

fn cloud_layer_line(data: &WeatherMetrics, theme: Theme) -> Line<'static> {
    let muted = Style::default().fg(theme.muted_text);
    Line::from(vec![
        Span::styled("Cloud layers ", muted),
        Span::styled(
            data.cloud_layers.clone(),
            Style::default().fg(theme.landmark_neutral),
        ),
        Span::styled("  low/mid/high", muted),
    ])
}

#[cfg(test)]
mod tests {
    use super::super::super::test_support::{sample_bundle, test_cli};
    use super::*;
    use crate::{app::state::AppState, ui::theme::resolved_theme};

    fn grid(width: u16, height: u16) -> Vec<String> {
        let state = AppState::new(&test_cli());
        let theme = resolved_theme(&state);
        let mut data = WeatherMetrics::new(&sample_bundle(), state.units, theme);
        data.aqi = Metric::new("AQI", "210 Very Unhealthy", theme.danger);
        build_metric_grid(
            &data,
            Some(Line::from("sun track")),
            theme,
            Rect::new(0, 0, width, height),
            HeroScale::Standard,
        )
        .iter()
        .map(ToString::to_string)
        .collect()
    }

    #[test]
    fn every_metric_fits_at_every_expanded_width() {
        for width in 48..=140 {
            for line in grid(width, 4) {
                let used = line.trim_end().chars().count();
                assert!(used <= usize::from(width), "{width}: {line}");
            }
        }
    }

    #[test]
    fn columns_start_at_the_same_cell_on_every_row() {
        let lines = grid(80, 4);
        let starts = ["Wind", "Pressure", "Visibility"]
            .iter()
            .zip(&lines)
            .map(|(label, line)| line.find(label).map(|at| line[..at].chars().count()))
            .collect::<Vec<_>>();
        assert!(starts[0].is_some());
        assert!(starts.iter().all(|start| *start == starts[0]), "{starts:?}");
    }

    #[test]
    fn narrow_areas_drop_whole_columns() {
        let wide = grid(80, 4).join("\n");
        let narrow = grid(40, 4).join("\n");
        assert!(wide.contains("Dew point") && wide.contains("Very Unhealthy"));
        assert!(narrow.contains("Pressure") && !narrow.contains("Dew point"));
    }

    #[test]
    fn spare_rows_show_the_daylight_and_then_the_cloud_layers() {
        assert_eq!(grid(80, 3).len(), 3);
        assert_eq!(grid(80, 4)[3], "sun track");
        assert!(grid(80, 5)[4].starts_with("Cloud layers "));
    }
}
