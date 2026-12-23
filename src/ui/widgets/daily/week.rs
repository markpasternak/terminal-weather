//! The week as one landscape, with the weather of every day over its own stretch
//! of land and the temperature running through all of them.

use chrono::Timelike;
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use super::summary::{render_week_summary, utils::short_weekday};
use crate::{
    app::state::AppState,
    domain::weather::{
        DailyForecast, ForecastBundle, Units, convert_temp, round_temp, round_wind_speed,
        weather_code_to_category, weather_label_for_time,
    },
    ui::{
        blocks::value_bounds,
        motion_context,
        pixel::{Rgb, canvas::Point, curve::Curve, label::write_over},
        theme::{ColorCapability, Theme, icon_color, temp_color},
        widgets::{
            landmark::{
                scene_name,
                vista::panorama::{self, Look},
            },
            scene::{grade, reveal, saturation},
        },
    },
};

const MIN_DAY_COLUMNS: u16 = 11;
/// The names and a scene of three rows.
const MIN_ROWS: u16 = 4;
const MAX_SCENE_ROWS: u16 = 13;
/// The coolest and the warmest hour of a usual day.
const COOLEST: f32 = 5.0;
const WARMEST: f32 = 15.0;

/// Where the days and their temperatures go in the scene.
struct Chart {
    day_columns: f32,
    low: f32,
    high: f32,
    rows: u16,
}

impl Chart {
    fn new(bundle: &ForecastBundle, area: Rect) -> Option<Self> {
        let extremes = bundle
            .daily
            .iter()
            .flat_map(|day| [day.temperature_min_c, day.temperature_max_c])
            .flatten();
        let (low, high) = value_bounds(extremes)?;
        Some(Self {
            day_columns: f32::from(area.width) / bundle.daily.len() as f32,
            low,
            high,
            rows: area.height,
        })
    }

    fn x(&self, day: usize, hour: f32) -> f32 {
        (day as f32 + hour / 24.0) * self.day_columns
    }

    /// Leaves a row for labels above the warmest and below the coolest point.
    fn y(&self, celsius: f32) -> f32 {
        let top = if self.rows > 4 { 3.0 } else { 2.2 };
        let bottom = (f32::from(self.rows) * 2.0 - 3.6).max(top + 1.2);
        let share = (celsius - self.low) / (self.high - self.low).max(1.0);
        bottom + (top - bottom) * share
    }

    fn celsius(&self, y: f32) -> f32 {
        let (top, bottom) = (self.y(self.high), self.y(self.low));
        self.low + (self.high - self.low) * (y - bottom) / (top - bottom).min(-f32::EPSILON)
    }

    fn curve(&self, days: &[DailyForecast]) -> Curve {
        // Midnight is on the way from the warmest to the coolest hour.
        let midnight = |index, day: Option<&DailyForecast>| {
            let day = day?;
            let (low, high) = (day.temperature_min_c?, day.temperature_max_c?);
            Some(Point {
                x: self.x(index, 0.0),
                y: self.y(low + (high - low) * 0.3),
            })
        };
        let points = days.iter().enumerate().flat_map(|(index, day)| {
            let at = |hour, celsius: Option<f32>| {
                celsius.map(|celsius| Point {
                    x: self.x(index, hour),
                    y: self.y(celsius),
                })
            };
            [
                at(COOLEST, day.temperature_min_c),
                at(WARMEST, day.temperature_max_c),
            ]
        });
        let start = midnight(0, days.first());
        let end = midnight(days.len(), days.last());
        Curve::new(
            start
                .into_iter()
                .chain(points.flatten())
                .chain(end)
                .collect(),
        )
    }
}

/// Whether the panel has room for the week as a scene, and data to draw it from.
pub(super) fn fits(area: Rect, bundle: &ForecastBundle) -> bool {
    let days = u16::try_from(bundle.daily.len()).unwrap_or(u16::MAX);
    days >= 2
        && area.width / days >= MIN_DAY_COLUMNS
        && area.height >= MIN_ROWS
        && Chart::new(bundle, area).is_some()
}

pub(super) fn render_week(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    bundle: &ForecastBundle,
    theme: Theme,
    capability: ColorCapability,
) {
    let detail_rows = match area.height {
        ..6 => 0,
        6..11 => 1,
        _ => 2,
    };
    let row = |y, height| Rect {
        y: area.y + y,
        height,
        ..area
    };
    let scene_rows = (area.height - 1 - detail_rows).min(MAX_SCENE_ROWS);
    let scene = row(1, scene_rows);
    if let Some(chart) = Chart::new(bundle, scene) {
        render_scene(frame, scene, state, bundle, &chart, (theme, capability));
    }
    render_names(frame, row(0, 1), bundle, theme);
    render_details(frame, row(1 + scene_rows, detail_rows), bundle, theme);
    let used = 1 + scene_rows + detail_rows;
    let rest = row(used, area.height - used);
    render_week_summary(frame, rest, bundle, state.units, theme);
}

