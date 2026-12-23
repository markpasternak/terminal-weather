use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{app::state::AppState, update::UpdateStatus};

use super::theme::Theme;

/// A key and what it does. When the width runs out, keys with a high `rank` go
/// first.
struct Action {
    key: &'static str,
    label: &'static str,
    rank: u8,
}

const fn action(key: &'static str, label: &'static str, rank: u8) -> Action {
    Action { key, label, rank }
}

/// All keys, in the order on screen.
const ACTIONS: [Action; 12] = [
    action("R", "Refresh", 4),
    action("V", "View", 6),
    action("Z", "Full screen", 5),
    action("L", "Cities", 2),
    action("S", "Settings", 3),
    action("M", "Sound", 7),
    action("←/→", "Scroll", 8),
    action("F/C", "Units", 10),
    action(FOCUS_KEY, "Focus", 11),
    action(COMMAND_KEY, "Command", 9),
    action("Q", "Quit", 1),
    action("F1/?", "Help", 0),
];
const FOCUS_KEY: &str = "Tab";
const COMMAND_KEY: &str = ":";

pub(super) fn render_bottom_bar(frame: &mut Frame, area: Rect, state: &AppState) {
    if state.command_bar.open {
        render_command_bar(frame, area, state);
    } else {
        render_footer(frame, area, state);
    }
}

/// The keys that fit, and what there is to tell. Messages come first.
pub(crate) fn footer_text_for_width(
    width: u16,
    state: &AppState,
    theme: Theme,
) -> Vec<Span<'static>> {
    let mut hints = Vec::new();
    if let Some(hint) = auto_locate_hint_for_width(width, state.auto_locate_failed) {
        hints.push(Span::styled(
            format!("  {hint}"),
            Style::default().fg(theme.warning),
        ));
    }
    if let Some(hint) = update_hint_for_width(width, &state.update_status) {
        hints.push(Span::styled(
            format!("  {hint}"),
            Style::default().fg(theme.muted_text),
        ));
    }
    let taken: usize = hints.iter().map(Span::width).sum();
    let mut spans = action_spans(usize::from(width).saturating_sub(taken), state, theme);
    spans.extend(hints);
    spans
}

fn action_spans(width: usize, state: &AppState, theme: Theme) -> Vec<Span<'static>> {
    // One key less every time, until the rest fits.
    let mut spans = Vec::new();
    for keys in (1..=ACTIONS.len()).rev() {
        spans = actions_up_to(keys, state, theme);
        if spans.iter().map(Span::width).sum::<usize>() <= width {
            break;
        }
    }
    spans
}

fn actions_up_to(keys: usize, state: &AppState, theme: Theme) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let is_shown = |action: &&Action| {
        let is_enabled = action.key != COMMAND_KEY || state.settings.command_bar_enabled;
        is_enabled && usize::from(action.rank) < keys
    };
    for Action { key, label, rank } in ACTIONS.iter().filter(is_shown) {
        let color = if *rank == 0 { theme.accent } else { theme.text };
        let gap = if spans.is_empty() { "" } else { "  " };
        let label = match *key {
            FOCUS_KEY => format!(" {label}({})", state.panel_focus.label()),
            _ => format!(" {label}"),
        };
        let bold = Style::default().fg(color).add_modifier(Modifier::BOLD);
        spans.push(Span::styled(format!("{gap}{key}"), bold));
        spans.push(Span::styled(label, Style::default().fg(theme.muted_text)));
    }
    spans
}

pub(crate) fn auto_locate_hint_for_width(
    width: u16,
    auto_locate_failed: bool,
) -> Option<&'static str> {
    if !auto_locate_failed {
        return None;
    }
    if width >= 100 {
        Some("Couldn't detect your location · showing default · L to change")
    } else if width >= 64 {
        Some("Auto-locate failed · L to change city")
    } else {
        None
    }
}

pub(crate) fn update_hint_for_width(width: u16, status: &UpdateStatus) -> Option<String> {
    let latest = match status {
        UpdateStatus::UpdateAvailable { latest } => latest,
        UpdateStatus::Unknown | UpdateStatus::UpToDate => return None,
    };
    if width >= 110 {
        Some(format!(
            "Update available: v{latest} · brew upgrade markpasternak/tap/terminal-weather"
        ))
    } else if width >= 72 {
        Some(format!("Update available: v{latest}"))
    } else {
        None
    }
}

fn render_footer(frame: &mut Frame, area: Rect, state: &AppState) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let theme = super::theme::resolved_theme(state);
    let text_spans = footer_text_for_width(area.width, state, theme);
    let footer = Paragraph::new(Line::from(text_spans)).style(Style::default().bg(theme.surface));

    frame.render_widget(footer, area);
}

fn render_command_bar(frame: &mut Frame, area: Rect, state: &AppState) {
    let theme = super::theme::resolved_theme(state);
    let error_suffix = state
        .command_bar
        .parse_error
        .as_deref()
        .map_or_else(String::new, |err| format!("  ! {err}"));
    let buffer = state.command_bar.buffer.as_str();
    let line = format!("{buffer}{error_suffix}");
    let content = if line.is_empty() {
        ":".to_string()
    } else {
        line
    };
    let widget =
        Paragraph::new(content.clone()).style(Style::default().fg(theme.accent).bg(theme.surface));
    frame.render_widget(widget, area);

    let cursor_x = area.x + Line::from(buffer).width() as u16;
    frame.set_cursor_position((cursor_x, area.y));
}
