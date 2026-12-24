#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use chrono::Local;
use ratatui::{style::Color, text::Line};
use std::fmt::Write as _;

use crate::{
    app::state::AppState,
    domain::weather::{AirQualityCategory, ForecastBundle, HourlyForecast},
    resilience::freshness::FreshnessState,
    ui::theme::Theme,
};

/// Lets text settle into place after a change: rows come in one by one, from
/// `least` of them on, while all of them rise by `rise` rows.
pub(super) fn reveal_lines(
    lines: Vec<Line<'static>>,
    progress: Option<f32>,
    least: f32,
    rise: f32,
) -> Vec<Line<'static>> {
    let progress = progress.unwrap_or(1.0).clamp(0.0, 1.0);
    if progress >= 0.999 {
        return lines;
    }
    let visible = ((lines.len() as f32) * progress.max(least)).ceil() as usize;
    let above = ((1.0 - progress) * rise).round() as usize;
    let mut revealed = vec![Line::default(); above];
    revealed.extend(lines.into_iter().take(visible.max(1)));
    revealed
}

pub(super) fn last_updated_label(state: &AppState, weather: &ForecastBundle) -> String {
    let timezone = weather.location.timezone.as_deref().unwrap_or("--");
    let updated = last_update(state).map_or_else(
        || "--:-- local".to_string(),
        |(time, age)| format!("{time} local ({age} ago)"),
    );
    format!("Last updated: {updated} · City TZ {timezone}")
}

/// Short form for the status line, such as `updated 14:05 (3m ago)`.
pub(super) fn updated_age_label(state: &AppState) -> String {
    last_update(state).map_or_else(
        || "not updated yet".to_string(),
        |(time, age)| format!("updated {time} ({age} ago)"),
    )
}

/// Local clock time and age of the last successful fetch.
fn last_update(state: &AppState) -> Option<(String, String)> {
    let last_success = state.refresh_meta.last_success?;
    let age = state.refresh_meta.age_label()?;
    let time = last_success.with_timezone(&Local).format("%H:%M");
    Some((time.to_string(), age))
}

pub(super) fn fetch_context_line(state: &AppState, max_len: usize) -> Option<String> {
    let error = state.last_error.as_ref()?;
    if matches!(state.refresh_meta.state, FreshnessState::Fresh) {
        return None;
    }
    let mut context = format!("Last fetch failed: {}", summarize_error(error, max_len));
    if let Some(retry_secs) = state.refresh_meta.retry_in_seconds() {
        let _ = write!(context, " · retry in {retry_secs}s");
    }
    Some(context)
}

pub(super) fn summarize_error(error: &str, max_len: usize) -> String {
    let first_line = error.lines().next().unwrap_or_default();
    let text = first_line.trim();
    if text.chars().count() <= max_len {
        return text.to_string();
    }

    // Performance Optimization: Truncate string by finding the correct byte boundary
    // corresponding to the target character count using char_indices. This allows a
    // single memory allocation and string slice, eliminating the overhead of iterating
    // over chars and repeatedly pushing to a new String.
    if let Some((byte_idx, _)) = text.char_indices().nth(max_len.saturating_sub(1)) {
        let mut out = String::with_capacity(byte_idx + 3);
        out.push_str(&text[..byte_idx]);
        out.push('…');
        return out;
    }
    text.to_string()
}

pub(super) fn next_precip_probability(hourly: &[HourlyForecast]) -> String {
    hourly
        .iter()
        .take(12)
        .filter_map(|hour| hour.precipitation_probability)
        .max_by(f32::total_cmp)
        .map_or_else(
            || "--".to_string(),
            |value| format!("{}%", value.round() as i32),
        )
}

pub(super) fn aqi_summary(weather: &ForecastBundle) -> (String, AirQualityCategory, bool) {
    let Some(reading) = weather.air_quality.as_ref() else {
        return ("N/A".to_string(), AirQualityCategory::Unknown, false);
    };

    (
        format!("{} {}", reading.display_value(), reading.category.label()),
        reading.category,
        true,
    )
}

pub(super) fn aqi_color(theme: Theme, category: AirQualityCategory, available: bool) -> Color {
    if !available {
        return theme.muted_text;
    }

    match category {
        AirQualityCategory::Good => theme.success,
        AirQualityCategory::Moderate => theme.warning,
        AirQualityCategory::UnhealthySensitive
        | AirQualityCategory::Unhealthy
        | AirQualityCategory::VeryUnhealthy
        | AirQualityCategory::Hazardous => theme.danger,
        AirQualityCategory::Unknown => theme.muted_text,
    }
}

#[cfg(test)]
mod tests {
    use super::{Line, reveal_lines, summarize_error};

    #[test]
    fn text_settles_into_place() {
        let lines = vec![Line::from("a"), Line::from("b"), Line::from("c")];
        assert_eq!(reveal_lines(lines.clone(), None, 0.3, 2.0), lines);
        let start = reveal_lines(lines.clone(), Some(0.0), 0.3, 2.0);
        assert_eq!(start, [Line::default(), Line::default(), Line::from("a")]);
        assert_eq!(reveal_lines(lines.clone(), Some(1.0), 0.3, 2.0), lines);
    }

    #[test]
    fn summarize_error_keeps_short_first_line() {
        assert_eq!(summarize_error("plain failure", 40), "plain failure");
        assert_eq!(summarize_error("first line\nsecond line", 40), "first line");
    }

    #[test]
    fn summarize_error_truncates_on_char_boundary() {
        let error = "åäö-fel med väldigt lång beskrivning här";
        let summary = summarize_error(error, 10);
        assert_eq!(summary.chars().count(), 10);
        assert!(summary.ends_with('…'), "got: {summary}");
        assert!(summary.starts_with("åäö-fel"), "got: {summary}");
    }

    #[test]
    fn summarize_error_handles_empty_input() {
        assert_eq!(summarize_error("", 10), "");
    }
}
