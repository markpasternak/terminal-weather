//! The coming hours as one sky: dawn, day, dusk and stars, each with its own
//! weather, under the temperature line.

use std::ops::Range;

use chrono::Timelike;
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use super::parts;
use crate::{
    app::state::AppState,
    domain::weather::{
        ForecastBundle, HourlyForecast, WeatherCategory, convert_temp, round_temp,
        round_wind_speed, weather_code_to_category, weather_icon, weather_label_for_time,
    },
    ui::{
        blocks::value_bounds,
        motion_context,
        pixel::{PixelCanvas, Rgb, canvas::Point, curve::Curve, label::write_over},
        theme::{ColorCapability, Theme, icon_color, temp_color},
        widgets::{
            landmark::vista::panorama::{self, Look},
            scene::{grade, reveal, saturation},
        },
    },
};

const MIN_WIDTH: u16 = 60;
/// The hour in words, a scene of four rows and the time axis.
const MIN_HEIGHT: u16 = 6;
const COLUMNS_PER_HOUR: u16 = 5;
/// How much of the sky shows behind the table.
const BEHIND_TABLE: f32 = 0.5;
const SNOW: Rgb = Rgb::hex(0x00ee_f4ff);

/// The hours on screen and where they go in the scene.
struct Hours<'a> {
    forecast: &'a [HourlyForecast],
    first: usize,
    /// Index of the hour that the reader has moved to.
    chosen: usize,
    columns: f32,
    rows: f32,
    low: f32,
    high: f32,
}

impl<'a> Hours<'a> {
    fn new(state: &AppState, bundle: &'a ForecastBundle, scene: Rect) -> Option<Self> {
        let first = first_shown(state, bundle, scene.width);
        let hours = shown(state, bundle, scene.width);
        let count = hours.len();
        let (low, high) = value_bounds(hours.iter().filter_map(|hour| hour.temperature_2m_c))?;
        Some(Self {
            forecast: hours,
            first,
            chosen: state.hourly_cursor.saturating_sub(first).min(count - 1),
            columns: f32::from(scene.width) / count as f32,
            rows: f32::from(scene.height) * 2.0,
            low,
            high,
        })
    }

    fn middle(&self, index: usize) -> f32 {
        (index as f32 + 0.5) * self.columns
    }

    /// Leaves a row for labels at the top, and room for rain at the bottom.
    fn y(&self, celsius: f32) -> f32 {
        let (top, bottom) = (3.0, (self.rows * 0.66).max(4.5));
        let share = (celsius - self.low) / (self.high - self.low).max(1.0);
        bottom + (top - bottom) * share
    }

    fn celsius(&self, y: f32) -> f32 {
        let (top, bottom) = (self.y(self.high), self.y(self.low));
        self.low + (self.high - self.low) * (y - bottom) / (top - bottom).min(-f32::EPSILON)
    }

    fn curve(&self) -> Curve {
        let point = |x, hour: &HourlyForecast| {
            let y = self.y(hour.temperature_2m_c?);
            Some(Point { x, y })
        };
        let known = self.forecast.iter().enumerate();
        let points = known.filter_map(|(index, hour)| point(self.middle(index), hour));
        // The first and the last hour go on to the edges.
        let end = self.columns * self.forecast.len() as f32;
        let start = self.forecast.first().and_then(|hour| point(0.0, hour));
        let end = self.forecast.last().and_then(|hour| point(end, hour));
        Curve::new(start.into_iter().chain(points).chain(end).collect())
    }

    /// Indexes of the hours to label: the chosen one first, then round hours.
    fn labelled(&self, width: f32) -> impl Iterator<Item = usize> {
        let step = [1, 2, 3, 6]
            .into_iter()
            .find(|step| *step as f32 * self.columns >= width)
            .unwrap_or(12);
        let round = self.forecast.iter().enumerate();
        let round = round.filter(move |(_, hour)| hour.time.hour().is_multiple_of(step));
        std::iter::once(self.chosen).chain(round.map(|(index, _)| index))
    }
}

/// The hours that fit in a width, from where the reader has scrolled to.
pub(super) fn shown<'a>(
    state: &AppState,
    bundle: &'a ForecastBundle,
    width: u16,
) -> &'a [HourlyForecast] {
    let first = first_shown(state, bundle, width);
    &bundle.hourly[first..first + count_shown(bundle, width)]
}

