use ratatui::{
    Terminal,
    backend::{Backend, TestBackend},
};

use super::{recent_place, render, status_color};
use crate::{
    app::{settings::RecentLocation, state::AppState},
    ui::theme::resolved_theme,
};

fn make_state() -> AppState {
    AppState::new(&crate::test_support::state_test_cli())
}

fn sample_recent(name: &str, lat: f64, lon: f64) -> RecentLocation {
    RecentLocation {
        name: name.to_string(),
        country: Some("Sweden".to_string()),
        admin1: None,
        latitude: lat,
        longitude: lon,
        timezone: Some("Europe/Stockholm".to_string()),
    }
}

/// The dialog on a terminal of 90x24, and the place of the cursor.
fn draw(state: &AppState) -> (Vec<String>, (u16, u16)) {
    let mut terminal = Terminal::new(TestBackend::new(90, 24)).unwrap();
    terminal
        .draw(|frame| render(frame, frame.area(), state))
        .unwrap();
    let cursor = terminal.backend_mut().get_cursor_position().unwrap();
    let buf = terminal.backend().buffer();
    let row = |y| (0..90).map(|x| buf[(x, y)].symbol()).collect();
    ((0..24).map(row).collect(), (cursor.x, cursor.y))
}

/// The row and the column of a text on the screen.
fn find(screen: &[String], text: &str) -> Option<(usize, usize)> {
    screen.iter().enumerate().find_map(|(y, row)| {
        let start = row.find(text)?;
        Some((y, row[..start].chars().count()))
    })
}

/// The row of a place with its digit. With enough colours, a window on its sky
/// stands between the two.
fn find_numbered(screen: &[String], digit: char, name: &str) -> Option<usize> {
    screen.iter().position(|row| {
        let before = row.split_once(name).map(|(before, _)| before);
        before.is_some_and(|text| text.contains(&format!(" {digit} ")))
    })
}

#[test]
fn places_show_their_region_or_else_their_position() {
    let mut saved = sample_recent("Gothenburg", 57.70, 11.97);
    assert_eq!(recent_place(&saved, None).detail, "Sweden");
    saved.admin1 = Some("Västra Götaland".to_string());
    assert_eq!(recent_place(&saved, None).detail, "Västra Götaland, Sweden");
    (saved.admin1, saved.country) = (None, None);
    assert_eq!(recent_place(&saved, None).detail, "57.70, 11.97");
}

#[test]
fn recent_places_are_numbered_and_the_current_one_is_marked() {
    let mut state = make_state();
    let here = crate::test_support::stockholm_location();
    state.settings.recent_locations = vec![
        RecentLocation::from_location(&here),
        sample_recent("Gothenburg", 57.70, 11.97),
    ];
    state.selected_location = Some(here);
    let (screen, _) = draw(&state);
    let first = find_numbered(&screen, '1', "Stockholm ●");
    assert!(first.is_some(), "{screen:#?}");
    let second = find_numbered(&screen, '2', "Gothenburg").expect("second place");
    let (clear, _) = find(&screen, "Clear all recent places").expect("clear");
    assert!(clear > second);
}

#[test]
fn an_empty_list_says_what_it_is_for() {
    let (screen, _) = draw(&make_state());
    assert!(find(&screen, "Places that you look at show up here").is_some());
    assert!(find(&screen, "Clear all").is_none());
}

#[test]
fn the_selection_never_leaves_the_list() {
    let mut state = make_state();
    state.settings.recent_locations = (0..9)
        .map(|index| sample_recent("Town", 50.0 + f64::from(index), 10.0))
        .collect();
    state.city_history_selected = 99;
    let (screen, _) = draw(&state);
    assert!(find(&screen, "Clear all recent places").is_some());
    assert!(find_numbered(&screen, '9', "Town").is_some());
}

#[test]
fn the_cursor_follows_the_query() {
    let mut state = make_state();
    let (screen, cursor) = draw(&state);
    let (y, x) = find(&screen, "Type a city").expect("placeholder");
    assert_eq!((usize::from(cursor.0), usize::from(cursor.1)), (x, y));

    state.city_query = "Lon".to_string();
    let (screen, cursor) = draw(&state);
    let (y, x) = find(&screen, "Lon").expect("query");
    assert_eq!((usize::from(cursor.0), usize::from(cursor.1)), (x + 3, y));
    assert!(find(&screen, "/50").is_none());

    state.city_query = "x".repeat(50);
    let (screen, _) = draw(&state);
    assert!(find(&screen, "50/50").is_some());
}

#[test]
fn problems_stand_out_in_the_status() {
    let mut state = make_state();
    let theme = resolved_theme(&state);
    assert_eq!(
        status_color("Failed to fetch weather", theme),
        theme.warning
    );
    assert_eq!(status_color("No results for 'X'", theme), theme.warning);
    assert_eq!(status_color("Searching Oslo...", theme), theme.info);
    assert_eq!(status_color("Pick a place", theme), theme.popup_muted_text);

    state.city_status = Some("Searching Oslo...".to_string());
    assert!(find(&draw(&state).0, "Searching Oslo...").is_some());
}

#[test]
fn typing_leaves_what_fits_and_a_search() {
    let mut state = make_state();
    state.settings.recent_locations = vec![
        sample_recent("Gothenburg", 57.70, 11.97),
        sample_recent("Malmö", 55.60, 13.00),
    ];
    state.city_query = "malm".to_string();
    let (screen, _) = draw(&state);
    assert!(find(&screen, "Malmö").is_some() && find(&screen, "Gothenburg").is_none());
    assert!(
        find(&screen, "2 Malmö").is_none(),
        "digits are for the full list"
    );
    assert!(find(&screen, "Search for “malm”").is_some());
}
