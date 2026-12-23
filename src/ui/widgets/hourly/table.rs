use super::*;
use crate::ui::pixel::label::lay_over;

mod rows;

pub(super) use rows::sanitize_precip_mm;
use rows::table_rows;
#[cfg(test)]
pub(super) use rows::{date_row, metric_rows};

pub(super) fn render_table_mode(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    bundle: &ForecastBundle,
    slice: &[&HourlyForecast],
    theme: Theme,
) {
    let panel_style = Style::default().fg(theme.text);
    let label_width = table_label_width(area.width);
    let offset = state.hourly_offset;
    let cursor_in_view = cursor_in_view(state.hourly_cursor, offset, slice.len());
    let rows = table_rows(area.height, slice, cursor_in_view, (state, bundle), theme);
    let table = build_hourly_table(area.width, slice, rows, panel_style, label_width);

    let insight =
        crate::domain::weather::derive_nowcast_insight(bundle, state.units, &state.refresh_meta);
    let (table_area, detail_area, window_area) = split_table_and_detail_areas(area);
    if let Some(colors) = scene_colors(state) {
        let label_width = label_width.min(table_area.width);
        let behind = Rect {
            x: table_area.x + label_width,
            width: table_area.width - label_width,
            ..table_area
        };
        let hours = offset..offset + slice.len();
        sky::render_behind(frame, behind, state, bundle, hours, (theme, colors));
        lay_over(frame, table_area, table, colors);
    } else {
        frame.render_widget(table, table_area);
    }
    let detail_text = cursor_detail_text(
        state,
        bundle,
        slice,
        offset,
        cursor_in_view,
        &insight.action_text,
    );
    if let (Some(area), Some(text)) = (detail_area, detail_text) {
        frame.render_widget(Line::styled(text, theme.muted_text), area);
    }
    if let Some(area) = window_area {
        let summary = format_window_details(&insight.next_6h_summary);
        frame.render_widget(Line::styled(summary, theme.info), area);
    }
}

const fn table_label_width(width: u16) -> u16 {
    if width >= 92 { 7 } else { 6 }
}

const fn cursor_in_view(hourly_cursor: usize, offset: usize, visible_len: usize) -> Option<usize> {
    if hourly_cursor >= offset && hourly_cursor < offset + visible_len {
        Some(hourly_cursor - offset)
    } else {
        None
    }
}

fn build_hourly_table(
    area_width: u16,
    slice: &[&HourlyForecast],
    rows: Vec<Row<'static>>,
    panel_style: Style,
    label_width: u16,
) -> Table<'static> {
    let column_spacing = if area_width >= 140 {
        2
    } else {
        u16::from(area_width >= 104)
    };
    let mut widths = vec![Constraint::Length(label_width)];
    widths.extend(vec![
        Constraint::Ratio(1, slice.len().max(1) as u32);
        slice.len()
    ]);
    Table::new(rows, widths)
        .column_spacing(column_spacing)
        .style(panel_style)
}

fn split_table_and_detail_areas(area: Rect) -> (Rect, Option<Rect>, Option<Rect>) {
    if area.height < 8 {
        return (area, None, None);
    }
    if area.height >= 9 && area.width >= 96 {
        let chunks = Layout::vertical([
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(area);
        return (chunks[0], Some(chunks[1]), Some(chunks[2]));
    }
    let chunks = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(area);
    (chunks[0], Some(chunks[1]), None)
}

fn cursor_detail_text(
    state: &AppState,
    bundle: &ForecastBundle,
    slice: &[&HourlyForecast],
    offset: usize,
    cursor_in_view: Option<usize>,
    action_text: &str,
) -> Option<String> {
    let (cursor_idx, hour) = selected_cursor_hour(slice, cursor_in_view)?;
    let temp = cursor_temp_text(hour, state.units);
    let gust = cursor_gust_text(hour);
    let precip = cursor_precip_probability_text(hour);
    let mm = cursor_precip_mm_text(hour);
    let decision = strip_action_prefix(action_text);
    let why = format!(
        "focus {} {} is {}",
        offset + cursor_idx,
        hour.time.format("%a %H:%M"),
        weather_label_for_time(
            hour.weather_code.unwrap_or(bundle.current.weather_code),
            hour.is_day.unwrap_or(bundle.current.is_day),
        ),
    );
    let details = format!("temp {temp} · P% {precip} · P {mm}mm · gust {gust}");
    Some(format_decision_line(decision, &why, &details))
}

fn selected_cursor_hour<'a>(
    slice: &'a [&'a HourlyForecast],
    cursor_in_view: Option<usize>,
) -> Option<(usize, &'a HourlyForecast)> {
    let cursor_idx = cursor_in_view.or_else(|| (!slice.is_empty()).then_some(0))?;
    slice
        .get(cursor_idx)
        .copied()
        .map(|hour| (cursor_idx, hour))
}

fn cursor_temp_text(hour: &HourlyForecast, units: Units) -> String {
    hour.temperature_2m_c.map_or_else(
        || "--".to_string(),
        |value| format!("{}°", round_temp(convert_temp(value, units))),
    )
}

fn cursor_gust_text(hour: &HourlyForecast) -> String {
    wind_reference(hour).map_or_else(
        || "--".to_string(),
        |value| format!("{}m/s", crate::domain::weather::round_wind_speed(value)),
    )
}

fn cursor_precip_probability_text(hour: &HourlyForecast) -> String {
    hour.precipitation_probability
        .map_or_else(|| "--".to_string(), |value| format!("{value:.0}%"))
}

fn cursor_precip_mm_text(hour: &HourlyForecast) -> String {
    hour.precipitation_mm.map_or_else(
        || "--.-".to_string(),
        |value| format!("{:.1}", value.max(0.0)),
    )
}

fn strip_action_prefix(action_text: &str) -> &str {
    action_text
        .strip_prefix("Now action: ")
        .unwrap_or(action_text)
}

fn format_decision_line(decision: &str, why: &str, details: &str) -> String {
    format!("Do: {decision} · Why: {why} · Details: {details}")
}

fn format_window_details(next_6h_summary: &str) -> String {
    let summary = next_6h_summary
        .strip_prefix("Next 6h: ")
        .unwrap_or(next_6h_summary);
    format!("Details: next 6h {summary}")
}

fn wind_reference(hour: &HourlyForecast) -> Option<f32> {
    hour.wind_gusts_10m.or(hour.wind_speed_10m)
}

#[cfg(test)]
mod tests {
    use super::{format_decision_line, format_window_details, strip_action_prefix};

    #[test]
    fn strip_action_prefix_removes_now_action_label() {
        assert_eq!(
            strip_action_prefix("Now action: layer up for cold (2°C)"),
            "layer up for cold (2°C)"
        );
    }

    #[test]
    fn format_decision_line_orders_sections_consistently() {
        let line = format_decision_line("layer up", "focus Sun 23:00 is overcast", "temp -2°");
        assert_eq!(
            line,
            "Do: layer up · Why: focus Sun 23:00 is overcast · Details: temp -2°"
        );
    }

    #[test]
    fn format_window_details_strips_existing_prefix() {
        let details = format_window_details("Next 6h: P 1.2mm · Pmax 70%");
        assert_eq!(details, "Details: next 6h P 1.2mm · Pmax 70%");
    }
}