fn first_shown(state: &AppState, bundle: &ForecastBundle, width: u16) -> usize {
    let last = bundle.hourly.len() - count_shown(bundle, width);
    state.hourly_offset.min(last)
}

fn count_shown(bundle: &ForecastBundle, width: u16) -> usize {
    let room = usize::from(width / COLUMNS_PER_HOUR).clamp(12, 48);
    room.min(bundle.hourly.len())
}

pub(super) fn fits(area: Rect, bundle: &ForecastBundle) -> bool {
    area.width >= MIN_WIDTH
        && area.height >= MIN_HEIGHT
        && bundle
            .hourly
            .iter()
            .any(|hour| hour.temperature_2m_c.is_some())
}

/// Which rows of the panel hold what.
struct Rows {
    words: u16,
    scene: u16,
    wind: u16,
    cards: u16,
}

impl Rows {
    /// Shares out a height. The time axis always gets a row of its own.
    fn new(height: u16, with_cards: bool) -> Self {
        let cards = match height {
            _ if !with_cards => 0,
            ..10 => 3,
            _ => 4,
        };
        let height = height - cards;
        let words = u16::from(height >= MIN_HEIGHT);
        let wind = u16::from(height >= 9);
        Self {
            words,
            scene: height - words - wind - 1,
            wind,
            cards,
        }
    }
}

/// Draws the coming hours, and cards for the next parts of the day if wanted.
pub(super) fn render(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    bundle: &ForecastBundle,
    (theme, capability): (Theme, ColorCapability),
    with_cards: bool,
) {
    let rows = Rows::new(area.height, with_cards);
    let mut top = area.y;
    let mut next = |height| {
        let row = Rect {
            y: top,
            height,
            ..area
        };
        top += height;
        row
    };
    let words = next(rows.words);
    let scene = next(rows.scene);
    let Some(hours) = Hours::new(state, bundle, scene) else {
        return;
    };
    let look = Look {
        theme,
        capability,
        fetched_at: bundle.fetched_at,
        first: hours.first,
        revealed: reveal(state),
        saturation: saturation(state),
    };
    render_words(frame, words, state, &hours, theme);
    render_scene(frame, scene, state, bundle, &hours, look);
    render_axis(frame, next(1), &hours, theme);
    if rows.wind > 0 {
        render_wind(frame, next(rows.wind), &hours, theme);
    }
    if rows.cards > 0 {
        parts::render(frame, next(rows.cards), state, bundle, theme, capability);
    }
}

/// Draws the sky of some hours behind a table that starts at `area.x`.
pub(super) fn render_behind(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    bundle: &ForecastBundle,
    hours: Range<usize>,
    (theme, capability): (Theme, ColorCapability),
) {
    let look = Look {
        theme,
        capability,
        fetched_at: bundle.fetched_at,
        first: hours.start,
        revealed: reveal(state) * BEHIND_TABLE,
        saturation: saturation(state),
    };
    let sky = panorama::hours(
        bundle,
        hours.start,
        hours.len(),
        motion_context(state, "hours"),
    );
    let buf = frame.buffer_mut();
    state.hours_cache.draw(sky, look, area, buf, |canvas| {
        grade(canvas, state);
        canvas.clear_glyphs(|_| true);
    });
}

