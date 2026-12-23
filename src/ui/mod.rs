#![allow(clippy::cast_possible_truncation)]

pub mod animation;
pub(crate) mod blocks;
mod footer;
pub mod layout;
pub mod narrative;
pub mod particles;
pub mod pixel;
pub mod symbols;
pub mod theme;
pub mod widgets;

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::ui::widgets::shared::panel_block;
use crate::{
    app::state::{AppMode, AppState},
    cli::Cli,
    domain::weather::{HourlyViewMode, weather_label_for_time},
    resilience::freshness::FreshnessState,
    ui::{
        animation::{SeededMotion, UiMotionContext},
        narrative::build_narrative,
        theme::resolved_theme,
    },
};
use footer::render_footer;
#[cfg(test)]
pub(crate) use footer::{footer_text_for_width, update_hint_for_width};

const MIN_RENDER_WIDTH: u16 = 20;
const MIN_RENDER_HEIGHT: u16 = 10;

#[must_use]
pub fn motion_context(state: &AppState, lane: &str) -> UiMotionContext {
    let animate = state.animate_ui && state.motion_mode.allows_animation();
    UiMotionContext {
        elapsed_seconds: if animate {
            state.animation_clock.elapsed_seconds
        } else {
            0.0
        },
        dt_seconds: if animate {
            state.animation_clock.dt_seconds
        } else {
            0.0
        },
        frame_index: state.animation_clock.frame_index,
        motion_mode: state.motion_mode,
        seed: SeededMotion::new(state.motion_seed(lane)),
        weather_profile: state.weather_motion_profile,
        transition_progress: state.transition_progress(),
        animate,
    }
}

pub fn render(frame: &mut Frame, state: &AppState, cli: &Cli) {
    let area = frame.area();
    let theme = resolved_theme(state);

    if area.width < MIN_RENDER_WIDTH || area.height < MIN_RENDER_HEIGHT {
        if !widgets::waiting::render_tiny(frame, area, state) {
            render_small_terminal_hint(frame, area, theme, state);
        }
        return;
    }
    if !widgets::waiting::render(frame, area, state) {
        render_weather(frame, area, state, cli);
    }
    if state.command_bar.open && !has_modal_overlay(state) {
        let last_row = Rect::new(area.x, area.bottom() - 1, area.width, 1);
        widgets::command_bar::render(frame, last_row, state);
    }
    render_modal_overlay(frame, area, state, cli);
}

fn render_weather(frame: &mut Frame, area: Rect, state: &AppState, cli: &Cli) {
    let content_area = content_area_with_footer(frame, area, state);
    let alerts = state
        .weather
        .as_ref()
        .map(|bundle| crate::domain::alerts::scan_alerts(bundle, state.units))
        .unwrap_or_default();
    if !widgets::full_screen::hides_panels(state) {
        render_main_panels(frame, content_area, state, cli, &alerts);
    }
    widgets::full_screen::render(frame, area, state);
    render_status_badge(frame, content_area, state);
    widgets::notice::render(frame, area, state);
}

fn render_small_terminal_hint(
    frame: &mut Frame,
    area: Rect,
    theme: crate::ui::theme::Theme,
    state: &AppState,
) {
    let warning = Paragraph::new(small_terminal_hint_lines(
        area.width.saturating_sub(2),
        theme,
        state,
    ))
    .style(Style::default().fg(theme.text).bg(theme.surface))
    .block(
        panel_block()
            .title("terminal weather")
            .style(Style::default().fg(theme.text).bg(theme.surface))
            .border_style(Style::default().fg(theme.border).bg(theme.surface)),
    );
    frame.render_widget(warning, area);
}

fn small_terminal_hint_lines(
    inner_width: u16,
    theme: crate::ui::theme::Theme,
    state: &AppState,
) -> Vec<Line<'static>> {
    let mut lines = compact_logo_lines(inner_width)
        .into_iter()
        .map(|line| {
            Line::from(line).style(
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            )
        })
        .collect::<Vec<_>>();
    lines.push(Line::from(""));
    append_small_terminal_weather(&mut lines, state);
    lines.extend([
        Line::from("Too small for full render"),
        Line::from(format!("Need {MIN_RENDER_WIDTH}x{MIN_RENDER_HEIGHT}+")),
        Line::from(""),
        small_terminal_tip_line(theme),
    ]);
    lines
}

