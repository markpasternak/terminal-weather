#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::map_unwrap_or,
    clippy::must_use_candidate
)]

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    app::state::AppState,
    domain::weather::{ForecastBundle, HourlyForecast, convert_temp, round_wind_speed},
    ui::{narrative::build_narrative, theme::Theme},
};

mod daylight;
mod metrics_grid;
mod trends;

use super::{
    header::header_lines, metrics::WeatherMetrics, shared as hero_shared, weather::HeroScale,
};
use daylight::daylight_line;
use metrics_grid::build_metric_grid;
use trends::build_expanded_trend_lines;

#[derive(Debug)]
struct ExpandedTopData {
    header: Vec<Line<'static>>,
    freshness: &'static str,
    freshness_color: Color,
    updated: String,
    timezone: Option<String>,
    fetch_context: Option<String>,
    action_text: String,
    next_change_text: Option<String>,
    confidence_text: String,
}

pub fn render_weather_info_expanded(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: Theme,
    weather: &ForecastBundle,
) {
    let scale = HeroScale::for_area(area);
    let sections = expanded_sections(area);
    let top_area = sections[0];
    let metrics_area = sections[1];
    let trend_area = sections[2];

    let top_data = build_expanded_top_data(state, weather, theme, usize::from(area.width));
    let metrics = WeatherMetrics::new(weather, state.units, theme);

    frame.render_widget(
        Paragraph::new(hero_shared::reveal_lines(
            build_expanded_top_lines(top_data, theme, usize::from(top_area.width)),
            state.transition_progress(),
            0.3,
            2.0,
        )),
        top_area,
    );

    frame.render_widget(
        Paragraph::new(build_metric_grid(
            &metrics,
            daylight_line(weather, theme, usize::from(metrics_area.width)),
            theme,
            metrics_area,
            scale,
        )),
        metrics_area,
    );

    frame.render_widget(
        Paragraph::new(build_expanded_trend_lines(
            weather,
            state.units,
            trend_area,
            scale.chart_max_width(),
            theme,
        )),
        trend_area,
    );
}

fn expanded_sections(area: Rect) -> std::rc::Rc<[Rect]> {
    let (top, metrics, trends) = match area.height {
        20.. => (7, 5, 4),
        16..=19 => (6, 4, 4),
        _ => (5, 4, 3),
    };
    Layout::vertical([
        Constraint::Length(top),
        Constraint::Length(metrics),
        Constraint::Min(trends),
    ])
    .split(area)
}

fn build_expanded_top_data(
    state: &AppState,
    weather: &ForecastBundle,
    theme: Theme,
    width: usize,
) -> ExpandedTopData {
    let (freshness, freshness_color) = freshness_status(state, theme);
    let narrative = build_narrative(state, weather);
    ExpandedTopData {
        header: header_lines(state, weather, theme, width),
        freshness,
        freshness_color,
        updated: hero_shared::updated_age_label(state),
        timezone: weather.location.timezone.clone(),
        fetch_context: expanded_fetch_context(state),
        action_text: narrative.now_action,
        next_change_text: Some(narrative.next_change),
        confidence_text: format!(
            "{} Confidence {} · {}",
            narrative.confidence_symbol,
            narrative.confidence.label(),
            narrative.reliability
        ),
    }
}

fn freshness_status(state: &AppState, theme: Theme) -> (&'static str, Color) {
    match state.refresh_meta.state {
        crate::resilience::freshness::FreshnessState::Fresh => ("Fresh", theme.success),
        crate::resilience::freshness::FreshnessState::Stale => ("⚠ Stale", theme.warning),
        crate::resilience::freshness::FreshnessState::Offline => ("⚠ Offline", theme.danger),
    }
}

/// Lines in order of importance: short areas cut them from the bottom.
fn build_expanded_top_lines(
    mut data: ExpandedTopData,
    theme: Theme,
    width: usize,
) -> Vec<Line<'static>> {
    let mut top_lines = std::mem::take(&mut data.header);
    top_lines.push(expanded_status_line(&data, theme, width));
    if let Some(fetch_context) = &data.fetch_context {
        top_lines.push(themed_text_line(fetch_context, theme.warning));
    }
    top_lines.push(themed_bold_text_line(&data.action_text, theme.accent));
    if let Some(next_change) = &data.next_change_text {
        top_lines.push(themed_text_line(next_change, theme.info));
    }
    top_lines.push(themed_text_line(&data.confidence_text, theme.muted_text));
    top_lines
}

fn expanded_status_line(data: &ExpandedTopData, theme: Theme, width: usize) -> Line<'static> {
    let updated = format!(" · {}", data.updated);
    let used = data.freshness.chars().count() + updated.chars().count();
    // The time zone is a detail: show it whole or not at all.
    let timezone = data
        .timezone
        .as_ref()
        .map(|timezone| format!(" · {timezone}"))
        .filter(|timezone| used + timezone.chars().count() <= width)
        .unwrap_or_default();
    Line::from(vec![
        Span::styled(
            data.freshness,
            Style::default()
                .fg(data.freshness_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(updated, Style::default().fg(theme.muted_text)),
        Span::styled(timezone, Style::default().fg(theme.muted_text)),
    ])
}

fn themed_text_line(text: &str, color: Color) -> Line<'static> {
    Line::from(Span::styled(text.to_string(), Style::default().fg(color)))
}

fn themed_bold_text_line(text: &str, color: Color) -> Line<'static> {
    Line::from(Span::styled(
        text.to_string(),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    ))
}

fn expanded_fetch_context(state: &AppState) -> Option<String> {
    hero_shared::fetch_context_line(state, 72)
}

#[cfg(test)]
mod tests;
