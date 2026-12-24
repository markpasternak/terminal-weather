use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph, Wrap},
};

use super::dialog::{Dialog, Pane};
use crate::{
    app::state::{AppState, SETTINGS_ORDER, SettingsEntry, SettingsSelection},
    ui::theme::Theme,
};

const SAVE_SETTINGS_ERROR_FRAGMENT: &str = "save settings";

/// Columns between a setting and its value.
const LABEL: usize = 18;

const HINT_ROWS: u16 = 2;

/// The settings under their headings.
const SECTIONS: [(&str, &[SettingsSelection]); 3] = [
    (
        "Look and sound",
        &[
            SettingsSelection::Theme,
            SettingsSelection::Motion,
            SettingsSelection::Flash,
            SettingsSelection::Icons,
            SettingsSelection::HeroVisual,
            SettingsSelection::Details,
            SettingsSelection::Sound,
            SettingsSelection::Volume,
        ],
    ),
    (
        "Interaction",
        &[
            SettingsSelection::InlineHints,
            SettingsSelection::CommandBar,
            SettingsSelection::HourlyView,
        ],
    ),
    (
        "System",
        &[
            SettingsSelection::Units,
            SettingsSelection::RefreshInterval,
            SettingsSelection::RefreshNow,
            SettingsSelection::Close,
        ],
    ),
];

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let rows = SECTIONS.len() + SETTINGS_ORDER.len();
    let pane = Dialog {
        title: "Settings",
        keys: &[("↑↓", "select"), ("←→", "change"), ("Esc", "close")],
        #[allow(clippy::cast_possible_truncation)]
        size: (60, rows as u16 + 1 + HINT_ROWS),
    }
    .open(frame, area, state);

    let [list_area, _, hint_area] = Layout::vertical([
        Constraint::Min(4),
        Constraint::Length(1),
        Constraint::Length(HINT_ROWS),
    ])
    .areas(pane.area);

    let (items, selected) = settings_items(state, &pane);
    let mut list_state = ListState::default().with_selected(Some(selected));
    let list = List::new(items).highlight_style(pane.selected());
    frame.render_stateful_widget(list, list_area, &mut list_state);
    render_hint(frame, hint_area, state, pane.theme);
}

/// All rows, and the index of the selected one.
fn settings_items(state: &AppState, pane: &Pane) -> (Vec<ListItem<'static>>, usize) {
    let entries = state.settings_entries();
    let mut items = Vec::new();
    let mut selected = 0;
    for (title, selections) in SECTIONS {
        let heading = pane.muted().add_modifier(Modifier::BOLD);
        items.push(ListItem::new(Line::styled(title, heading)));
        for selection in selections {
            let index = SETTINGS_ORDER.iter().position(|other| other == selection);
            let Some(entry) = index.and_then(|index| entries.get(index)) else {
                continue;
            };
            let is_selected = *selection == state.settings_selected;
            if is_selected {
                selected = items.len();
            }
            let mut line = setting_line(entry, is_selected, pane);
            if *selection == SettingsSelection::Theme {
                line.extend(swatch(pane.theme));
            }
            items.push(ListItem::new(line));
        }
    }
    (items, selected)
}

fn setting_line(entry: &SettingsEntry, is_selected: bool, pane: &Pane) -> Line<'static> {
    let accent = Style::default().fg(pane.theme.accent);
    if !entry.editable {
        return Line::styled(format!("  [{}]", entry.value), pane.key());
    }
    let label = format!("  {:<LABEL$}", entry.label);
    if is_selected {
        Line::from(vec![
            Span::raw(label),
            Span::styled("‹ ", accent),
            Span::styled(entry.value.clone(), accent),
            Span::styled(" ›", accent),
        ])
    } else {
        Line::from(vec![
            Span::raw(label),
            Span::raw(format!("  {}", entry.value)),
        ])
    }
}

/// The main colours of the theme side by side.
fn swatch(theme: Theme) -> Vec<Span<'static>> {
    let color = |color: Color| Span::styled("▄▄", Style::default().fg(color));
    vec![
        Span::raw("  "),
        color(theme.accent),
        color(theme.info),
        color(theme.success),
        color(theme.warning),
        color(theme.danger),
    ]
}

fn render_hint(frame: &mut Frame, area: Rect, state: &AppState, theme: Theme) {
    let text = settings_hint_text(state);
    let style = settings_hint_style(&text, theme);
    let hint = Paragraph::new(text).style(style).wrap(Wrap { trim: true });
    frame.render_widget(hint, area);
}

fn settings_hint_text(state: &AppState) -> String {
    state
        .last_error
        .as_deref()
        .filter(|error| has_save_settings_error(error))
        .map_or_else(|| state.settings_hint(), str::to_owned)
}

fn settings_hint_style(hint_text: &str, theme: Theme) -> Style {
    let color = if has_save_settings_error(hint_text) {
        theme.warning
    } else {
        theme.popup_muted_text
    };
    Style::default().fg(color)
}

fn has_save_settings_error(message: &str) -> bool {
    message.contains(SAVE_SETTINGS_ERROR_FRAGMENT)
}

#[cfg(test)]
mod tests;
