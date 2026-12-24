//! What both layouts of the text next to the scene are made of.

use chrono::{Duration, NaiveDateTime};
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use super::{metrics::Metric, shared as hero_shared};
use crate::{
    app::state::AppState,
    domain::weather::{ForecastBundle, HourlyForecast},
    resilience::freshness::FreshnessState,
    ui::{
        blocks::{BLOCK_RAMP, normalized, ramp_char},
        pixel::blend,
        theme::Theme,
    },
};

/// Longer lines are harder to read.
pub(super) const TEXT_COLUMNS: usize = 46;

/// Hours in a strip, with one column for each.
pub(super) const STRIP_HOURS: usize = 24;

/// Blank columns between two values.
const GAP: usize = 2;

/// Puts blank rows between the sections, and one above them if there is room for
/// all. Areas that are too short lose rows from the end.
pub(super) fn spread(sections: Vec<Vec<Line<'static>>>, rows: usize) -> Vec<Line<'static>> {
    let sections: Vec<_> = sections.into_iter().filter(|it| !it.is_empty()).collect();
    let taken: usize = sections.iter().map(Vec::len).sum();
    let spare = rows.saturating_sub(taken);
    let mut lines = Vec::with_capacity(rows);
    if spare > sections.len() {
        lines.push(Line::default());
    }
    for (index, section) in sections.into_iter().enumerate() {
        if index > 0 && index <= spare {
            lines.push(Line::default());
        }
        lines.extend(section);
    }
    lines.truncate(rows);
    lines
}

/// Breaks a text between words.
pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// Values side by side, in as many rows as they need.
pub(super) fn flow(metrics: &[Metric], width: usize, theme: Theme) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = Vec::new();
    for metric in metrics {
        let fits = |line: &Line| line.width() + GAP + metric.width() <= width;
        match lines.last_mut().filter(|line| fits(line)) {
            Some(line) => {
                line.push_span(Span::raw(" ".repeat(GAP)));
                line.extend(metric.spans(theme, Modifier::BOLD));
            }
            None => lines.push(Line::from_iter(metric.spans(theme, Modifier::BOLD))),
        }
    }
    lines
}

/// The next sunrise or sunset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SunTurn {
    pub name: &'static str,
    pub at: NaiveDateTime,
    /// How long it is from now.
    pub left: Duration,
}

pub(super) fn next_sun_turn(weather: &ForecastBundle) -> Option<SunTurn> {
    let now = weather.local_now()?;
    let turns = weather
        .daily
        .iter()
        .flat_map(|day| [("Sunrise", day.sunrise), ("Sunset", day.sunset)]);
    turns
        .filter_map(|(name, at)| Some((name, at?)))
        .find(|(_, at)| *at > now)
        .map(|(name, at)| SunTurn {
            name,
            at,
            left: at - now,
        })
}

/// Bars for the next hours, between two values that do not depend on them, so
/// that a calm day looks calm. Hours without a value stay blank.
pub(super) fn strip(
    hourly: &[HourlyForecast],
    value: impl Fn(&HourlyForecast) -> Option<f32>,
    (low, high): (f32, f32),
    theme: Theme,
) -> Span<'static> {
    let bar = |hour: &HourlyForecast| {
        value(hour).map_or(' ', |value| {
            ramp_char(normalized(value, low, high), &BLOCK_RAMP)
        })
    };
    let bars: String = hourly.iter().take(STRIP_HOURS).map(bar).collect();
    let color = blend(theme.border, theme.info, 0.7);
    Span::styled(bars, Style::default().fg(color))
}

