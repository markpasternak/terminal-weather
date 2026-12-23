use super::*;
use crate::{
    test_support::{sample_bundle, state_test_cli},
    ui::theme::resolved_theme,
};
use chrono::{Duration, NaiveDate};
use ratatui::{Terminal, backend::TestBackend};

fn two_days() -> ForecastBundle {
    let mut bundle = sample_bundle();
    let start = NaiveDate::from_ymd_opt(2026, 6, 10)
        .and_then(|date| date.and_hms_opt(9, 0, 0))
        .expect("time");
    let first = bundle.hourly[0].clone();
    bundle.hourly = (0..48u8)
        .map(|ahead| {
            let mut hour = first.clone();
            hour.time = start + Duration::hours(i64::from(ahead));
            hour.temperature_2m_c = Some(f32::from(ahead % 24) - 4.0);
            hour.weather_code = Some([0, 61, 73][usize::from(ahead / 3 % 3)]);
            hour.precipitation_mm = Some(f32::from(ahead / 3 % 3));
            hour
        })
        .collect();
    bundle
}

fn draw(state: &AppState, size: (u16, u16), with_cards: bool) -> Vec<String> {
    let bundle = two_days();
    let look = (resolved_theme(state), ColorCapability::TrueColor);
    let mut terminal = Terminal::new(TestBackend::new(size.0, size.1)).expect("terminal");
    terminal
        .draw(|frame| render(frame, frame.area(), state, &bundle, look, with_cards))
        .expect("draw");
    let buf = terminal.backend().buffer();
    let row = |y| (0..size.0).map(|x| buf[(x, y)].symbol()).collect();
    (0..size.1).map(row).collect()
}

#[test]
fn a_whole_day_shows_with_its_temperatures_and_times() {
    let state = AppState::new(&state_test_cli());
    let rows = draw(&state, (128, 10), false);
    assert!(rows[0].starts_with("Now"), "{}", rows[0]);
    let scene = rows[1..8].concat();
    for label in ["-4°", "5°", "11°", "●"] {
        assert!(scene.contains(label), "{label}");
    }
    assert!(rows[8].contains("12:00") && rows[8].contains("Thu 11"));
    assert!(rows[9].contains("m/s"));
}

#[test]
fn the_words_follow_the_chosen_hour() {
    let mut state = AppState::new(&state_test_cli());
    state.hourly_cursor = 4;
    let rows = draw(&state, (128, 10), false);
    assert!(rows[0].starts_with("Wed 13:00"), "{}", rows[0]);
    assert!(rows[0].contains("1.0mm"), "{}", rows[0]);
    assert!(rows[8].contains("13:00") && !rows[8].contains("14:00"));
}

#[test]
fn scrolling_past_the_end_keeps_the_panel_full() {
    let mut state = AppState::new(&state_test_cli());
    let bundle = two_days();
    assert_eq!(shown(&state, &bundle, 128).len(), 25);
    (state.hourly_cursor, state.hourly_offset) = (47, 40);
    let hours = shown(&state, &bundle, 128);
    assert_eq!(hours.len(), 25);
    assert_eq!(hours[24].time, bundle.hourly[47].time);
    assert!(draw(&state, (128, 10), false)[0].starts_with("Fri 08:00"));
}

#[test]
fn every_height_has_a_scene_and_an_axis() {
    let state = AppState::new(&state_test_cli());
    for height in MIN_HEIGHT..24 {
        let rows = Rows::new(height, false);
        assert!(rows.scene >= 4, "{height}");
        assert_eq!(rows.words + rows.scene + rows.wind + 1, height);
        assert_eq!(draw(&state, (62, height), false).len(), usize::from(height));
    }
    for height in 8..24 {
        let rows = Rows::new(height, true);
        assert!(rows.scene >= 4 && rows.cards >= 3, "{height}");
    }
    let rows = draw(&state, (128, 14), true);
    assert!(rows[10].contains("Wed morning") && rows[10].contains("Thu night"));
}

#[test]
fn missing_temperatures_leave_the_table_in_place() {
    let mut bundle = two_days();
    let area = Rect::new(0, 0, 128, 10);
    assert!(fits(area, &bundle));
    for hour in &mut bundle.hourly {
        hour.temperature_2m_c = None;
    }
    assert!(!fits(area, &bundle));
    assert!(!fits(Rect::new(0, 0, 128, 5), &two_days()));
}
