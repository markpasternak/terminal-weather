use super::{
    ExpandedMetricsData, HeroScale, Line, Modifier, Rect, Span, Style, Theme, expanded_aqi_color,
};
use ratatui::style::Color;

/// Blank cells kept between two columns.
const MIN_COLUMN_GAP: usize = 2;
/// Rows used by the grid itself. The daylight track and the cloud layers follow
/// when there is room.
const GRID_ROWS: usize = 3;

struct Metric {
    label: &'static str,
    value: String,
    color: Color,
}

impl Metric {
    fn new(label: &'static str, value: impl Into<String>, color: Color) -> Self {
        Self {
            label,
            value: value.into(),
            color,
        }
    }

    fn width(&self) -> usize {
        self.label.chars().count() + 1 + self.value.chars().count()
    }
}

/// Lays the metrics out in columns sized to their content, so no value runs into
/// the next one or falls off the edge.
pub(super) fn build_metric_grid(
    data: &ExpandedMetricsData,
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
fn metric_columns(data: &ExpandedMetricsData, theme: Theme) -> Vec<[Metric; GRID_ROWS]> {
    vec![
        [
            Metric::new("Rain", data.precip_probability.clone(), theme.info),
            Metric::new("Humidity", format!("{}%", data.humidity), theme.info),
            Metric::new(
                "Cloud",
                format!("{}%", data.cloud_total),
                theme.landmark_neutral,
            ),
        ],
        [
            Metric::new(
                "Wind",
                format!(
                    "{} {}/{} m/s {}",
                    data.wind_arrow, data.wind, data.gust, data.wind_dir
                ),
                theme.success,
            ),
            Metric::new(
                "Pressure",
                format!("{}hPa{}", data.pressure, data.pressure_trend),
                theme.warning,
            ),
            Metric::new("Visibility", data.visibility.clone(), theme.accent),
        ],
        [
            Metric::new("UV", data.uv_today.clone(), theme.warning),
            Metric::new("Dew point", format!("{}°", data.dew), theme.info),
            Metric::new("AQI", data.aqi.clone(), expanded_aqi_color(data, theme)),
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
        spans.push(Span::styled(
            format!("{} ", metric.label),
            Style::default().fg(theme.muted_text),
        ));
        spans.push(Span::styled(
            metric.value.clone(),
            Style::default()
                .fg(metric.color)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::raw(" ".repeat(padding)));
    }
    Line::from(spans)
}

fn cloud_layer_line(data: &ExpandedMetricsData, theme: Theme) -> Line<'static> {
    let muted = Style::default().fg(theme.muted_text);
    Line::from(vec![
        Span::styled("Cloud layers ", muted),
        Span::styled(
            data.cloud_split.clone(),
            Style::default().fg(theme.landmark_neutral),
        ),
        Span::styled("  low/mid/high", muted),
    ])
}

#[cfg(test)]
mod tests {
    use super::super::super::test_support::{sample_bundle, test_cli};
    use super::super::build_expanded_metrics_data;
    use super::*;
    use crate::{app::state::AppState, ui::theme::resolved_theme};

    fn grid(width: u16, height: u16) -> Vec<String> {
        let state = AppState::new(&test_cli());
        let mut data = build_expanded_metrics_data(&state, &sample_bundle());
        data.aqi = "210 Very Unhealthy".to_string();
        build_metric_grid(
            &data,
            Some(Line::from("sun track")),
            resolved_theme(&state),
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
