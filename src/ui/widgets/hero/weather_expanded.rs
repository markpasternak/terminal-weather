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
    domain::weather::{
        AirQualityCategory, ForecastBundle, HourlyForecast, convert_temp, round_temp,
        round_wind_speed, weather_code_to_category, weather_label_for_time,
    },
    ui::{
        narrative::build_narrative,
        theme::{Theme, condition_color},
    },
};

mod metrics_grid;
mod trends;

use super::{
    shared as hero_shared,
    weather::{
        HeroScale, cloud_layers_from_hourly, compass, format_cloud_layers, format_visibility,
        pressure_trend_marker,
    },
};
use metrics_grid::build_metric_grid;
use trends::{build_expanded_trend_lines, collect_trend_series};

#[derive(Debug)]
struct ExpandedTopData {
    temp: i32,
    unit_symbol: &'static str,
    condition: String,
    condition_color: Color,
    location: String,
    high_low: Option<(i32, i32)>,
    freshness: &'static str,
    freshness_color: Color,
    updated: String,
    timezone: Option<String>,
    fetch_context: Option<String>,
    action_text: String,
    next_change_text: Option<String>,
    confidence_text: String,
}

#[derive(Debug)]
struct ExpandedMetricsData {
    feels: i32,
    dew: i32,
    wind_dir: String,
    wind: i32,
    gust: i32,
    visibility: String,
    pressure: i32,
    pressure_trend: &'static str,
    humidity: i32,
    cloud_total: i32,
    cloud_split: String,
    uv_today: String,
    precip_probability: String,
    sunrise: String,
    sunset: String,
    aqi: String,
    aqi_category: AirQualityCategory,
    aqi_available: bool,
}

#[derive(Debug)]
struct ExpandedTrendsData {
    chart_width: usize,
    temp_values: Vec<f32>,
    pressure_values: Vec<f32>,
    gust_values: Vec<f32>,
    precip_values: Vec<f32>,
    cloud_values: Vec<f32>,
    visibility_values: Vec<f32>,
}

pub fn render_weather_info_expanded(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: Theme,
    weather: &ForecastBundle,
    code: u8,
) {
    let scale = HeroScale::for_area(area);
    let sections = expanded_sections(area);
    let top_area = sections[0];
    let metrics_area = sections[1];
    let trend_area = sections[2];

    let top_data = build_expanded_top_data(state, weather, theme, code);
    let metrics_data = build_expanded_metrics_data(state, weather);

    let trends_data = collect_trend_series(weather, state.units, trend_area, scale);

    frame.render_widget(
        Paragraph::new(apply_top_reveal(
            build_expanded_top_lines(&top_data, theme, usize::from(top_area.width)),
            state.transition_progress(),
        )),
        top_area,
    );

    frame.render_widget(
        Paragraph::new(build_metric_grid(
            &metrics_data,
            theme,
            metrics_area.width,
            metrics_area.height,
            scale,
        )),
        metrics_area,
    );

    frame.render_widget(
        Paragraph::new(build_expanded_trend_lines(
            &trends_data,
            trend_area.height,
            weather,
            theme,
        )),
        trend_area,
    );
}

fn apply_top_reveal(
    lines: Vec<Line<'static>>,
    transition_progress: Option<f32>,
) -> Vec<Line<'static>> {
    let progress = transition_progress.unwrap_or(1.0).clamp(0.0, 1.0);
    if progress >= 0.999 {
        return lines;
    }

    let visible = ((lines.len() as f32) * progress.max(0.3)).ceil() as usize;
    let vertical_offset = ((1.0 - progress) * 2.0).round() as usize;
    let mut revealed = Vec::with_capacity(visible + vertical_offset);
    for _ in 0..vertical_offset {
        revealed.push(Line::from(""));
    }
    revealed.extend(lines.into_iter().take(visible.max(1)));
    revealed
}