fn render_scene(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    bundle: &ForecastBundle,
    hours: &Hours,
    look: Look,
) {
    let motion = motion_context(state, "hours");
    let sky = panorama::hours(bundle, hours.first, hours.forecast.len(), motion);
    let curve = hours.curve();
    let color = |celsius| temperature(&look.theme, celsius);
    let buf = frame.buffer_mut();
    state.hours_cache.draw(sky, look, area, buf, |canvas| {
        grade(canvas, state);
        draw_precipitation(canvas, hours, look.theme);
        curve.draw(canvas, |y| color(hours.celsius(y)));
    });

    let chosen = area.x + hours.middle(hours.chosen) as u16;
    // The present needs less of a pointer than an hour the reader looks up.
    let glow = if hours.first + hours.chosen == 0 {
        0.2
    } else {
        0.42
    };
    light_up(buf, area, chosen, glow, look.capability);
    let mut taken = Taken::default();
    for index in hours.labelled(7.0) {
        let Some(celsius) = hours.forecast[index].temperature_2m_c else {
            continue;
        };
        let text = format!("{}°", round_temp(convert_temp(celsius, state.units)));
        let width = text.chars().count();
        let left = (hours.middle(index) - width as f32 / 2.0).round().max(0.0) as usize;
        if taken.claim(left, width) {
            let above = (hours.y(celsius) / 2.0 - 1.0).floor().max(0.0);
            let at = (area.x + left as u16, area.y + above as u16);
            let bright = color(celsius).mix(Rgb::WHITE, 0.35);
            write_over(buf, area, at, &text, bright, look.capability);
        }
    }
    if let Some(y) = curve.at(hours.middle(hours.chosen)) {
        let at = (chosen, area.y + (y / 2.0) as u16);
        write_over(buf, area, at, "●", Rgb::WHITE, look.capability);
    }
}

/// Bars of rain and snow that stand on the ground.
fn draw_precipitation(canvas: &mut PixelCanvas, hours: &Hours, theme: Theme) {
    const FULL_MM: f32 = 8.0;
    let rain = Rgb::from_color(theme.info).unwrap_or(Rgb::WHITE);
    let (rows, columns) = (hours.rows, hours.columns);
    canvas.shade(|at, scene| {
        let hour = at.x / columns;
        let Some(forecast) = hours.forecast.get(hour as usize) else {
            return scene;
        };
        let amount = forecast.precipitation_mm.unwrap_or(0.0);
        if amount < 0.05 || hour.fract() * columns > columns - 1.0 {
            return scene;
        }
        // The root keeps drizzle visible next to a downpour.
        let height = ((amount / FULL_MM).sqrt().min(1.0) * rows * 0.45).max(1.0);
        let depth = at.y - (rows - height);
        if depth < 0.0 {
            return scene;
        }
        let color = if snows(forecast) { SNOW } else { rain };
        let edge = if depth < 1.0 { 0.35 } else { 0.0 };
        scene.mix(color.mix(Rgb::WHITE, edge), 0.78)
    });
}

/// A bright line through the scene at the chosen hour.
fn light_up(buf: &mut Buffer, area: Rect, x: u16, glow: f32, capability: ColorCapability) {
    for y in area.y..area.bottom() {
        let Some(cell) = buf.cell_mut((x, y)) else {
            continue;
        };
        for color in [&mut cell.fg, &mut cell.bg] {
            if let Some(scene) = Rgb::from_color(*color) {
                *color = scene.mix(Rgb::WHITE, glow).to_color(capability);
            }
        }
    }
}

/// The chosen hour in words.
fn render_words(frame: &mut Frame, area: Rect, state: &AppState, hours: &Hours, theme: Theme) {
    let hour = &hours.forecast[hours.chosen];
    let code = hour.weather_code.unwrap_or(3);
    let is_day = hour.is_day.unwrap_or(true);
    let when = if hours.first + hours.chosen == 0 {
        "Now".to_string()
    } else {
        hour.time.format("%a %H:%M").to_string()
    };
    let strong = |color| Style::default().fg(color).add_modifier(Modifier::BOLD);
    let icon = weather_icon(code, state.settings.icon_mode, is_day);
    let label = weather_label_for_time(code, is_day);
    let sky_color = icon_color(&theme, weather_code_to_category(code));
    let mut line = Line::from(vec![
        Span::styled(format!("{when}  "), strong(theme.accent)),
        Span::styled(format!("{icon} {label}"), Style::default().fg(sky_color)),
    ]);
    if let Some(celsius) = hour.temperature_2m_c {
        let text = format!("  {}°", round_temp(convert_temp(celsius, state.units)));
        line.push_span(Span::styled(text, strong(temp_color(&theme, celsius))));
    }
    for (name, value, color) in facts(hour, theme) {
        let muted = Style::default().fg(theme.muted_text);
        line.push_span(Span::styled(format!("  {name} "), muted));
        line.push_span(Span::styled(value, Style::default().fg(color)));
    }
    frame.render_widget(Paragraph::new(line), area);
}

