//! The next parts of the day as postcards: evening, night, morning, noon.

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::Span,
};

use super::daypart::temp_range;
use crate::{
    app::state::AppState,
    domain::weather::{
        Daypart, DaypartSummary, ForecastBundle, daypart_for_time, round_wind_speed,
        summarize_dayparts, weather_code_to_category, weather_icon, weather_label_for_time,
    },
    ui::{
        motion_context,
        pixel::{Rgb, label::write_over, noise::smoothstep},
        theme::{ColorCapability, Theme, icon_color},
        widgets::{
            landmark::vista::panorama::{self, Look},
            scene::{grade, reveal, saturation},
        },
    },
};

const CARDS: usize = 4;

/// Parts of the day that still have hours ahead, the current one first.
fn upcoming(bundle: &ForecastBundle) -> Vec<DaypartSummary> {
    let mut parts = summarize_dayparts(&bundle.hourly, bundle.current.weather_code, 3);
    parts.retain(|part| part.sample_count > 0);
    parts.sort_by_key(|part| (part.date, part.daypart.first_hour()));
    parts.truncate(CARDS);
    parts
}

/// Index of the hour in the middle of a part.
fn middle_hour(bundle: &ForecastBundle, part: &DaypartSummary) -> usize {
    let first = bundle.hourly.iter().position(|hour| {
        hour.time.date() == part.date && daypart_for_time(hour.time) == part.daypart
    });
    first.unwrap_or(0) + part.sample_count / 2
}

pub(super) fn render(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    bundle: &ForecastBundle,
    theme: Theme,
    capability: ColorCapability,
) {
    let parts = upcoming(bundle);
    if parts.is_empty() {
        return;
    }
    let look = Look {
        theme,
        capability,
        fetched_at: bundle.fetched_at,
        first: 0,
        revealed: reveal(state),
        saturation: saturation(state),
    };
    let picks = parts
        .iter()
        .map(|part| (middle_hour(bundle, part), part.weather_code));
    let cards = panorama::cards(bundle, picks, motion_context(state, "parts"));
    let columns = f32::from(area.width) / parts.len() as f32;
    let gap = Rgb::from_color(theme.surface).unwrap_or_default();
    let buf = frame.buffer_mut();
    state.parts_cache.draw(cards, look, area, buf, |canvas| {
        grade(canvas, state);
        canvas.shade(|at, scene| {
            let along = at.x % columns;
            if at.x > 1.0 && along < 1.0 {
                return gap;
            }
            // Darker on the left, where the text is.
            let shade = 0.74 * smoothstep(0.95, 0.35, along / columns);
            scene.mix(gap.scale(0.6), shade)
        });
    });
    for (index, part) in parts.iter().enumerate() {
        let left = area.x + (index as f32 * columns).ceil() as u16 + 1;
        let lines = words(part, state, theme);
        for (row, line) in (area.y..area.bottom()).zip(lines) {
            write_line(buf, area, (left, row), line, capability);
        }
    }
}

fn write_line(
    buf: &mut Buffer,
    area: Rect,
    (mut x, y): (u16, u16),
    line: Vec<Span<'static>>,
    capability: ColorCapability,
) {
    for span in line {
        let color = span.style.fg.and_then(Rgb::from_color);
        let color = color.unwrap_or(Rgb::WHITE);
        write_over(buf, area, (x, y), &span.content, color, capability);
        x += span.content.chars().count() as u16;
    }
}

/// The text of a card, most important line first.
fn words(part: &DaypartSummary, state: &AppState, theme: Theme) -> [Vec<Span<'static>>; 4] {
    let is_day = matches!(part.daypart, Daypart::Morning | Daypart::Noon);
    let code = part.weather_code;
    let icon = weather_icon(code, state.settings.icon_mode, is_day);
    let fg = |color| Style::default().fg(color);
    let chance = part
        .precip_probability_max
        .map_or_else(String::new, |chance| format!(" {chance:.0}%"));
    let wind = part.wind_max_kmh.map_or_else(
        || "--".to_string(),
        |wind| format!("Wind {} m/s", round_wind_speed(wind)),
    );
    [
        vec![Span::styled(
            format!(
                " {} {} ",
                part.date.format("%a"),
                part.daypart.label().to_lowercase()
            ),
            fg(theme.accent).add_modifier(Modifier::BOLD),
        )],
        vec![
            Span::styled(
                format!(" {icon} "),
                fg(icon_color(&theme, weather_code_to_category(code))),
            ),
            Span::styled(
                format!(
                    "{} {} ",
                    temp_range(part, state.units),
                    weather_label_for_time(code, is_day)
                ),
                fg(theme.text),
            ),
        ],
        vec![Span::styled(
            format!(" {:.1}mm{chance} ", part.precip_sum_mm),
            fg(theme.info),
        )],
        vec![Span::styled(format!(" {wind} "), fg(theme.success))],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::sample_bundle;
    use chrono::{Duration, NaiveDate};

    #[test]
    fn cards_start_with_the_current_part_and_skip_what_is_over() {
        let mut bundle = sample_bundle();
        let start = NaiveDate::from_ymd_opt(2026, 6, 10)
            .and_then(|date| date.and_hms_opt(20, 0, 0))
            .expect("time");
        let hour = bundle.hourly[0].clone();
        bundle.hourly = (0..48)
            .map(|ahead| {
                let mut hour = hour.clone();
                hour.time = start + Duration::hours(ahead);
                hour
            })
            .collect();
        let parts = upcoming(&bundle);
        let order: Vec<_> = parts.iter().map(|part| part.daypart).collect();
        assert_eq!(
            order,
            [
                Daypart::Evening,
                Daypart::Night,
                Daypart::Morning,
                Daypart::Noon
            ]
        );
        assert_eq!(parts[0].sample_count, 4);
        assert_eq!(middle_hour(&bundle, &parts[0]), 2);
        assert_eq!(middle_hour(&bundle, &parts[1]), 7);
    }
}
