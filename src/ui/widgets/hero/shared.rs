use chrono::Local;
use ratatui::style::Color;
use std::fmt::Write as _;

use crate::{
    app::state::AppState,
    domain::weather::{AirQualityCategory, ForecastBundle, HourlyForecast},
    resilience::freshness::FreshnessState,
    ui::theme::Theme,
};

pub(super) fn last_updated_label(state: &AppState, weather: &ForecastBundle) -> String {
    let timezone = weather.location.timezone.as_deref().unwrap_or("--");
    let updated = last_update(state).map_or_else(
        || "--:-- local".to_string(),
        |(time, minutes)| format!("{time} local ({minutes}m ago)"),
    );
    format!("Last updated: {updated} · City TZ {timezone}")
}

/// Short form for the status line, such as `updated 14:05 (3m ago)`.
pub(super) fn updated_age_label(state: &AppState) -> String {
    last_update(state).map_or_else(
        || "not updated yet".to_string(),
        |(time, minutes)| format!("updated {time} ({minutes}m ago)"),
    )
}

/// Local clock time and age in minutes of the last successful fetch.
fn last_update(state: &AppState) -> Option<(String, i64)> {
    let last_success = state.refresh_meta.last_success?;
    let minutes = state.refresh_meta.age_minutes().unwrap_or(0).max(0);
    let time = last_success.with_timezone(&Local).format("%H:%M");
    Some((time.to_string(), minutes))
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
        .find_map(|hour| hour.precipitation_probability)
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
    use super::summarize_error;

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