fn expanded_sections(area: Rect) -> std::rc::Rc<[Rect]> {
    let (top, metrics, trends) = match area.height {
        20.. => (6, 5, 4),
        16..=19 => (5, 4, 4),
        _ => (4, 4, 3),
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
    code: u8,
) -> ExpandedTopData {
    let (freshness, freshness_color) = freshness_status(state, theme);
    let narrative = build_narrative(state, weather);
    ExpandedTopData {
        temp: weather.current_temp(state.units),
        unit_symbol: if state.units == crate::domain::weather::Units::Celsius {
            "C"
        } else {
            "F"
        },
        condition: weather_label_for_time(code, weather.current.is_day).to_string(),
        condition_color: condition_color(&theme, weather_code_to_category(code)),
        location: weather.location.display_name(),
        high_low: weather.high_low(state.units),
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

fn build_expanded_metrics_data(state: &AppState, weather: &ForecastBundle) -> ExpandedMetricsData {
    let (cloud_low, cloud_mid, cloud_high) =
        cloud_layers_from_hourly(&weather.hourly).unwrap_or((None, None, None));
    let (aqi, aqi_category, aqi_available) = expanded_aqi_summary(weather);
    ExpandedMetricsData {
        feels: round_temp(convert_temp(
            weather.current.apparent_temperature_c,
            state.units,
        )),
        dew: round_temp(convert_temp(weather.current.dew_point_2m_c, state.units)),
        wind_dir: compass(weather.current.wind_direction_10m).to_string(),
        wind: round_wind_speed(weather.current.wind_speed_10m),
        gust: round_wind_speed(weather.current.wind_gusts_10m),
        visibility: format_visibility(weather.current.visibility_m),
        pressure: weather.current.pressure_msl_hpa.round() as i32,
        pressure_trend: pressure_trend_marker(&weather.hourly),
        humidity: weather.current.relative_humidity_2m.round() as i32,
        cloud_total: weather.current.cloud_cover.round() as i32,
        cloud_split: format_cloud_layers(cloud_low, cloud_mid, cloud_high),
        uv_today: expanded_uv_today(weather),
        precip_probability: expanded_precip_probability(&weather.hourly),
        sunrise: expanded_sun_time(weather, |day| day.sunrise),
        sunset: expanded_sun_time(weather, |day| day.sunset),
        aqi,
        aqi_category,
        aqi_available,
    }
}

fn expanded_uv_today(weather: &ForecastBundle) -> String {
    weather
        .daily
        .first()
        .and_then(|day| day.uv_index_max)
        .map(|value| format!("{value:.1}"))
        .unwrap_or_else(|| "--".to_string())
}

fn expanded_sun_time(
    weather: &ForecastBundle,
    projection: impl Fn(&crate::domain::weather::DailyForecast) -> Option<chrono::NaiveDateTime>,
) -> String {
    weather
        .daily
        .first()
        .and_then(projection)
        .map(|value| value.format("%H:%M").to_string())
        .unwrap_or_else(|| "--:--".to_string())
}

/// Lines in order of importance: short areas cut them from the bottom.
fn build_expanded_top_lines(
    data: &ExpandedTopData,
    theme: Theme,
    width: usize,
) -> Vec<Line<'static>> {
    let mut top_lines = vec![
        expanded_temp_condition_line(data, theme),
        expanded_location_line(data, theme),
        expanded_status_line(data, theme, width),
    ];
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

fn expanded_temp_condition_line(data: &ExpandedTopData, theme: Theme) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("{}°{}  ", data.temp, data.unit_symbol),
            Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            data.condition.clone(),
            Style::default()
                .fg(data.condition_color)
                .add_modifier(Modifier::BOLD),
        ),
    ])
}

fn expanded_location_line(data: &ExpandedTopData, theme: Theme) -> Line<'static> {
    if let Some((high, low)) = data.high_low {
        return Line::from(vec![
            Span::styled(
                format!("H:{high}°  L:{low}°  "),
                Style::default().fg(theme.text),
            ),
            Span::styled(data.location.clone(), Style::default().fg(theme.muted_text)),
        ]);
    }
    themed_text_line(&data.location, theme.muted_text)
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

fn expanded_precip_probability(hourly: &[HourlyForecast]) -> String {
    hero_shared::next_precip_probability(hourly)
}

fn expanded_aqi_summary(weather: &ForecastBundle) -> (String, AirQualityCategory, bool) {
    hero_shared::aqi_summary(weather)
}

fn expanded_aqi_color(data: &ExpandedMetricsData, theme: Theme) -> Color {
    hero_shared::aqi_color(theme, data.aqi_category, data.aqi_available)
}

fn expanded_fetch_context(state: &AppState) -> Option<String> {
    hero_shared::fetch_context_line(state, 72)
}

#[cfg(test)]
mod tests;