fn append_small_terminal_weather(lines: &mut Vec<Line<'static>>, state: &AppState) {
    let Some(weather) = &state.weather else {
        return;
    };
    lines.push(Line::from(format!(
        "{}° {}",
        weather.current_temp(state.units),
        weather_label_for_time(weather.current.weather_code, weather.current.is_day)
    )));
    let narrative = build_narrative(state, weather);
    lines.push(Line::from(narrative.now_action));
    lines.push(Line::from(format!(
        "{} Confidence {} · {}",
        narrative.confidence_symbol,
        narrative.confidence.label(),
        narrative.reliability
    )));
}

fn small_terminal_tip_line(theme: crate::ui::theme::Theme) -> Line<'static> {
    Line::from(vec![
        Span::styled("Tip: press ", Style::default().fg(theme.muted_text)),
        Span::styled(
            "Q",
            Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" to quit", Style::default().fg(theme.muted_text)),
    ])
}

fn content_area_with_footer(frame: &mut Frame, area: Rect, state: &AppState) -> Rect {
    if area.height <= MIN_RENDER_HEIGHT {
        return area;
    }
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(area);
    // The keys in the bar do not work while a dialog is open. The row stays
    // empty then, so that the panels keep their size.
    if has_modal_overlay(state) {
        let empty = Style::default().bg(resolved_theme(state).surface);
        frame.buffer_mut().set_style(sections[1], empty);
    } else {
        render_footer(frame, sections[1], state);
    }
    sections[0]
}

fn render_main_panels(
    frame: &mut Frame,
    content_area: Rect,
    state: &AppState,
    cli: &Cli,
    alerts: &[crate::domain::alerts::WeatherAlert],
) {
    let draws_scenes = widgets::draws_scenes(state);
    let constraints = panel_constraints(content_area, state.hourly_view_mode, draws_scenes);
    let alert_height = crate::ui::widgets::alerts::alert_row_height(alerts);

    if alert_height > 0 {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                constraints[0],
                Constraint::Length(alert_height),
                constraints[1],
                constraints[2],
            ])
            .split(content_area);

        widgets::hero::render(frame, chunks[0], state, cli);
        widgets::alerts::render(frame, chunks[1], alerts, state);
        widgets::hourly::render(frame, chunks[2], state, cli);
        widgets::daily::render(frame, chunks[3], state, cli);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(content_area);
    widgets::hero::render(frame, chunks[0], state, cli);
    widgets::hourly::render(frame, chunks[1], state, cli);
    widgets::daily::render(frame, chunks[2], state, cli);
}

fn render_modal_overlay(frame: &mut Frame, area: Rect, state: &AppState, cli: &Cli) {
    if state.mode == AppMode::SelectingLocation {
        widgets::selector::render(frame, area, state);
    } else if state.settings_open {
        widgets::settings::render(frame, area, state);
    } else if state.city_picker_open {
        widgets::city_picker::render(frame, area, state);
    } else if state.help_open {
        widgets::help::render(frame, area, state, cli);
    }
}

fn compact_logo_lines(inner_width: u16) -> Vec<&'static str> {
    if inner_width >= 16 {
        vec![
            "terminal-weather",
            " .--.   .--.   ",
            " (tw)---(wx)   ",
            " '--'   '--'   ",
        ]
    } else if inner_width >= 8 {
        vec!["terminal", "weather", "[ tw ]"]
    } else {
        vec!["tw"]
    }
}

fn render_status_badge(frame: &mut Frame, area: Rect, state: &AppState) {
    let theme = resolved_theme(state);

    // An old forecast is no problem yet while the first try for a new one runs.
    let is_first_try = state.fetch_in_flight && state.refresh_meta.consecutive_failures == 0;
    let label = match state.refresh_meta.state {
        _ if is_first_try => Some((
            format!("{} syncing", spinner(state.animation_clock.elapsed_seconds)),
            theme.info,
        )),
        FreshnessState::Offline => Some((freshness_badge_text("⚠ offline", state), theme.danger)),
        FreshnessState::Stale => Some((freshness_badge_text("⚠ stale", state), theme.warning)),
        FreshnessState::Fresh => None,
    };

    if let Some((text, color)) = label {
        let width = (text.chars().count() as u16 + 2).min(area.width);
        let badge_area = Rect {
            x: area.right().saturating_sub(width + 1),
            y: area.y,
            width,
            height: 1,
        };
        // A filled label stands out on a border where coloured text would not.
        let style = Style::default().fg(theme.top).bg(color);
        let badge = Paragraph::new(Line::from(format!(" {text} ")))
            .style(style.add_modifier(Modifier::BOLD));
        frame.render_widget(badge, badge_area);
    }
}

