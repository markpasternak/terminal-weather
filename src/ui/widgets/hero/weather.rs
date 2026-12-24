#![allow(
    clippy::comparison_chain,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::map_unwrap_or,
    clippy::must_use_candidate
)]

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    app::{settings::Details, state::AppState},
    domain::weather::ForecastBundle,
    ui::{narrative::build_narrative, theme::Theme},
};

mod metric_lines;

use metric_lines::metric_lines;

use super::{calm, header::header_lines, metrics::WeatherMetrics, shared as hero_shared, tidy};

/// The smallest area with the longer list of values, as columns and rows.
const ROOMY: (u16, u16) = (56, 9);

pub fn render_weather_info(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    weather: &ForecastBundle,
    theme: Theme,
) {
    let has_room = |(columns, rows)| area.width >= columns && area.height >= rows;
    let size = (usize::from(area.width), usize::from(area.height));
    let lines = match state.settings.details {
        Details::Few => calm::lines(state, weather, theme, size),
        Details::All if has_room(tidy::NEEDS) => tidy::lines(state, weather, theme, size),
        Details::All => build_weather_lines(state, weather, theme, size.0, has_room(ROOMY)),
    };
    let lines = hero_shared::reveal_lines(lines, state.transition_progress(), 0.22, 2.5);
    frame.render_widget(Paragraph::new(lines), area);
}

fn build_weather_lines(
    state: &AppState,
    weather: &ForecastBundle,
    theme: Theme,
    width: usize,
    is_roomy: bool,
) -> Vec<Line<'static>> {
    let mut lines = header_lines(state, weather, theme, width);
    append_insight_lines(&mut lines, state, weather, theme);
    let metrics = WeatherMetrics::new(weather, state.units, theme);
    lines.extend(metric_lines(&metrics, theme, !is_roomy));
    if let Some((flag, color)) = freshness_flag(state, theme) {
        lines.push(Line::from(Span::styled(
            flag,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )));
    }
    if let Some(fetch_context) = fetch_context_line(state) {
        lines.push(Line::from(Span::styled(
            fetch_context,
            Style::default().fg(theme.warning),
        )));
    }
    lines.push(Line::from(Span::styled(
        last_updated_label(state, weather),
        Style::default().fg(theme.muted_text),
    )));
    lines
}

fn append_insight_lines(
    lines: &mut Vec<Line<'static>>,
    state: &AppState,
    weather: &ForecastBundle,
    theme: Theme,
) {
    let narrative = build_narrative(state, weather);
    lines.push(Line::from(Span::styled(
        narrative.now_action,
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        narrative.next_change,
        Style::default().fg(theme.info),
    )));
    lines.push(Line::from(Span::styled(
        narrative.next_6h,
        Style::default().fg(theme.muted_text),
    )));
    lines.push(Line::from(Span::styled(
        format!(
            "{} Confidence {} · {}",
            narrative.confidence_symbol,
            narrative.confidence.label(),
            narrative.reliability
        ),
        Style::default().fg(theme.muted_text),
    )));
}

fn freshness_flag(state: &AppState, theme: Theme) -> Option<(&'static str, Color)> {
    match state.refresh_meta.state {
        crate::resilience::freshness::FreshnessState::Fresh => None,
        crate::resilience::freshness::FreshnessState::Stale => Some(("⚠ stale", theme.warning)),
        crate::resilience::freshness::FreshnessState::Offline => Some(("⚠ offline", theme.danger)),
    }
}

fn last_updated_label(state: &AppState, weather: &ForecastBundle) -> String {
    hero_shared::last_updated_label(state, weather)
}

fn fetch_context_line(state: &AppState) -> Option<String> {
    hero_shared::fetch_context_line(state, 68)
}

#[cfg(test)]
mod tests;
