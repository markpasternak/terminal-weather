//! Cards for places to choose from, each with a window on its sky right now.

#![allow(clippy::cast_possible_truncation)]

use chrono::{Duration, Utc};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use super::{
    dialog::Pane,
    landmark::vista::{Vista, paint_small},
    scene::grade,
};
use crate::{
    app::state::{AppState, LocationKey},
    domain::weather::{ForecastBundle, Location, weather_label_for_time},
    ui::{motion_context, pixel::Stage, theme::temp_color},
};

/// Columns of the window on the sky.
const WINDOW: u16 = 14;

/// Rows per card, if there is room.
pub(super) const CARD_ROWS: u16 = 2;

/// A place on a card.
pub(super) struct Place {
    pub location: Location,
    /// What tells it apart from other places with its name.
    pub detail: String,
    /// The digit that goes there.
    pub digit: Option<usize>,
}

/// Draws the cards from top to bottom and returns the rows they took.
pub(super) fn render(
    frame: &mut Frame,
    area: Rect,
    pane: &Pane,
    (places, selected): (&[Place], Option<usize>),
    state: &AppState,
) -> u16 {
    let rows = if area.height >= places.len() as u16 * CARD_ROWS {
        CARD_ROWS
    } else {
        1
    };
    let visible = usize::from(area.height / rows).max(1);
    let last = selected.unwrap_or(0).min(places.len().saturating_sub(1));
    let first = (last + 1).saturating_sub(visible);
    let mut y = area.y;
    for (index, place) in places.iter().enumerate().skip(first).take(visible) {
        let card = Rect::new(area.x, y, area.width, rows).intersection(area);
        if selected == Some(index) {
            frame.buffer_mut().set_style(card, pane.selected());
        }
        render_card(frame, card, pane, place, state);
        y += rows;
    }
    y.min(area.bottom()) - area.y
}

fn render_card(frame: &mut Frame, area: Rect, pane: &Pane, place: &Place, state: &AppState) {
    let forecast = recent_forecast(state, &place.location);
    if let Some(digit) = place.digit {
        frame.render_widget(Line::styled(format!(" {digit} "), pane.key()), area);
    }
    let mut text = Rect {
        x: area.x + 3,
        width: area.width.saturating_sub(4),
        ..area
    };
    if pane.scenes.is_some() && text.width > WINDOW * 2 {
        let window = Rect {
            width: WINDOW,
            ..text
        };
        render_window(frame, window, (&place.location, forecast), (pane, state));
        text.x += WINDOW + 2;
        text.width -= WINDOW + 2;
    }

    let weather = forecast.map(|bundle| weather_line(bundle, pane, state));
    let taken = weather.as_ref().map_or(0, |line| line.width() as u16 + 2);
    let words = Rect {
        width: text.width.saturating_sub(taken),
        ..text
    };
    frame.render_widget(
        Paragraph::new(name_lines(area.height, pane, place, state)),
        words,
    );
    if let Some(line) = weather.filter(|_| words.width > 0) {
        frame.render_widget(line.right_aligned(), text);
    }
}

fn name_lines(rows: u16, pane: &Pane, place: &Place, state: &AppState) -> Vec<Line<'static>> {
    let mut name = vec![Span::styled(
        place.location.name.clone(),
        Style::default().add_modifier(Modifier::BOLD),
    )];
    if is_here(state, &place.location) {
        name.push(Span::styled(" ●", Style::default().fg(pane.theme.success)));
    }
    let detail = Span::styled(place.detail.clone(), pane.muted());
    if rows > 1 {
        vec![Line::from(name), Line::from(detail)]
    } else {
        name.extend([Span::raw("  "), detail]);
        vec![Line::from(name)]
    }
}

fn weather_line(bundle: &ForecastBundle, pane: &Pane, state: &AppState) -> Line<'static> {
    let current = &bundle.current;
    let label = weather_label_for_time(current.weather_code, current.is_day);
    let color = temp_color(&pane.theme, current.temperature_2m_c);
    Line::from(vec![
        Span::styled(format!("{label}  "), pane.muted()),
        Span::styled(
            format!("{}°", bundle.current_temp(state.units)),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
    ])
}

fn render_window(
    frame: &mut Frame,
    area: Rect,
    (location, forecast): (&Location, Option<&ForecastBundle>),
    (pane, state): (&Pane, &AppState),
) {
    let Some(capability) = pane.scenes else {
        return;
    };
    let motion = motion_context(state, "landmark");
    let vista = forecast.map_or_else(
        || Vista::clear_above(location, Utc::now(), motion),
        |bundle| Vista::from_bundle(bundle, motion, None),
    );
    let size = Stage {
        margin: 0,
        columns: area.width,
        rows: area.height,
    };
    let mut canvas = paint_small(&vista, size);
    grade(&mut canvas, state);
    canvas.render(area, frame.buffer_mut(), capability, |_, _| 1.0);
}

/// A forecast for the place that still tells what it is like there.
fn recent_forecast<'a>(state: &'a AppState, location: &Location) -> Option<&'a ForecastBundle> {
    let shown = state
        .weather
        .as_ref()
        .filter(|bundle| bundle.location.same_coordinates(location));
    let known = shown.or_else(|| state.forecast_cache.peek(&LocationKey::from(location)));
    known.filter(|bundle| Utc::now() - bundle.fetched_at < Duration::hours(1))
}

fn is_here(state: &AppState, location: &Location) -> bool {
    state
        .selected_location
        .as_ref()
        .is_some_and(|here| here.same_coordinates(location))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sample_bundle, state_test_cli};
    use crate::ui::widgets::dialog::Dialog;
    use ratatui::{Terminal, backend::TestBackend};

    fn draw(height: u16, count: u32, selected: usize) -> String {
        let mut state = AppState::new(&state_test_cli());
        let mut bundle = sample_bundle();
        bundle.fetched_at = Utc::now();
        let here = bundle.location.clone();
        state.selected_location = Some(here.clone());
        state.weather = Some(bundle);
        let places: Vec<Place> = (0..count)
            .map(|index| Place {
                location: Location {
                    longitude: here.longitude + f64::from(index),
                    ..here.clone()
                },
                detail: format!("detail {}", index + 1),
                digit: Some(index as usize + 1),
            })
            .collect();
        let mut terminal = Terminal::new(TestBackend::new(70, height)).expect("terminal");
        terminal
            .draw(|frame| {
                let dialog = Dialog {
                    title: "",
                    keys: &[],
                    size: (0, 0),
                };
                let pane = dialog.open(frame, Rect::new(0, 0, 0, 0), &state);
                let area = frame.area();
                render(frame, area, &pane, (&places, Some(selected)), &state);
            })
            .expect("draw");
        let buf = terminal.backend().buffer();
        let row = |y| {
            (0..70)
                .map(move |x| buf[(x, y)].symbol())
                .collect::<String>()
        };
        (0..height).map(|y| row(y) + "\n").collect()
    }

    #[test]
    fn cards_show_the_weather_where_it_is_known() {
        let screen = draw(4, 2, 0);
        let lines: Vec<&str> = screen.lines().collect();
        assert!(lines[0].contains('●') && lines[0].contains('°'));
        assert!(lines[1].contains("detail 1"));
        assert!(!lines[2].contains('°') && lines[3].contains("detail 2"));
    }

    #[test]
    fn the_selected_place_stays_in_view_when_there_is_little_room() {
        let screen = draw(3, 9, 7);
        assert_eq!(screen.lines().count(), 3);
        assert!(screen.contains("detail 8") && !screen.contains("detail 5"));
    }
}
