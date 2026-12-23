use super::*;
use crate::{
    app::state::{AppMode, AppState},
    test_support::state_test_cli,
};

/// Plays the walkthrough at once, and tells which `sight` came by.
async fn sees(sight: fn(&AppState) -> bool) -> bool {
    let mut cli = state_test_cli();
    cli.demo = true;
    let mut state = AppState::new(&cli);
    let (tx, mut rx) = mpsc::channel(8);
    state
        .handle_event(AppEvent::Bootstrap, &tx, &cli)
        .await
        .expect("start");
    let mut seen = false;
    for (_, event) in events() {
        state.handle_event(event, &tx, &cli).await.expect("step");
        assert!(state.last_error.is_none());
        seen |= sight(&state);
    }
    let mut sent = std::iter::from_fn(|| rx.try_recv().ok());
    assert!(sent.any(|event| matches!(event, AppEvent::Quit)));
    seen
}

fn place(state: &AppState) -> &str {
    let shown = state.weather.as_ref();
    shown.map_or("", |bundle| bundle.location.name.as_str())
}

#[tokio::test]
async fn it_visits_every_place_without_network() {
    assert!(sees(|state| place(state) == "Stockholm").await);
    assert!(sees(|state| place(state) == "Reykjavik").await);
    assert!(sees(|state| place(state) == "Sapporo").await);
    assert!(sees(|state| place(state) == "Singapore" && state.full_screen.is_open()).await);
    assert!(!sees(|state| state.mode == AppMode::Error).await);
}

#[tokio::test]
async fn it_shows_the_ways_around_the_app() {
    assert!(sees(|state| state.city_picker_open).await);
    assert!(sees(|state| state.command_bar.open).await);
    assert!(sees(|state| state.full_screen.is_playing()).await);
    assert!(sees(|state| state.hourly_cursor == 8).await);
    assert!(sees(|state| state.theme_on_screen() != state.settings.theme).await);
    assert!(sees(|state| state.notice.is_some()).await);
}

#[test]
fn every_kind_of_weather_comes_by() {
    let forecasts = forecasts();
    let now: Vec<u8> = forecasts
        .iter()
        .map(ForecastBundle::current_weather_code)
        .collect();
    assert_eq!(now, [1, 63, 73, 95]);
    for bundle in &forecasts {
        assert_eq!((bundle.hourly.len(), bundle.daily.len()), (48, 7));
        let (high, low) = bundle
            .high_low(crate::domain::weather::Units::Celsius)
            .expect("range");
        let temperature = bundle.current_temp(crate::domain::weather::Units::Celsius);
        assert!((low..=high).contains(&temperature));
    }
    let snow = forecasts[2].hourly[0].snowfall_cm;
    assert!(snow.is_some_and(|amount| amount > 0.5));
}
