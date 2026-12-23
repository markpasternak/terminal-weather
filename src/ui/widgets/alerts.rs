#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::must_use_candidate
)]

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use super::scene::scene_colors;
use crate::{
    app::state::AppState,
    domain::alerts::{AlertSeverity, WeatherAlert},
    ui::{
        pixel::Rgb,
        theme::{ColorCapability, Theme, resolved_theme},
    },
};

/// How long each alert leads the strip before the next one takes over.
const ALERT_ROTATION_SECONDS: f32 = 4.0;

/// How much of the strip the colour of the alert fills before it has faded.
const GLOW_REACH: f32 = 0.7;

const SEPARATOR: &str = "   ";

pub fn render(frame: &mut Frame, area: Rect, alerts: &[WeatherAlert], state: &AppState) {
    if alerts.is_empty() || area.height == 0 || area.width < 10 {
        return;
    }
    let theme = resolved_theme(state);
    let seconds = state.animation_clock.elapsed_seconds;
    let first = (seconds / ALERT_ROTATION_SECONDS) as usize % alerts.len();

    let strip = Style::default().fg(theme.text).bg(theme.surface_alt);
    frame.buffer_mut().set_style(area, strip);
    let scenes = scene_colors(state);
    if let Some(capability) = scenes {
        glow(frame, area, (&alerts[first], seconds), theme, capability);
    }
    // Words in the colour of the alert would drown in its glow.
    let words = |alert| alert_spans(alert, scenes.is_some(), theme);
    let in_turn = alerts.iter().cycle().skip(first).take(alerts.len());
    let line = strip_line(in_turn.map(words), usize::from(area.width) - 1);
    let text = Rect {
        x: area.x + 1,
        width: area.width - 1,
        ..area
    };
    frame.render_widget(line, text);
}

/// As many alerts as fit side by side. The first one is always there, if need be
/// without its end.
fn strip_line(alerts: impl Iterator<Item = Vec<Span<'static>>>, width: usize) -> Line<'static> {
    let mut line = Line::default();
    for entry in alerts {
        if line.spans.is_empty() {
            line.extend(shortened(entry, width));
            continue;
        }
        let needed: usize = entry.iter().map(Span::width).sum();
        if line.width() + SEPARATOR.len() + needed > width {
            break;
        }
        line.push_span(Span::raw(SEPARATOR));
        line.extend(entry);
    }
    line
}

/// What to do, why, and when.
fn alert_spans(alert: &WeatherAlert, on_glow: bool, theme: Theme) -> Vec<Span<'static>> {
    let color = if on_glow {
        theme.text
    } else {
        alert_color(theme, alert.severity)
    };
    let bold = Style::default().fg(color).add_modifier(Modifier::BOLD);
    vec![
        Span::styled(format!("{} {}", alert.icon, alert_advice(alert)), bold),
        Span::raw(format!(" · {} · ", alert.message)),
        Span::styled(alert_time(alert.eta_hours), bold),
    ]
}

fn shortened(spans: Vec<Span<'static>>, width: usize) -> Vec<Span<'static>> {
    let mut left = width;
    let mut kept = Vec::new();
    for mut span in spans {
        if left == 0 {
            break;
        }
        if span.width() > left {
            let mut text = span.content.into_owned();
            while !text.is_empty() && Line::from(text.as_str()).width() >= left {
                text.pop();
            }
            text.push('…');
            span.content = text.into();
            kept.push(span);
            break;
        }
        left -= span.width();
        kept.push(span);
    }
    kept
}

/// Lights the strip from the left in the colour of the alert. Danger breathes.
fn glow(
    frame: &mut Frame,
    area: Rect,
    (alert, seconds): (&WeatherAlert, f32),
    theme: Theme,
    capability: ColorCapability,
) {
    let colors = (
        Rgb::from_color(alert_color(theme, alert.severity)),
        Rgb::from_color(theme.surface_alt),
    );
    let (Some(color), Some(surface)) = colors else {
        return;
    };
    let strength = if alert.severity == AlertSeverity::Danger {
        0.42 + 0.1 * (seconds * 2.6).sin()
    } else {
        0.34
    };
    for position in area.positions() {
        let across = f32::from(position.x - area.x) / f32::from(area.width);
        let left = (1.0 - across / GLOW_REACH).max(0.0);
        if let Some(cell) = frame.buffer_mut().cell_mut(position) {
            cell.set_bg(surface.mix(color, strength * left).to_color(capability));
        }
    }
}

fn alert_color(theme: Theme, severity: AlertSeverity) -> Color {
    match severity {
        AlertSeverity::Danger => theme.danger,
        AlertSeverity::Warning => theme.warning,
        AlertSeverity::Info => theme.info,
    }
}

fn alert_time(eta_hours: Option<usize>) -> String {
    match eta_hours {
        None => "today".to_string(),
        Some(0) => "now".to_string(),
        Some(hours) => format!("in {hours}h"),
    }
}

fn alert_advice(alert: &WeatherAlert) -> &'static str {
    let message = alert.message.to_ascii_lowercase();
    let keyword_table: &[(&[&str], &str)] = &[
        (&["freezing", "snow", "cold", "ice"], "Dress for winter"),
        (&["gust", "wind"], "Secure loose items"),
        (&["uv", "heat"], "Stay out of the sun"),
        (&["visibility", "fog"], "Allow extra travel time"),
        (&["thunder", "precip", "rain"], "Take rain gear"),
    ];
    for (keywords, advice) in keyword_table {
        if keywords.iter().any(|kw| message.contains(kw)) {
            return advice;
        }
    }
    match alert.severity {
        AlertSeverity::Danger => "Act now",
        AlertSeverity::Warning => "Plan ahead",
        AlertSeverity::Info => "Stay aware",
    }
}