fn snows(hour: &HourlyForecast) -> bool {
    hour.weather_code.map(weather_code_to_category) == Some(WeatherCategory::Snow)
}

/// Names, values and colours of what the forecast knows about an hour.
fn facts(
    hour: &HourlyForecast,
    theme: Theme,
) -> impl Iterator<Item = (&'static str, String, Color)> {
    let percent = |value: f32| format!("{value:.0}%");
    let rain = hour.precipitation_mm.map(|amount| {
        let chance = hour.precipitation_probability;
        let chance = chance.map_or_else(String::new, |chance| format!(" {chance:.0}%"));
        format!("{amount:.1}mm{chance}")
    });
    let known = [
        (if snows(hour) { "Snow" } else { "Rain" }, rain, theme.info),
        ("Wind", wind_words(hour), theme.success),
        ("Cloud", hour.cloud_cover.map(percent), theme.text),
        (
            "Humidity",
            hour.relative_humidity_2m.map(percent),
            theme.text,
        ),
    ];
    let known = known.into_iter();
    known.filter_map(|(name, value, color)| Some((name, value?, color)))
}

fn wind_words(hour: &HourlyForecast) -> Option<String> {
    let wind = round_wind_speed(hour.wind_speed_10m?);
    Some(match hour.wind_gusts_10m {
        Some(gust) => format!("{wind}/{} m/s", round_wind_speed(gust)),
        None => format!("{wind} m/s"),
    })
}

fn render_axis(frame: &mut Frame, area: Rect, hours: &Hours, theme: Theme) {
    let label = |index: usize| {
        let time = hours.forecast[index].time;
        let chosen = index == hours.chosen;
        let style = Style::default().fg(if chosen {
            theme.accent
        } else {
            theme.muted_text
        });
        if hours.first + index == 0 {
            ("Now".to_string(), style.add_modifier(Modifier::BOLD))
        } else if time.hour() == 0 && !chosen {
            let day = Style::default().fg(theme.text);
            (
                time.format("%a %-d").to_string(),
                day.add_modifier(Modifier::BOLD),
            )
        } else {
            let weight = if chosen {
                Modifier::BOLD
            } else {
                Modifier::empty()
            };
            (time.format("%H:%M").to_string(), style.add_modifier(weight))
        }
    };
    write_under(frame, area, hours, label);
}

fn render_wind(frame: &mut Frame, area: Rect, hours: &Hours, theme: Theme) {
    write_under(frame, area, hours, |index| {
        let hour = &hours.forecast[index];
        let gust = hour.wind_gusts_10m.unwrap_or(0.0);
        let color = if gust >= 50.0 {
            theme.warning
        } else {
            theme.success
        };
        let wind = hour.wind_speed_10m.map_or_else(String::new, |wind| {
            format!("{} m/s", round_wind_speed(wind))
        });
        (wind, Style::default().fg(color))
    });
}

/// Writes labels centred under their hours, as many as fit.
fn write_under(
    frame: &mut Frame,
    area: Rect,
    hours: &Hours,
    label: impl Fn(usize) -> (String, Style),
) {
    let mut taken = Taken::default();
    for index in hours.labelled(8.0) {
        let (text, style) = label(index);
        let width = text.chars().count();
        let last = usize::from(area.width).saturating_sub(width);
        let left = (hours.middle(index) - width as f32 / 2.0).round().max(0.0) as usize;
        let left = left.min(last);
        if taken.claim(left, width) {
            let at = Rect {
                x: area.x + left as u16,
                width: width as u16,
                ..area
            };
            frame.render_widget(Paragraph::new(text).style(style), at);
        }
    }
}

/// Stretches of a row that already have text.
#[derive(Default)]
struct Taken(Vec<(usize, usize)>);

impl Taken {
    /// Claims a stretch if it stays clear of the others.
    fn claim(&mut self, left: usize, width: usize) -> bool {
        let right = left + width;
        let free = self.0.iter().all(|(from, to)| right < *from || left > *to);
        if free {
            self.0.push((left, right));
        }
        free
    }
}

fn temperature(theme: &Theme, celsius: f32) -> Rgb {
    Rgb::from_color(temp_color(theme, celsius)).unwrap_or(Rgb::WHITE)
}

#[cfg(test)]
mod tests;