fn render_scene(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    bundle: &ForecastBundle,
    chart: &Chart,
    (theme, capability): (Theme, ColorCapability),
) {
    let line = chart.curve(&bundle.daily);
    let look = Look {
        theme,
        capability,
        fetched_at: bundle.fetched_at,
        first: 0,
        revealed: reveal(state),
        saturation: saturation(state),
    };
    let week = panorama::week(bundle, motion_context(state, "week"));
    let buf = frame.buffer_mut();
    state.week_cache.draw(week, look, area, buf, |canvas| {
        grade(canvas, state);
        if !bundle.current.is_day {
            // Seven bright days would outshine a night scene above them.
            canvas.recolor(|color| color.scale(0.78));
        }
        line.draw(canvas, |y| temperature(&theme, chart.celsius(y)));
    });

    render_extremes(buf, area, bundle, chart, state.units, look);
    if let Some(now) = bundle.local_now() {
        let x = chart.x(0, now.hour() as f32 + now.minute() as f32 / 60.0);
        if let Some(y) = line.at(x) {
            let at = (area.x + x as u16, area.y + (y / 2.0) as u16);
            write_over(buf, area, at, "●", Rgb::WHITE, capability);
        }
    }
}

/// Labels the turning points of the temperature line.
fn render_extremes(
    buf: &mut Buffer,
    area: Rect,
    bundle: &ForecastBundle,
    chart: &Chart,
    units: Units,
    look: Look,
) {
    let mut label = |day, hour, celsius: Option<f32>, below: f32| {
        let Some(celsius) = celsius else { return };
        let text = format!("{}°", round_temp(convert_temp(celsius, units)));
        let middle = chart.x(day, hour) - text.chars().count() as f32 / 2.0;
        let row = (chart.y(celsius) / 2.0 + below).floor().max(0.0) as u16;
        let row = row.min(area.height - 1);
        let at = (area.x + middle.max(0.0) as u16, area.y + row);
        let bright = temperature(&look.theme, celsius).mix(Rgb::WHITE, 0.35);
        write_over(buf, area, at, &text, bright, look.capability);
    };
    for (index, day) in bundle.daily.iter().enumerate() {
        label(index, WARMEST, day.temperature_max_c, -1.0);
        label(index, COOLEST, day.temperature_min_c, 1.0);
    }
}

fn temperature(theme: &Theme, celsius: f32) -> Rgb {
    Rgb::from_color(temp_color(theme, celsius)).unwrap_or(Rgb::WHITE)
}

/// One line with a piece of text at the start of every day.
fn day_line(
    bundle: &ForecastBundle,
    width: u16,
    spans: impl Fn(usize, &DailyForecast, usize) -> Vec<Span<'static>>,
) -> Line<'static> {
    let days = bundle.daily.len();
    let start = |index: usize| index * usize::from(width) / days;
    let mut line = Line::default();
    for (index, day) in bundle.daily.iter().enumerate() {
        let room = start(index + 1) - start(index);
        let mut left = room;
        for span in spans(index, day, room - 1) {
            let text: String = span.content.chars().take(left.saturating_sub(1)).collect();
            left -= text.chars().count();
            line.push_span(Span::styled(text, span.style));
        }
        line.push_span(Span::raw(" ".repeat(left)));
    }
    line
}