#[must_use]
pub fn alert_row_height(alerts: &[WeatherAlert]) -> u16 {
    u16::from(!alerts.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::test_theme;
    use ratatui::{Terminal, backend::TestBackend};

    fn alert(message: &str, eta_hours: Option<usize>, severity: AlertSeverity) -> WeatherAlert {
        WeatherAlert {
            icon: "⚡",
            message: message.to_string(),
            eta_hours,
            severity,
        }
    }

    fn strip(alerts: &[WeatherAlert], width: usize) -> String {
        let words = alerts
            .iter()
            .map(|alert| alert_spans(alert, false, test_theme()));
        strip_line(words, width).to_string()
    }

    #[test]
    fn alert_row_height_zero_for_empty() {
        assert_eq!(alert_row_height(&[]), 0);
    }

    #[test]
    fn alert_row_height_one_for_non_empty() {
        let one = alert("Test alert", Some(1), AlertSeverity::Info);
        assert_eq!(alert_row_height(std::slice::from_ref(&one)), 1);
        assert_eq!(alert_row_height(&[one.clone(), one]), 1);
    }

    #[test]
    fn alerts_say_what_to_do_why_and_when() {
        let fog = alert("Low visibility: 0.8km", Some(2), AlertSeverity::Warning);
        let expected = "⚡ Allow extra travel time · Low visibility: 0.8km · in 2h";
        assert_eq!(strip(&[fog], 100), expected);
        assert_eq!(alert_time(Some(0)), "now");
        assert_eq!(alert_time(None), "today");
        let other = alert("Test", None, AlertSeverity::Danger);
        assert_eq!(alert_advice(&other), "Act now");
    }

    #[test]
    fn alerts_share_the_strip_only_if_they_fit() {
        let storm = alert("Thunderstorms expected", Some(0), AlertSeverity::Danger);
        let both = [storm.clone(), storm];
        assert_eq!(strip(&both, 120).matches("Thunderstorms").count(), 2);
        assert_eq!(strip(&both, 60).matches("Thunderstorms").count(), 1);
        for width in 1..60 {
            let text = Line::from(strip(&both, width));
            assert!(text.width() <= width, "{width}: {text}");
        }
        assert!(strip(&both, 20).ends_with('…'));
    }

    #[test]
    fn severity_decides_the_color() {
        let theme = test_theme();
        assert_eq!(alert_color(theme, AlertSeverity::Danger), theme.danger);
        assert_eq!(alert_color(theme, AlertSeverity::Warning), theme.warning);
        assert_eq!(alert_color(theme, AlertSeverity::Info), theme.info);
    }

    #[test]
    fn the_glow_fades_towards_the_right() {
        let danger = alert("Gusts", None, AlertSeverity::Danger);
        let area = Rect::new(0, 0, 40, 1);
        let mut terminal = Terminal::new(TestBackend::new(40, 1)).expect("terminal");
        let theme = Theme {
            surface_alt: Color::Rgb(20, 30, 40),
            ..test_theme()
        };
        terminal
            .draw(|frame| {
                glow(
                    frame,
                    area,
                    (&danger, 0.0),
                    theme,
                    ColorCapability::TrueColor,
                );
            })
            .expect("draw");
        let buf = terminal.backend().buffer();
        assert_ne!(buf[(0, 0)].bg, buf[(20, 0)].bg);
        assert_eq!(buf[(39, 0)].bg, theme.surface_alt);
    }
}
