#![allow(clippy::cast_possible_truncation)]

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
};

use super::{
    dialog::{Dialog, Pane},
    places::{self, CARD_ROWS, Place},
    selector::region,
};
use crate::{
    app::{
        settings::RecentLocation,
        state::{AppState, PickerRow},
    },
    ui::theme::Theme,
};

const PROMPT: &str = "› ";
const CITY_QUERY_MAX: usize = 50;

/// Letters left before the search shows how many there are.
const NEARLY_FULL: usize = 10;

/// Rows for the search line with its rule, the row to clear the list, and the
/// status below.
const OTHER_ROWS: u16 = 5;

/// Room for at least this many places, so that the dialog is not a mere slit.
const FEWEST_CARDS: u16 = 3;

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let places = recent_places(state);
    // The dialog keeps its size while typing narrows the list.
    let cards = (state.settings.recent_locations.len() as u16).max(FEWEST_CARDS);
    let pane = Dialog {
        title: "Places",
        keys: &[
            ("Enter", "go"),
            ("↑↓", "pick"),
            ("1-9", "jump"),
            ("Del", "remove"),
            ("Esc", "close"),
        ],
        size: (78, cards * CARD_ROWS + OTHER_ROWS),
    }
    .open(frame, area, state);

    let [query, rule, list, status] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(2),
        Constraint::Length(1),
    ])
    .areas(pane.area);
    render_query(frame, query, state, &pane);
    let line = "─".repeat(usize::from(rule.width));
    let border = Style::default().fg(pane.theme.popup_border);
    frame.render_widget(Line::styled(line, border), rule);
    render_rows(frame, list, &places, state, &pane);
    let text = status_text(state);
    let color = status_color(text, pane.theme);
    frame.render_widget(Line::styled(text, color), status);
}

fn render_query(frame: &mut Frame, area: Rect, state: &AppState, pane: &Pane) {
    let prompt = Span::styled(PROMPT, Style::default().fg(pane.theme.accent));
    let query = if state.city_query.is_empty() {
        Span::styled("Type a city", pane.muted())
    } else {
        let bold = Style::default().add_modifier(Modifier::BOLD);
        Span::styled(state.city_query.clone(), bold)
    };
    frame.render_widget(Line::from(vec![prompt, query]), area);

    let count = state.city_query.chars().count();
    if count + NEARLY_FULL >= CITY_QUERY_MAX {
        let color = if count >= CITY_QUERY_MAX {
            pane.theme.warning
        } else {
            pane.theme.popup_muted_text
        };
        let counter = Line::styled(format!("{count}/{CITY_QUERY_MAX}"), color);
        frame.render_widget(counter.right_aligned(), area);
    }
    frame.set_cursor_position((query_cursor_x(state, area), area.y));
}

fn query_cursor_x(state: &AppState, area: Rect) -> u16 {
    let before = Line::from(PROMPT).width() + Line::from(state.city_query.as_str()).width();
    (area.x + before as u16).min(area.right().saturating_sub(1))
}

fn render_rows(frame: &mut Frame, area: Rect, places: &[Place], state: &AppState, pane: &Pane) {
    // The last row searches or clears the list.
    let Some(action) = state.city_picker_rows().last().copied() else {
        let empty = Line::styled("Places that you look at show up here.", pane.muted());
        frame.render_widget(empty, area);
        return;
    };
    let selected = state.city_history_selected;
    let on_card = (selected < places.len()).then_some(selected);
    let cards = Rect {
        height: area.height.saturating_sub(1),
        ..area
    };
    let used = if places.is_empty() {
        0
    } else {
        places::render(frame, cards, pane, (places, on_card), state)
    };

    let (text, color) = match action {
        PickerRow::Search => {
            let query = state.city_query.trim();
            (format!("   Search for “{query}”"), pane.theme.accent)
        }
        _ => ("   Clear all recent places".to_string(), pane.theme.warning),
    };
    let row = Rect {
        y: area.y + used,
        height: 1,
        ..area
    }
    .intersection(area);
    frame.render_widget(Line::styled(text, Style::default().fg(color)), row);
    if on_card.is_none() {
        frame.buffer_mut().set_style(row, pane.selected());
    }
}

/// The recent places that fit what is typed.
fn recent_places(state: &AppState) -> Vec<Place> {
    let rows = state.city_picker_rows();
    let recent = |row: &PickerRow| match row {
        PickerRow::Recent(index) => Some(*index),
        PickerRow::Search | PickerRow::Clear => None,
    };
    rows.iter()
        .filter_map(recent)
        .map(|index| {
            let is_reachable = state.city_query.is_empty() && index < 9;
            let digit = is_reachable.then_some(index + 1);
            recent_place(&state.settings.recent_locations[index], digit)
        })
        .collect()
}

fn recent_place(saved: &RecentLocation, digit: Option<usize>) -> Place {
    let location = saved.to_location();
    let detail = region(&location)
        .unwrap_or_else(|| format!("{:.2}, {:.2}", location.latitude, location.longitude));
    Place {
        location,
        detail,
        digit,
    }
}

fn status_text(state: &AppState) -> &str {
    state
        .city_status
        .as_deref()
        .unwrap_or("Type to search, or pick a place")
}

fn status_color(status: &str, theme: Theme) -> ratatui::style::Color {
    if status.contains("Searching") || status.contains("Switching") {
        theme.info
    } else if status.contains("No results") || status.contains("Failed") {
        theme.warning
    } else {
        theme.popup_muted_text
    }
}

#[cfg(test)]
mod tests;
