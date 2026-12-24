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
const ACTIONS: [Action; 13] = [
    action("R", "Refresh", 4),
    action("V", "View", 7),
    action("D", "Details", 5),
    action("Z", "Full screen", 6),
    action("L", "Cities", 2),
    action("S", "Settings", 3),
    action("M", "Sound", 8),
    action("←/→", "Scroll", 9),
    action("F/C", "Units", 11),
    action(FOCUS_KEY, "Focus", 12),
    action(COMMAND_KEY, "Command", 10),
    action("Q", "Quit", 1),
    action("F1/?", "Help", 0),
];
const FOCUS_KEY: &str = "Tab";
const COMMAND_KEY: &str = ":";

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

pub(super) fn render_footer(frame: &mut Frame, area: Rect, state: &AppState) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let theme = super::theme::resolved_theme(state);
    let text_spans = footer_text_for_width(area.width, state, theme);
    let footer = Paragraph::new(Line::from(text_spans)).style(Style::default().bg(theme.surface));

    frame.render_widget(footer, area);
}