/// What is wrong with the forecast, if anything is: how old it is, and why.
pub(super) fn trouble(state: &AppState, width: usize, theme: Theme) -> Vec<Line<'static>> {
    let (flag, color) = match state.refresh_meta.state {
        FreshnessState::Fresh => return Vec::new(),
        FreshnessState::Stale => ("⚠ Stale", theme.warning),
        FreshnessState::Offline => ("⚠ Offline", theme.danger),
    };
    let age = state.refresh_meta.age_label().map_or_else(
        || "not updated yet".to_string(),
        |age| format!("updated {age} ago"),
    );
    let mut lines = vec![Line::from(vec![
        Span::styled(
            flag,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" · {age}"), Style::default().fg(theme.muted_text)),
    ])];
    let reason = hero_shared::fetch_context_line(state, width);
    lines.extend(reason.map(|reason| Line::styled(reason, Style::default().fg(theme.warning))));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sample_bundle, sample_hourly, state_test_cli, test_theme};
    use ratatui::style::Color;

    fn section(rows: usize) -> Vec<Line<'static>> {
        vec![Line::from("x"); rows]
    }

    fn text(lines: &[Line]) -> Vec<String> {
        lines.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn blank_rows_only_go_where_there_is_room() {
        let sections = || vec![section(1), section(0), section(1), section(1)];
        assert_eq!(text(&spread(sections(), 3)), ["x", "x", "x"]);
        assert_eq!(text(&spread(sections(), 4)), ["x", "", "x", "x"]);
        assert_eq!(text(&spread(sections(), 9)), ["", "x", "", "x", "", "x"]);
        assert_eq!(text(&spread(sections(), 2)), ["x", "x"]);
    }

    #[test]
    fn long_texts_break_between_words() {
        assert_eq!(
            wrap("Rain until 14:00, then dry.", 12),
            ["Rain until", "14:00, then", "dry."]
        );
        assert!(wrap("", 12).is_empty());
    }

    #[test]
    fn values_move_to_the_next_row_whole() {
        let metric = |label| Metric::new(label, "1", Color::White);
        let metrics = [metric("Aaaa"), metric("Bbbb"), metric("Cccc")];
        assert_eq!(
            text(&flow(&metrics, 15, test_theme())),
            ["Aaaa 1  Bbbb 1", "Cccc 1"]
        );
    }

    #[test]
    fn calm_days_have_flat_strips() {
        let hours: Vec<_> = [7.0, 7.4, 6.8]
            .into_iter()
            .map(|celsius| HourlyForecast {
                temperature_2m_c: Some(celsius),
                ..sample_hourly()
            })
            .collect();
        let strip = |scale| strip(&hours, |hour| hour.temperature_2m_c, scale, test_theme());
        assert_eq!(strip((2.0, 12.0)).content, "▅▅▄");
        assert_eq!(strip((6.8, 7.4)).content, "▃█▁");
        let missing = super::strip(&hours, |_| None, (0.0, 1.0), test_theme());
        assert_eq!(missing.content, "   ");
    }

    #[test]
    fn the_next_turn_of_the_sun_may_be_tomorrow() {
        let mut bundle = sample_bundle();
        let now = bundle.local_now().expect("time");
        bundle.daily[0].sunrise = Some(now - Duration::hours(5));
        bundle.daily[0].sunset = Some(now + Duration::hours(2));
        let turn = next_sun_turn(&bundle).expect("sunset");
        assert_eq!((turn.name, turn.left), ("Sunset", Duration::hours(2)));

        bundle.daily[0].sunset = Some(now - Duration::hours(1));
        assert_eq!(next_sun_turn(&bundle), None);
        let mut tomorrow = bundle.daily[0].clone();
        tomorrow.sunrise = Some(now + Duration::hours(9));
        bundle.daily.push(tomorrow);
        assert_eq!(next_sun_turn(&bundle).map(|it| it.name), Some("Sunrise"));
    }

    #[test]
    fn trouble_is_only_there_when_there_is_some() {
        let mut state = AppState::new(&state_test_cli());
        state.last_error = Some("no route to host".to_string());
        state.refresh_meta.state = FreshnessState::Fresh;
        assert!(trouble(&state, 40, test_theme()).is_empty());
        state.refresh_meta.state = FreshnessState::Offline;
        let lines = text(&trouble(&state, 40, test_theme()));
        assert_eq!(lines[0], "⚠ Offline · not updated yet");
        assert_eq!(lines[1], "Last fetch failed: no route to host");
    }
}