fn render_names(frame: &mut Frame, area: Rect, bundle: &ForecastBundle, theme: Theme) {
    let line = day_line(bundle, area.width, |index, day, room| {
        let name = if index == 0 {
            "Today".to_string()
        } else {
            format!("{} {}", short_weekday(day.date), day.date.format("%-d"))
        };
        let code = day.weather_code.unwrap_or(3);
        let category = weather_code_to_category(code);
        let fits = |label: &&str| name.chars().count() + 1 + label.chars().count() <= room;
        let label = [
            weather_label_for_time(code, true),
            scene_name(category, true),
        ]
        .into_iter()
        .find(fits);
        let color = if index == 0 { theme.accent } else { theme.text };
        let mut spans = vec![Span::styled(
            format!("{name} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )];
        let label_style = Style::default().fg(icon_color(&theme, category));
        spans.extend(label.map(|label| Span::styled(label, label_style)));
        spans
    });
    frame.render_widget(Paragraph::new(line), area);
}

fn render_details(frame: &mut Frame, area: Rect, bundle: &ForecastBundle, theme: Theme) {
    let muted = Style::default().fg(theme.muted_text);
    let rain = day_line(bundle, area.width, |_, day, _| {
        let amount = day.precipitation_sum_mm.unwrap_or(0.0);
        if amount < 0.05 {
            return vec![Span::styled("Dry", muted)];
        }
        let chance = day
            .precipitation_probability_max
            .map_or_else(String::new, |chance| format!(" {chance:.0}%"));
        vec![
            Span::styled(format!("{amount:.1}mm"), Style::default().fg(theme.info)),
            Span::styled(chance, muted),
        ]
    });
    let wind = day_line(bundle, area.width, |_, day, _| {
        let gust = day.wind_gusts_10m_max.unwrap_or(0.0);
        let gust_color = if gust >= 50.0 {
            theme.warning
        } else {
            theme.text
        };
        let uv = day
            .uv_index_max
            .map_or_else(String::new, |uv| format!(" UV {uv:.0}"));
        vec![
            Span::styled(
                format!("{}m/s", round_wind_speed(gust)),
                Style::default().fg(gust_color),
            ),
            Span::styled(uv, muted),
        ]
    });
    frame.render_widget(Paragraph::new(vec![rain, wind]), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        test_support::{sample_bundle, state_test_cli},
        ui::theme::resolved_theme,
    };
    use chrono::Days;
    use ratatui::{Terminal, backend::TestBackend};

    fn week() -> ForecastBundle {
        let mut bundle = sample_bundle();
        let first = bundle.daily[0].clone();
        bundle.daily = (0..7u8)
            .map(|index| {
                let mut day = first.clone();
                day.date = first.date + Days::new(u64::from(index));
                day.weather_code = Some([0, 3, 61, 71, 95, 45, 2][usize::from(index)]);
                day.temperature_min_c = Some(f32::from(index) - 6.0);
                day.temperature_max_c = Some(f32::from(index) * 2.0 + 5.0);
                day.precipitation_sum_mm = Some(f32::from(index % 3));
                day
            })
            .collect();
        bundle
    }

    fn draw(bundle: &ForecastBundle, height: u16) -> Vec<String> {
        let state = AppState::new(&state_test_cli());
        let theme = resolved_theme(&state);
        let mut terminal = Terminal::new(TestBackend::new(128, height)).expect("terminal");
        terminal
            .draw(|frame| {
                let colors = ColorCapability::TrueColor;
                render_week(frame, frame.area(), &state, bundle, theme, colors);
            })
            .expect("draw");
        let buf = terminal.backend().buffer();
        let row = |y| (0..128).map(|x| buf[(x, y)].symbol()).collect();
        (0..height).map(row).collect()
    }

    #[test]
    fn small_panels_keep_the_table() {
        let week = week();
        assert!(fits(Rect::new(0, 0, 78, 4), &week));
        assert!(!fits(Rect::new(0, 0, 70, 12), &week));
        assert!(!fits(Rect::new(0, 0, 128, 3), &week));
    }

    #[test]
    fn every_day_has_a_name_extremes_and_details() {
        let rows = draw(&week(), 12);
        assert!(rows[0].starts_with("Today Clear sky"), "{}", rows[0]);
        assert!(rows[0].contains("Overcast") && rows[0].contains("Rain"));
        let scene = rows[1..10].concat();
        for label in ["-6°", "5°", "0°", "17°", "●"] {
            assert!(scene.contains(label), "{label}");
        }
        assert!(rows[10].starts_with("Dry") && rows[10].contains("2.0mm"));
        assert!(rows[11].contains("m/s"));
    }

    #[test]
    fn short_panels_drop_details_before_the_scene() {
        let week = week();
        let tiny = draw(&week, 4);
        assert!(tiny[0].starts_with("Today"));
        assert!(tiny[1..].concat().contains("17°"));
        assert!(!tiny.concat().contains("m/s"));
        assert!(draw(&week, 6)[5].contains("2.0mm"));
    }

    #[test]
    fn days_without_temperatures_do_not_break_the_line() {
        let mut week = week();
        week.daily[2].temperature_max_c = None;
        week.daily[6].temperature_min_c = None;
        let area = Rect::new(0, 0, 128, 12);
        assert!(fits(area, &week));
        assert!(draw(&week, 12)[1..10].concat().contains("17°"));
        for day in &mut week.daily {
            (day.temperature_min_c, day.temperature_max_c) = (None, None);
        }
        assert!(!fits(area, &week));
    }

    #[test]
    fn chart_reads_back_the_temperature_it_draws() {
        let area = Rect::new(0, 0, 128, 9);
        let chart = Chart::new(&week(), area).expect("temperatures");
        for celsius in [-6.0, 0.0, 17.0] {
            assert!((chart.celsius(chart.y(celsius)) - celsius).abs() < 0.01);
        }
        assert!(chart.y(17.0) >= 2.0 && chart.y(-6.0) <= 16.0);
    }
}
