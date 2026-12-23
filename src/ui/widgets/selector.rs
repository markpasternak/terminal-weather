//! The choice between places that share a name.

use ratatui::{Frame, layout::Rect, text::Line};

use super::{
    dialog::Dialog,
    places::{self, CARD_ROWS, Place},
};
use crate::{app::state::AppState, domain::weather::Location};

/// The most places that a search returns.
const CHOICES: u16 = 5;

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let pane = Dialog {
        title: "Which one?",
        keys: &[("1-5", "choose"), ("Esc", "search again")],
        size: (76, CHOICES * CARD_ROWS),
    }
    .open(frame, area, state);
    if state.pending_locations.is_empty() {
        frame.render_widget(
            Line::styled("No places to choose from", pane.muted()),
            pane.area,
        );
        return;
    }
    let places: Vec<Place> = state
        .pending_locations
        .iter()
        .zip(1..)
        .map(|(location, digit)| Place {
            location: location.clone(),
            detail: detail(location),
            digit: Some(digit),
        })
        .collect();
    places::render(frame, pane.area, &pane, (&places, None), state);
}

/// Everything that helps to tell two places of the same name apart.
fn detail(location: &Location) -> String {
    let population = location
        .population
        .map(|count| format!("{} people", grouped(count)));
    let position = format!("{:.2}, {:.2}", location.latitude, location.longitude);
    let parts = [region(location), population, Some(position)];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// The region and the country of a place.
pub(super) fn region(location: &Location) -> Option<String> {
    match (&location.admin1, &location.country) {
        (Some(admin), Some(country)) => Some(format!("{admin}, {country}")),
        (Some(part), None) | (None, Some(part)) => Some(part.clone()),
        (None, None) => None,
    }
}

/// A number with a space between thousands.
fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(' ');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn springfield() -> Location {
        Location {
            name: "Springfield".to_string(),
            latitude: 39.7990,
            longitude: -89.6440,
            country: Some("United States".to_string()),
            admin1: Some("Illinois".to_string()),
            timezone: Some("America/Chicago".to_string()),
            population: Some(114_394),
        }
    }

    fn draw(pending: Vec<Location>) -> String {
        let mut state = AppState::new(&crate::test_support::state_test_cli());
        state.pending_locations = pending;
        let mut terminal = Terminal::new(TestBackend::new(90, 20)).expect("terminal");
        terminal
            .draw(|frame| render(frame, frame.area(), &state))
            .expect("draw");
        let cells = terminal.backend().buffer().content();
        cells.iter().map(ratatui::buffer::Cell::symbol).collect()
    }

    #[test]
    fn places_of_the_same_name_can_be_told_apart() {
        let detail = detail(&springfield());
        assert_eq!(
            detail,
            "Illinois, United States · 114 394 people · 39.80, -89.64"
        );
        assert_eq!(region(&Location::from_coords(1.0, 2.0)), None);
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_234_567), "1 234 567");
    }

    #[test]
    fn the_dialog_lists_all_places_and_the_keys() {
        let missouri = Location {
            admin1: Some("Missouri".to_string()),
            ..springfield()
        };
        let screen = draw(vec![springfield(), missouri]);
        assert!(screen.contains("Illinois") && screen.contains("Missouri"));
        assert!(screen.contains("1-5 choose"));
        assert!(draw(Vec::new()).contains("No places to choose from"));
    }
}
