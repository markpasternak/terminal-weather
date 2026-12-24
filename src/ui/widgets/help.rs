#![allow(clippy::cast_possible_truncation)]

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

use super::dialog::{Dialog, Pane};
use crate::{
    app::state::AppState,
    cli::{Cli, ColorArg},
    ui::pixel::Rgb,
};

/// Columns of the keys, in the left and in the right half.
const KEY_COLUMNS: [usize; 2] = [13, 10];

/// Columns of the left half.
const LEFT_COLUMNS: u16 = 42;

/// From this width on, the keys stand in two columns.
const TWO_COLUMNS: u16 = 80;

/// A heading and its keys.
type Section = (&'static str, &'static [(&'static str, &'static str)]);

const LOOK_AROUND: Section = (
    "Look around",
    &[
        ("Tab", "next panel, Shift+Tab back"),
        ("← →", "move through the hours"),
        ("Home End", "now, last hour"),
        ("V", "hours: chart, cards, table"),
        ("H", "landscape, dials, sun path"),
        ("D", "few or all details"),
        ("Z", "the scene on full screen"),
        ("M - +", "sound, volume"),
    ],
);

const PLACES: Section = (
    "Places",
    &[
        ("L", "find a city, 1-9 recent"),
        ("1-5", "pick one of several places"),
    ],
);

const APP: Section = (
    "App",
    &[
        ("S", "settings"),
        ("F C", "Fahrenheit, Celsius"),
        ("R", "refresh now, or retry"),
        ("Ctrl+L", "redraw the screen"),
        ("Q Esc", "quit, also Ctrl+C"),
    ],
);

const COMMANDS: Section = (
    "Commands",
    &[
        (":", "shows all commands"),
        ("Tab", "completes a command"),
        ("↑ ↓", "earlier commands"),
        (":city", "name of a city"),
        (":theme", "Tab shows them all"),
        (":volume", "0 to 100"),
    ],
);

const NOTES: [&str; 3] = [
    "Pale scenes and a badge at the top mean that the forecast is old.",
    "The dot on the hourly curve is the selected hour, its details stand above.",
    "Alerts say what to do, why, and in how many hours.",
];

pub fn render(frame: &mut Frame, area: Rect, state: &AppState, cli: &Cli) {
    let left = [section_rows(&LOOK_AROUND), section_rows(&PLACES)];
    let right = [section_rows(&APP), section_rows(&COMMANDS)];
    let notes = NOTES.len() as u16 + 2;
    let is_wide = area.width >= TWO_COLUMNS;
    let [left, right] = [left, right].map(|rows| rows.iter().sum::<u16>());
    let keys = if is_wide {
        left.max(right)
    } else {
        left + right
    };
    let pane = Dialog {
        title: "Help",
        keys: &[("Esc", "close")],
        size: (if is_wide { 78 } else { 46 }, keys + notes),
    }
    .open(frame, area, state);

    let [keys, notes] =
        Layout::vertical([Constraint::Length(keys), Constraint::Min(0)]).areas(pane.area);
    let columns = if is_wide {
        Layout::horizontal([Constraint::Length(LEFT_COLUMNS), Constraint::Min(0)]).split(keys)
    } else {
        Layout::vertical([Constraint::Length(left), Constraint::Min(0)]).split(keys)
    };
    let groups = [[LOOK_AROUND, PLACES], [APP, COMMANDS]];
    for ((column, sections), key_columns) in columns.iter().zip(groups).zip(KEY_COLUMNS) {
        let lines: Vec<Line> = sections
            .iter()
            .flat_map(|section| section_lines(section, key_columns, &pane))
            .collect();
        frame.render_widget(Paragraph::new(lines), *column);
    }
    let text = Paragraph::new(note_lines(&pane, cli.effective_color_mode()));
    frame.render_widget(text.wrap(Wrap { trim: true }), notes);
}

/// Rows of a section with its heading and the space below.
const fn section_rows(section: &Section) -> u16 {
    section.1.len() as u16 + 2
}

fn section_lines(section: &Section, key_columns: usize, pane: &Pane) -> Vec<Line<'static>> {
    let (title, keys) = section;
    let mut lines = vec![heading(title, pane)];
    lines.extend(keys.iter().map(|(names, action)| {
        let mut spans = Vec::new();
        for name in names.split(' ') {
            spans.push(Span::styled(format!(" {name} "), key_cap(pane)));
            spans.push(Span::raw(" "));
        }
        let taken: usize = spans.iter().map(Span::width).sum();
        spans.push(Span::raw(" ".repeat(key_columns.saturating_sub(taken))));
        spans.push(Span::raw(*action));
        Line::from(spans)
    }));
    lines.push(Line::default());
    lines
}

fn note_lines(pane: &Pane, color_mode: ColorArg) -> Vec<Line<'static>> {
    let mut lines = vec![heading("Good to know", pane)];
    lines.extend(NOTES.map(|note| Line::styled(note, pane.muted())));
    let colors = format!(
        "Colours: {}. Change with --color auto|always|never, or set NO_COLOR.",
        color_mode_label(color_mode)
    );
    lines.push(Line::styled(colors, pane.muted()));
    lines
}

fn heading(title: &'static str, pane: &Pane) -> Line<'static> {
    let style = Style::default().fg(pane.theme.accent);
    Line::styled(title, style.add_modifier(Modifier::BOLD))
}

/// Draws a key like the key on a keyboard, where there are colours for it.
fn key_cap(pane: &Pane) -> Style {
    let cap = pane.scenes.and_then(|capability| {
        let surface = Rgb::from_color(pane.theme.popup_surface)?;
        let text = Rgb::from_color(pane.theme.popup_text)?;
        Some(surface.mix(text, 0.16).to_color(capability))
    });
    cap.map_or_else(|| pane.key(), |cap| pane.key().bg(cap))
}

fn color_mode_label(mode: ColorArg) -> &'static str {
    match mode {
        ColorArg::Auto => "auto",
        ColorArg::Always => "always",
        ColorArg::Never => "never",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::state_test_cli;
    use ratatui::{Terminal, backend::TestBackend};

    fn draw(width: u16, height: u16) -> String {
        let cli = state_test_cli();
        let state = AppState::new(&cli);
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
        terminal
            .draw(|frame| render(frame, frame.area(), &state, &cli))
            .expect("draw");
        let cells = terminal.backend().buffer().content();
        cells.iter().map(ratatui::buffer::Cell::symbol).collect()
    }

    #[test]
    fn every_key_fits_on_a_small_terminal() {
        let screen = draw(80, 24);
        for (_, keys) in [LOOK_AROUND, PLACES, APP, COMMANDS] {
            for (_, action) in keys {
                assert!(screen.contains(action), "{action}");
            }
        }
        assert!(screen.contains("Colours: "));
    }

    #[test]
    fn a_narrow_terminal_gets_one_column() {
        let screen = draw(56, 40);
        assert!(screen.contains("find a city") && screen.contains("shows all commands"));
        assert!(!draw(20, 10).is_empty());
    }
}
