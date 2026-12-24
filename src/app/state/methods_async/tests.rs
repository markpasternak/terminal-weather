use super::*;
use crate::app::settings::Details;
use chrono::Duration;
use tempfile::tempdir;
use tokio::sync::mpsc;

fn state() -> AppState {
    AppState::new(&crate::test_support::state_test_cli())
}

fn weather_state_with_hours(count: usize) -> AppState {
    let mut state = state();
    let mut bundle = crate::test_support::sample_bundle();
    let base = bundle.hourly[0].clone();
    let hourly = (0..count)
        .map(|idx| {
            let mut item = base.clone();
            item.time = base.time + Duration::hours(i64::try_from(idx).unwrap_or(0));
            item
        })
        .collect::<Vec<_>>();
    bundle.hourly = hourly;
    state.weather = Some(bundle);
    state
}

#[test]
fn command_from_char_maps_known_commands() {
    assert_eq!(command_from_char('q'), Some(KeyCommand::Quit));
    assert_eq!(command_from_char('s'), Some(KeyCommand::OpenSettings));
    assert_eq!(command_from_char('l'), Some(KeyCommand::OpenCityPicker));
    assert_eq!(command_from_char('r'), Some(KeyCommand::Refresh));
    assert_eq!(
        command_from_char('f'),
        Some(KeyCommand::SetUnits(Units::Fahrenheit))
    );
    assert_eq!(
        command_from_char('c'),
        Some(KeyCommand::SetUnits(Units::Celsius))
    );
    assert_eq!(
        command_from_char('v'),
        Some(KeyCommand::Cycle(Choice::HourlyView))
    );
    assert_eq!(
        command_from_char('h'),
        Some(KeyCommand::Cycle(Choice::HeroVisual))
    );
    assert_eq!(
        command_from_char('d'),
        Some(KeyCommand::Cycle(Choice::Details))
    );
    assert_eq!(command_from_char('z'), Some(KeyCommand::ToggleFullScreen));
    assert_eq!(
        command_from_char('m'),
        Some(KeyCommand::Cycle(Choice::Sound))
    );
    assert_eq!(command_from_char('='), Some(KeyCommand::ChangeVolume(1)));
    assert_eq!(command_from_char('x'), None);
}

#[tokio::test]
async fn control_shortcuts_emit_expected_events() {
    let state = state();
    let (tx, mut rx) = mpsc::channel(4);

    assert!(
        state
            .handle_control_shortcuts(
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
                &tx
            )
            .await
            .expect("ctrl+c")
    );
    assert!(matches!(rx.recv().await, Some(AppEvent::Quit)));

    assert!(
        state
            .handle_control_shortcuts(
                KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL),
                &tx
            )
            .await
            .expect("ctrl+l")
    );
    assert!(matches!(rx.recv().await, Some(AppEvent::ForceRedraw)));
}

#[tokio::test]
async fn global_main_key_handles_help_and_escape() {
    let mut state = state();
    let (tx, mut rx) = mpsc::channel(4);

    assert!(
        state
            .handle_global_main_key(KeyCode::F(1), &tx)
            .await
            .expect("f1")
    );
    assert!(state.help_open);

    assert!(
        state
            .handle_global_main_key(KeyCode::Esc, &tx)
            .await
            .expect("esc")
    );
    assert!(matches!(rx.recv().await, Some(AppEvent::Quit)));
}

#[test]
fn hourly_navigation_moves_and_clamps_bounds() {
    let mut state = weather_state_with_hours(24);
    state.viewport_width = 80;

    for _ in 0..100 {
        let _ = state.handle_hourly_navigation_key(KeyCode::Right);
    }
    let max = state
        .weather
        .as_ref()
        .map_or(0, |w| w.hourly.len().saturating_sub(1));
    assert!(state.hourly_cursor <= max);
    assert!(state.hourly_offset <= state.hourly_cursor);

    for _ in 0..100 {
        let _ = state.handle_hourly_navigation_key(KeyCode::Left);
    }
    assert_eq!(state.hourly_cursor, 0);
    assert_eq!(state.hourly_offset, 0);
}

