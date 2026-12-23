//! One line that shows how far the day or the night has come.

use std::cmp::Ordering;

use chrono::{Duration, NaiveDateTime};

use super::{Color, ForecastBundle, Line, Modifier, Span, Style, Theme};
use crate::ui::pixel::blend;

/// Shorter tracks say less than the two times next to them.
const MIN_TRACK: usize = 8;
const MAX_TRACK: usize = 44;

/// The stretch between two sun events that the current time falls in.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stretch {
    from: NaiveDateTime,
    to: NaiveDateTime,
    is_day: bool,
}

pub(super) fn daylight_line(
    weather: &ForecastBundle,
    theme: Theme,
    width: usize,
) -> Option<Line<'static>> {
    let now = weather.local_now()?;
    let stretch = current_stretch(weather, now)?;
    let left = stretch.to - now;
    let (symbol, start_color, end_color, noun) = if stretch.is_day {
        ("☀", theme.landmark_warm, theme.warning, "of daylight left")
    } else {
        ("☾", theme.landmark_cool, theme.info, "until sunrise")
    };
    let from = format!("{symbol} {} ", stretch.from.format("%H:%M"));
    let to = format!(" {}", stretch.to.format("%H:%M"));
    let note = format!(
        "  {}h {:02}m {noun}",
        left.num_hours(),
        left.num_minutes() % 60
    );

    let times = from.chars().count() + to.chars().count();
    let with_note = times + note.chars().count() + MIN_TRACK * 2 <= width;
    let note = if with_note { note } else { String::new() };
    let track = width
        .saturating_sub(times + note.chars().count())
        .min(MAX_TRACK);
    if track < MIN_TRACK {
        return None;
    }

    let muted = Style::default().fg(theme.muted_text);
    let mut spans = vec![Span::styled(from, muted)];
    spans.extend(track_spans(
        track,
        share_passed(stretch, now),
        start_color,
        end_color,
        theme,
    ));
    spans.push(Span::styled(to, muted));
    spans.push(Span::styled(note, muted));
    Some(Line::from(spans))
}

fn current_stretch(weather: &ForecastBundle, now: NaiveDateTime) -> Option<Stretch> {
    let today = weather.daily.first()?;
    let (sunrise, sunset) = (today.sunrise?, today.sunset?);
    let day = Duration::days(1);
    let (from, to, is_day) = if now < sunrise {
        (sunset - day, sunrise, false)
    } else if now < sunset {
        (sunrise, sunset, true)
    } else {
        let next = weather.daily.get(1).and_then(|tomorrow| tomorrow.sunrise);
        (sunset, next.unwrap_or(sunrise + day), false)
    };
    (from < to).then_some(Stretch { from, to, is_day })
}

#[allow(clippy::cast_precision_loss)]
fn share_passed(stretch: Stretch, now: NaiveDateTime) -> f32 {
    let whole = (stretch.to - stretch.from).num_minutes().max(1) as f32;
    ((now - stretch.from).num_minutes() as f32 / whole).clamp(0.0, 1.0)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn track_spans(
    track: usize,
    passed: f32,
    start: Color,
    end: Color,
    theme: Theme,
) -> Vec<Span<'static>> {
    let marker = (passed * (track - 1) as f32).round() as usize;
    (0..track)
        .map(|cell| {
            let color = blend(start, end, cell as f32 / track as f32);
            let style = Style::default();
            match cell.cmp(&marker) {
                Ordering::Less => Span::styled("━", style.fg(color)),
                Ordering::Equal => {
                    Span::styled("●", style.fg(theme.text).add_modifier(Modifier::BOLD))
                }
                Ordering::Greater => Span::styled("─", style.fg(theme.border)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::super::test_support::sample_bundle;
    use super::*;
    use crate::{app::state::AppState, test_support::state_test_cli, ui::theme::resolved_theme};
    use chrono::{NaiveDate, NaiveTime};

    fn at(day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        let date = NaiveDate::from_ymd_opt(2026, 3, day).expect("valid date");
        date.and_time(NaiveTime::from_hms_opt(hour, minute, 0).expect("valid time"))
    }

    fn bundle() -> ForecastBundle {
        let mut bundle = sample_bundle();
        let mut day = bundle.daily[0].clone();
        day.sunrise = Some(at(10, 6, 0));
        day.sunset = Some(at(10, 18, 0));
        let mut next = day.clone();
        next.sunrise = Some(at(11, 5, 58));
        next.sunset = Some(at(11, 18, 2));
        bundle.daily = vec![day, next];
        bundle
    }

    #[test]
    fn stretches_follow_the_sun() {
        let bundle = bundle();
        let stretch = |hour| current_stretch(&bundle, at(10, hour, 0)).expect("a stretch");
        assert_eq!(stretch(3).to, at(10, 6, 0));
        assert!(!stretch(3).is_day);
        assert!(stretch(12).is_day);
        assert_eq!(stretch(22).to, at(11, 5, 58));
        assert!((share_passed(stretch(12), at(10, 12, 0)) - 0.5).abs() < 0.01);
    }

    #[test]
    fn track_fits_the_width_and_marks_now() {
        let theme = resolved_theme(&AppState::new(&state_test_cli()));
        for width in 0..90 {
            let Some(line) = daylight_line(&bundle(), theme, width) else {
                assert!(width < 24, "{width}");
                continue;
            };
            assert!(line.width() <= width, "{width}: {line}");
            assert_eq!(line.to_string().matches('●').count(), 1);
        }
    }

    #[test]
    fn polar_days_have_no_track() {
        let mut bundle = bundle();
        bundle.daily[0].sunrise = None;
        assert_eq!(current_stretch(&bundle, at(10, 12, 0)), None);
    }
}