fn freshness_badge_text(label: &str, state: &AppState) -> String {
    state.refresh_meta.retry_in_seconds().map_or_else(
        || label.to_string(),
        |secs| format!("{label} · retry {secs}s"),
    )
}

fn panel_constraints(
    content_area: Rect,
    requested_hourly_mode: HourlyViewMode,
    draws_scenes: bool,
) -> [Constraint; 3] {
    if draws_scenes && requested_hourly_mode != HourlyViewMode::Table && content_area.width >= 62 {
        let with_cards = requested_hourly_mode == HourlyViewMode::Hybrid;
        return scene_constraints(content_area.height, with_cards);
    }
    let use_table_layout =
        requested_hourly_mode == HourlyViewMode::Table || content_area.width < 70;

    if use_table_layout {
        return table_constraints(content_area.height);
    }

    if let Some(hourly_len) = adaptive_hourly_length(content_area.height, requested_hourly_mode) {
        let hero_min = if requested_hourly_mode == HourlyViewMode::Hybrid {
            7
        } else {
            6
        };
        return [
            Constraint::Min(hero_min),
            Constraint::Length(hourly_len),
            Constraint::Min(6),
        ];
    }

    default_constraints()
}

/// The hourly sky needs few rows. The rest goes to the hero and the week.
fn scene_constraints(height: u16, with_cards: bool) -> [Constraint; 3] {
    let hourly = match height {
        ..26 => 8,
        26..34 => 9,
        34..48 => 12,
        _ => 14,
    };
    [
        Constraint::Fill(11),
        Constraint::Length(if with_cards { hourly + 3 } else { hourly }),
        Constraint::Fill(9),
    ]
}

fn table_constraints(height: u16) -> [Constraint; 3] {
    if height >= 60 {
        [
            Constraint::Percentage(52),
            Constraint::Percentage(18),
            Constraint::Percentage(30),
        ]
    } else if height >= 52 {
        [
            Constraint::Percentage(54),
            Constraint::Percentage(18),
            Constraint::Percentage(28),
        ]
    } else if height >= 40 {
        [
            Constraint::Percentage(50),
            Constraint::Percentage(18),
            Constraint::Percentage(32),
        ]
    } else if height >= 32 {
        [
            Constraint::Percentage(46),
            Constraint::Percentage(20),
            Constraint::Percentage(34),
        ]
    } else {
        default_constraints()
    }
}

fn adaptive_hourly_length(height: u16, mode: HourlyViewMode) -> Option<u16> {
    match mode {
        HourlyViewMode::Hybrid if height >= 22 => Some(hybrid_hourly_length(height)),
        // The chart needs eight rows and a line of context. A smaller panel shows
        // the table, which should not take the space of a chart.
        HourlyViewMode::Chart if height >= 28 => Some(chart_hourly_length(height)),
        _ => None,
    }
}

fn hybrid_hourly_length(height: u16) -> u16 {
    if height >= 36 {
        11
    } else if height >= 28 {
        10
    } else {
        9
    }
}

fn chart_hourly_length(height: u16) -> u16 {
    if height >= 36 { 13 } else { 11 }
}

fn default_constraints() -> [Constraint; 3] {
    [
        Constraint::Percentage(42),
        Constraint::Percentage(22),
        Constraint::Percentage(36),
    ]
}

fn has_modal_overlay(state: &AppState) -> bool {
    state.mode == AppMode::SelectingLocation
        || state.settings_open
        || state.city_picker_open
        || state.help_open
}

#[allow(clippy::cast_sign_loss)]
fn spinner(elapsed_seconds: f32) -> &'static str {
    const FRAMES: [&str; 4] = ["-", "\\", "|", "/"];
    const STEPS_PER_SECOND: f32 = 8.0;
    FRAMES[(elapsed_seconds * STEPS_PER_SECOND) as usize % FRAMES.len()]
}

#[cfg(test)]
mod tests;