#[test]
fn open_helpers_toggle_expected_modal_state() {
    let mut state = state();
    state.open_help_overlay();
    assert!(state.help_open);
    assert!(!state.settings_open);
    assert!(!state.city_picker_open);

    state.open_settings_panel();
    assert!(state.settings_open);
    assert!(!state.help_open);
    assert!(!state.city_picker_open);

    state.open_city_picker();
    assert!(state.city_picker_open);
    assert!(!state.settings_open);
    assert!(!state.help_open);
    assert_eq!(state.city_history_selected, 0);
}

#[tokio::test]
async fn handle_char_command_cycles_hourly_view() {
    let mut state = state();
    let (tx, _rx) = mpsc::channel(2);
    let cli = crate::test_support::state_test_cli();
    assert_eq!(state.hourly_view_mode, HourlyViewMode::Chart);
    state
        .handle_char_command(
            KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE),
            &tx,
            &cli,
        )
        .await
        .expect("v command");
    assert_eq!(state.hourly_view_mode, HourlyViewMode::Table);
}

#[test]
fn hero_visuals_come_in_a_circle_and_paintings_need_scenes() {
    use HeroVisualArg::{AtmosCanvas, Gallery, GaugeCluster, SkyObservatory};
    let four_from_landscape = |draws_scenes| {
        std::iter::successors(Some(AtmosCanvas), |visual| {
            Some(next_hero_visual(*visual, draws_scenes))
        })
        .skip(1)
        .take(4)
        .collect::<Vec<_>>()
    };
    let all = [Gallery, GaugeCluster, SkyObservatory, AtmosCanvas];
    assert_eq!(four_from_landscape(true), all);
    assert_eq!(four_from_landscape(false)[..3], all[1..]);
}

#[tokio::test]
async fn h_shows_the_next_hero_visual() {
    let mut state = state();
    state.color_mode = ColorArg::Never;
    let (tx, _rx) = mpsc::channel(2);
    let cli = crate::test_support::state_test_cli();
    let key = KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE);
    let pressed = state.handle_char_command(key, &tx, &cli).await;
    assert!(pressed.is_ok() && state.settings.hero_visual == HeroVisualArg::GaugeCluster);
}

#[tokio::test]
async fn d_shows_all_details_and_hides_them_again() {
    let mut state = state();
    let (tx, _rx) = mpsc::channel(2);
    let cli = crate::test_support::state_test_cli();
    for expected in [Details::All, Details::Few] {
        let key = KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE);
        let pressed = state.handle_char_command(key, &tx, &cli).await;
        pressed.expect("d command");
        assert_eq!(state.settings.details, expected);
    }
}

#[test]
fn panel_focus_keys_cycle_focus() {
    let mut state = state();
    assert_eq!(state.panel_focus, PanelFocus::Hourly);
    assert!(state.handle_panel_focus_key(KeyCode::Tab));
    assert_eq!(state.panel_focus, PanelFocus::Daily);
    assert!(state.handle_panel_focus_key(KeyCode::BackTab));
    assert_eq!(state.panel_focus, PanelFocus::Hourly);
}

#[tokio::test]
async fn command_bar_executes_view_command() {
    let mut state = state();
    let (tx, _rx) = mpsc::channel(4);
    let cli = crate::test_support::state_test_cli();

    state
        .handle_main_key_press(
            KeyEvent::new(KeyCode::Char(':'), KeyModifiers::NONE),
            &tx,
            &cli,
        )
        .await
        .expect("open command bar");
    assert!(state.command_bar.open);

    state.command_bar.buffer = ":view chart".to_string();
    state.execute_command_bar(&tx, &cli).await;
    assert_eq!(state.hourly_view_mode, HourlyViewMode::Chart);
    assert!(!state.command_bar.open);
}

#[test]
fn try_select_pending_location_requires_selecting_mode() {
    let mut state = state();
    let location = Location::from_coords(59.3, 18.0);
    state.pending_locations = vec![location];
    state.mode = AppMode::Ready;
    let (tx, _rx) = mpsc::channel(2);
    assert!(!state.try_select_pending_location(KeyCode::Char('1'), &tx));
    assert_eq!(state.pending_locations.len(), 1);
}

