use super::super::test_support::{
    assert_fetch_context_suppressed_when_fresh,
    assert_fetch_context_truncates_long_multiline_errors, assert_last_updated_placeholder,
    sample_bundle, test_cli,
};
use super::{fetch_context_line, freshness_flag, last_updated_label};
use crate::{
    app::state::AppState,
    cli::ThemeArg,
    domain::weather::RefreshMetadata,
    resilience::freshness::FreshnessState,
    ui::theme::{ColorCapability, theme_for},
};
use chrono::{Duration, Utc};

#[test]
fn freshness_flag_warns_on_stale() {
    let mut state = AppState::new(&test_cli());
    state.refresh_meta.state = FreshnessState::Stale;
    let theme = theme_for(
        crate::domain::weather::WeatherCategory::Unknown,
        false,
        ColorCapability::TrueColor,
        ThemeArg::Auto,
    );

    let flag = freshness_flag(&state, theme).expect("stale flag");
    assert_eq!(flag.0, "⚠ stale");
}

#[test]
fn last_updated_label_includes_timezone() {
    let mut state = AppState::new(&test_cli());
    state.refresh_meta = RefreshMetadata {
        last_success: Some(Utc::now() - Duration::minutes(3)),
        ..RefreshMetadata::default()
    };
    let weather = sample_bundle();
    let label = last_updated_label(&state, &weather);
    assert!(label.contains("TZ Europe/Stockholm"));
}

#[test]
fn fetch_context_line_shows_retry_when_available() {
    let mut state = AppState::new(&test_cli());
    state.refresh_meta.state = FreshnessState::Offline;
    state.last_error = Some("network timeout".to_string());
    state.refresh_meta.schedule_retry_in(30);

    let line = fetch_context_line(&state).expect("fetch context line");
    assert!(line.contains("network timeout"));
    assert!(line.contains("retry in"));
}

#[test]
fn last_updated_label_without_success_uses_placeholder() {
    assert_last_updated_placeholder(last_updated_label, "Last updated: --:-- local");
}

#[test]
fn fetch_context_line_is_suppressed_when_fresh() {
    assert_fetch_context_suppressed_when_fresh(fetch_context_line);
}

#[test]
fn fetch_context_line_truncates_long_multiline_errors() {
    assert_fetch_context_truncates_long_multiline_errors(fetch_context_line);
}
