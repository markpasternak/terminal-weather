//! The command bar in the last row, and what could complete the command above it.

#![allow(clippy::cast_possible_truncation)]

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph},
};

use super::dialog::Pane;
use crate::{
    app::state::{AppState, Suggestion},
    ui::theme::{Theme, resolved_theme},
};

/// Suggestions on screen at the same time.
const ROWS: usize = 11;

/// Columns between a suggestion and its help.
const GAP: usize = 3;

const KEYS: [(&str, &str); 3] = [("Tab", "choose"), ("↑", "earlier"), ("Enter", "run")];

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    if area.is_empty() {
        return;
    }
    let theme = resolved_theme(state);
    let suggestions = state.command_suggestions();
    let bar = &state.command_bar;
    let mut line = Line::styled(bar.buffer.clone(), Style::default().fg(theme.accent));
    let cursor = area.x + (line.width() as u16).min(area.width - 1);
    let muted = Style::default().fg(theme.muted_text);
    if let Some(error) = &bar.parse_error {
        let style = Style::default().fg(theme.danger);
        line.push_span(Span::styled(format!("  ! {error}"), style));
    } else if let Some(rest) = rest_of_first(&suggestions, &bar.buffer) {
        line.push_span(Span::styled(rest.to_string(), muted));
    }
    let keys = keys_line(theme, muted);
    let filled = Style::default().bg(theme.surface);
    frame.render_widget(Clear, area);
    let taken = line.width() + keys.width() + GAP;
    frame.render_widget(Paragraph::new(line).style(filled), area);
    if taken <= usize::from(area.width) {
        let width = keys.width() as u16;
        let place = Rect::new(area.right() - width, area.y, width, 1);
        frame.render_widget(keys, place);
    }
    render_suggestions(frame, area, state, &suggestions);
    frame.set_cursor_position((cursor, area.y));
}

/// What Tab would add.
fn rest_of_first<'a>(suggestions: &'a [Suggestion], typed: &str) -> Option<&'a str> {
    let rest = suggestions.first()?.line.strip_prefix(typed)?;
    (typed.len() > 1 && !rest.trim().is_empty()).then_some(rest)
}

fn keys_line(theme: Theme, muted: Style) -> Line<'static> {
    let bold = Style::default().fg(theme.text).add_modifier(Modifier::BOLD);
    let spans = KEYS.iter().flat_map(|(key, action)| {
        [
            Span::styled(*key, bold),
            Span::styled(format!(" {action}  "), muted),
        ]
    });
    spans.collect()
}

fn render_suggestions(frame: &mut Frame, bar: Rect, state: &AppState, all: &[Suggestion]) {
    let screen = frame.area();
    let rows = all.len().min(ROWS).min(usize::from(bar.y - screen.y));
    if rows == 0 {
        return;
    }
    let chosen = state.command_bar.chosen();
    let names = widest(all.iter().map(|it| it.label.as_str()));
    let help = match widest(all.iter().map(|it| it.help)) {
        0 => 0,
        width => width + GAP,
    };
    let area = Rect {
        x: bar.x,
        y: bar.y - rows as u16,
        width: ((names + help + 3) as u16).min(bar.width),
        height: rows as u16,
    };
    let shadow = Rect::new(area.right(), area.y + 1, 1, area.height - 1);
    let pane = Pane::lay(frame, area, shadow.intersection(screen), state);
    let first = first_row(all.len(), rows, chosen);
    let text = Style::default().fg(pane.theme.popup_text);
    for (row, suggestion) in area.rows().zip(&all[first..]) {
        let line = Line::from(vec![
            Span::styled(format!(" {:names$}", suggestion.label), pane.key()),
            Span::raw(" ".repeat(help.min(GAP))),
            Span::styled(suggestion.help, pane.muted()),
        ]);
        frame.render_widget(Paragraph::new(line).style(text), row);
    }
    if let Some(row) = chosen.and_then(|index| area.rows().nth(index - first)) {
        frame.buffer_mut().set_style(row, pane.selected());
    }
}

fn widest<'a>(texts: impl Iterator<Item = &'a str>) -> usize {
    texts.map(|text| Span::raw(text).width()).max().unwrap_or(0)
}

/// The first suggestion on screen, so that the chosen one is on it too.
fn first_row(count: usize, rows: usize, chosen: Option<usize>) -> usize {
    let middle = chosen.unwrap_or(0).saturating_sub(rows / 2);
    middle.min(count.saturating_sub(rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cli::ColorArg, test_support::state_test_cli};
    use crossterm::event::{KeyCode, KeyEvent};
    use ratatui::{Terminal, backend::TestBackend};

    async fn screen(keys: &str, tabs: usize, size: (u16, u16)) -> Vec<String> {
        let cli = state_test_cli();
        let mut state = AppState::new(&cli);
        state.color_mode = ColorArg::Always;
        state.settings.command_bar_enabled = true;
        let (tx, _rx) = tokio::sync::mpsc::channel(8);
        let typed = keys.chars().map(KeyCode::Char);
        for code in typed.chain(std::iter::repeat_n(KeyCode::Tab, tabs)) {
            let key = crossterm::event::Event::Key(KeyEvent::from(code));
            let event = crate::app::events::AppEvent::Input(key);
            state.handle_event(event, &tx, &cli).await.expect("key");
        }
        let mut terminal = Terminal::new(TestBackend::new(size.0, size.1)).expect("terminal");
        let bar = Rect::new(0, size.1 - 1, size.0, 1);
        terminal
            .draw(|frame| render(frame, bar, &state))
            .expect("draw");
        let buf = terminal.backend().buffer();
        (0..size.1)
            .map(|y| (0..size.0).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    #[tokio::test]
    async fn commands_stand_above_the_bar_with_their_help() {
        let rows = screen(":", 0, (90, 16)).await;
        assert!(rows[4].starts_with(" city"), "{rows:?}");
        assert!(rows[14].contains("quit") && rows[14].contains("leave"));
        assert!(rows[15].starts_with(':') && rows[15].contains("Tab choose"));
    }

    #[tokio::test]
    async fn the_rest_of_the_best_one_stands_behind_the_cursor() {
        let rows = screen(":view t", 0, (60, 6)).await;
        assert!(rows[5].starts_with(":view table"), "{rows:?}");
        assert!(rows[3].starts_with(" table") && rows[4].starts_with(" chart"));
    }

    #[tokio::test]
    async fn long_lists_scroll_to_the_chosen_one() {
        let rows = screen(":theme ", 21, (40, 8)).await;
        assert!(rows[7].starts_with(":theme everforest-dark"), "{rows:?}");
        assert!(rows[6].starts_with(" everforest-dark"));
    }

    #[tokio::test]
    async fn it_survives_the_smallest_screens() {
        for size in [(1, 1), (5, 2), (20, 1)] {
            screen(":theme ", 3, size).await;
        }
    }

    #[test]
    fn the_chosen_row_is_always_on_screen() {
        for chosen in 0..21 {
            let first = first_row(21, 10, Some(chosen));
            assert!((first..first + 10).contains(&chosen) && first <= 11);
        }
    }
}