#[tokio::test]
async fn try_select_pending_location_consumes_selected_entry() {
    let mut state = state();
    state.forecast_url_override = Some("http://127.0.0.1:1".to_string());
    state.air_quality_url_override = Some("http://127.0.0.1:1".to_string());
    let mut location = Location::from_coords(59.3, 18.0);
    location.name = "Stockholm".to_string();
    state.pending_locations = vec![location];
    state.mode = AppMode::SelectingLocation;
    let (tx, _rx) = mpsc::channel(2);
    assert!(state.try_select_pending_location(KeyCode::Char('1'), &tx));
    assert_eq!(state.mode, AppMode::Loading);
    assert!(state.pending_locations.is_empty());
    assert_eq!(
        state
            .selected_location
            .as_ref()
            .map(|loc| loc.name.as_str()),
        Some("Stockholm")
    );
}

#[test]
fn sync_handlers_update_mode_and_flags() {
    let mut state = state();
    let (tx, _rx) = mpsc::channel(2);

    state.handle_sync_event(AppEvent::FetchStarted, &tx);
    assert!(state.fetch_in_flight);

    state.handle_sync_event(
        AppEvent::GeocodeResolved(GeocodeResolution::NotFound("Missing".to_string())),
        &tx,
    );
    assert_eq!(state.mode, AppMode::Error);
    assert!(
        state
            .last_error
            .as_deref()
            .is_some_and(|msg| msg.contains("Missing"))
    );

    state.handle_sync_event(AppEvent::Quit, &tx);
    assert_eq!(state.mode, AppMode::Quit);
}

#[test]
fn update_check_scheduling_respects_cli_and_interval() {
    let now = 2_000_000;
    let cli = crate::test_support::state_test_cli();
    assert!(super::lifecycle::should_schedule_update_check(
        &cli, None, now
    ));
    assert!(!super::lifecycle::should_schedule_update_check(
        &cli,
        Some(now - 60),
        now
    ));

    let mut demo_cli = cli.clone();
    demo_cli.demo = true;
    assert!(!super::lifecycle::should_schedule_update_check(
        &demo_cli, None, now
    ));
}

#[test]
fn update_check_finished_updates_state_and_persists_metadata() {
    let mut state = state();
    let dir = tempdir().expect("create tempdir");
    state.settings_path = Some(dir.path().join("settings.json"));

    state.handle_update_check_finished(crate::update::UpdateStatus::UpdateAvailable {
        latest: "0.7.0".to_string(),
    });

    assert_eq!(
        state.update_status,
        crate::update::UpdateStatus::UpdateAvailable {
            latest: "0.7.0".to_string()
        }
    );
    assert_eq!(
        state.settings.last_seen_latest_version.as_deref(),
        Some("0.7.0")
    );
    assert!(state.settings.last_update_check_unix.is_some());

    let saved = std::fs::read_to_string(dir.path().join("settings.json")).expect("read settings");
    let saved: crate::app::settings::RuntimeSettings =
        serde_json::from_str(&saved).expect("parse settings");
    assert_eq!(saved.last_seen_latest_version.as_deref(), Some("0.7.0"));
    assert!(saved.last_update_check_unix.is_some());
}

#[test]
fn fetch_succeeded_resets_state_and_caches_bundle() {
    let mut state = state();
    let bundle = crate::test_support::sample_bundle();
    state.handle_fetch_succeeded(bundle.clone());

    assert_eq!(state.mode, AppMode::Ready);
    assert!(!state.fetch_in_flight);
    assert!(state.weather.is_some());
    assert_eq!(state.hourly_offset, 0);
    assert_eq!(state.hourly_cursor, 0);
    assert_eq!(state.refresh_meta.consecutive_failures, 0);
}

/// A bundle whose hours are one apart, starting `first_hour` hours into the day.
fn bundle_with_hours(first_hour: i64, count: i64) -> crate::domain::weather::ForecastBundle {
    let mut bundle = crate::test_support::sample_bundle();
    let template = bundle.hourly[0].clone();
    bundle.hourly = (first_hour..first_hour + count)
        .map(|hour| {
            let mut entry = template.clone();
            entry.time = template.time + chrono::Duration::hours(hour);
            entry
        })
        .collect();
    bundle
}

#[test]
fn refresh_keeps_the_focused_hour_and_an_open_city_picker() {
    let mut state = state();
    state.handle_fetch_succeeded(bundle_with_hours(0, 24));
    state.hourly_cursor = 10;
    state.hourly_offset = 6;
    state.city_picker_open = true;
    let focused = state.weather.as_ref().expect("weather").hourly[10].time;

    // Two hours later the same clock time sits two places earlier.
    state.handle_fetch_succeeded(bundle_with_hours(2, 24));

    let shown = state.weather.as_ref().expect("weather");
    assert_eq!(shown.hourly[state.hourly_cursor].time, focused);
    assert_eq!((state.hourly_cursor, state.hourly_offset), (8, 4));
    assert!(state.city_picker_open);
}

#[test]
fn refresh_returns_to_now_when_the_focused_hour_is_gone() {
    let mut state = state();
    state.handle_fetch_succeeded(bundle_with_hours(0, 24));
    state.hourly_cursor = 1;

    state.handle_fetch_succeeded(bundle_with_hours(5, 24));

    assert_eq!((state.hourly_cursor, state.hourly_offset), (0, 0));
}

#[test]
fn switching_city_starts_at_now_and_closes_the_picker() {
    let mut state = state();
    state.handle_fetch_succeeded(bundle_with_hours(0, 24));
    state.hourly_cursor = 10;
    state.city_picker_open = true;
    let mut elsewhere = bundle_with_hours(0, 24);
    elsewhere.location.latitude += 5.0;

    state.handle_fetch_succeeded(elsewhere);

    assert_eq!(state.hourly_cursor, 0);
    assert!(!state.city_picker_open);
}

#[test]
fn forecast_for_a_city_the_user_left_is_ignored() {
    let mut state = state();
    let (tx, _rx) = mpsc::channel(1);
    let mut selected = crate::test_support::stockholm_location();
    selected.latitude += 5.0;
    state.selected_location = Some(selected);

    state.handle_sync_event(AppEvent::FetchSucceeded(bundle_with_hours(0, 2)), &tx);

    assert!(state.weather.is_none());
}

#[test]
fn hourly_navigation_home_and_end_jump_to_bounds() {
    let mut state = weather_state_with_hours(24);
    state.viewport_width = 80;

    assert!(state.handle_hourly_navigation_key(KeyCode::End));
    let max = state
        .weather
        .as_ref()
        .map_or(0, |w| w.hourly.len().saturating_sub(1));
    assert_eq!(state.hourly_cursor, max);
    assert!(state.hourly_offset <= state.hourly_cursor);

    assert!(state.handle_hourly_navigation_key(KeyCode::Home));
    assert_eq!(state.hourly_cursor, 0);
    assert_eq!(state.hourly_offset, 0);
}

#[tokio::test]
async fn auto_locate_failed_event_sets_flag_and_city_switch_clears_it() {
    let mut state = state();
    let (tx, _rx) = tokio::sync::mpsc::channel(4);

    state.handle_sync_event(AppEvent::AutoLocateFailed, &tx);
    assert!(state.auto_locate_failed);

    state.switch_to_location(&tx, crate::test_support::stockholm_location());
    assert!(!state.auto_locate_failed);
}

#[test]
fn humanize_fetch_error_adds_hint_for_known_failures() {
    let net = lifecycle::humanize_fetch_error("forecast request failed");
    assert!(
        net.starts_with("Can't reach the weather service"),
        "got: {net}"
    );
    assert!(net.contains("forecast request failed"), "got: {net}");

    let parse = lifecycle::humanize_fetch_error("failed to parse forecast payload");
    assert!(
        parse.starts_with("The weather service sent unexpected data"),
        "got: {parse}"
    );

    let status = lifecycle::humanize_fetch_error("request returned non-success status");
    assert!(
        status.starts_with("The weather service is having trouble"),
        "got: {status}"
    );

    let unknown = lifecycle::humanize_fetch_error("some other error");
    assert_eq!(unknown, "some other error");
}

#[test]
fn geocode_not_found_error_suggests_next_step() {
    let mut state = state();
    let (tx, _rx) = tokio::sync::mpsc::channel(4);
    state.handle_geocode_resolved(
        &tx,
        crate::domain::weather::GeocodeResolution::NotFound("Atlantis".to_string()),
    );
    let error = state.last_error.expect("error set");
    assert!(error.contains("Atlantis"), "got: {error}");
    assert!(error.contains("press L"), "got: {error}");
}
