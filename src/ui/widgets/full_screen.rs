//! The scene on the whole terminal, with a clock and the weather that fade out.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use chrono::{Datelike, Duration, NaiveDateTime, Timelike};
use ratatui::{Frame, buffer::Buffer, layout::Rect};

use super::{
    hero::{dials::Label, landmark_panel::render_landmark, scene_panel},
    numerals,
    scene::{grade, reveal, scene_colors},
};
use crate::{
    app::state::AppState,
    cli::HeroVisualArg,
    domain::weather::{
        ForecastBundle, convert_temp, round_temp, round_wind_speed, weather_label_for_time,
    },
    ui::{
        pixel::{
            PixelCanvas, Rgb, Stage,
            canvas::Point,
            label::{Ink, write_faded},
            noise::hash,
        },
        theme::{ColorCapability, Theme, resolved_theme, temp_color},
    },
};

const TITLE: Rgb = Rgb::hex(0x00ff_ffff);
const TEXT: Rgb = Rgb::hex(0x00e2_e9f5);
const QUIET: Rgb = Rgb::hex(0x00b4_c0d6);
const TRACK: Rgb = Rgb::hex(0x006e_7c96);
const MARKER: Rgb = Rgb::hex(0x00ff_d892);

/// Columns between the edge and the text.
const INSET: u16 = 3;

/// The smallest terminal with large numerals.
const ROOMY: (u16, u16) = (56, 16);

/// Whether nothing of the panels is left to see.
#[must_use]
pub fn hides_panels(state: &AppState) -> bool {
    state.full_screen.opened() >= 1.0 && state.weather.is_some()
}

/// Fills the terminal with the scene. While it opens or closes, the panels that
/// were drawn before stay around it.
pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let opened = state.full_screen.opened();
    let Some(bundle) = state.weather_on_screen().filter(|_| opened > 0.0) else {
        return;
    };
    let panels = (opened < 1.0).then(|| frame.buffer_mut().clone());
    match scene_colors(state) {
        Some(capability) => {
            draw_scene(frame.buffer_mut(), area, (&bundle, state), capability);
        }
        None => draw_characters(frame, area, &bundle, state),
    }
    if let Some(panels) = panels {
        close_in(frame.buffer_mut(), area, &panels, opened);
    }
}

fn draw_characters(frame: &mut Frame, area: Rect, bundle: &ForecastBundle, state: &AppState) {
    let theme = resolved_theme(state);
    let filled = ratatui::style::Style::default()
        .fg(theme.text)
        .bg(theme.surface);
    frame.render_widget(ratatui::widgets::Clear, area);
    frame.buffer_mut().set_style(area, filled);
    let scene = Rect {
        height: area.height.saturating_sub(1),
        ..area
    };
    render_landmark(frame, scene, state, bundle, theme);
    let line = format!(" {}   Esc back", status_line(bundle, state));
    let last = Rect::new(area.x, area.bottom() - 1, area.width, 1);
    frame.render_widget(ratatui::text::Line::raw(line), last);
}

fn draw_scene(
    buf: &mut Buffer,
    area: Rect,
    (bundle, state): (&ForecastBundle, &AppState),
    capability: ColorCapability,
) {
    let theme = resolved_theme(state);
    let size = Stage {
        margin: 0,
        columns: area.width,
        rows: area.height,
    };
    let (mut canvas, labels) = scene_panel::picture(bundle, state, size, &theme);
    grade(&mut canvas, state);

    let is_landscape = matches!(
        state.settings.hero_visual,
        HeroVisualArg::AtmosCanvas | HeroVisualArg::Gallery
    );
    let opacity = state.full_screen.text_opacity();
    if is_landscape && is_roomy(area) {
        paint_numerals(&mut canvas, bundle, state, (&theme, opacity));
    }
    let revealed = reveal(state);
    canvas.render(area, buf, capability, |_, _| revealed);

    for label in labels.iter().filter(|_| !is_landscape) {
        scene_panel::write_label(buf, area, label, capability);
    }
    let mut pen = Pen {
        buf,
        area,
        opacity,
        capability,
    };
    if is_landscape {
        write_on_landscape(&mut pen, bundle, state);
        write_credit(&mut pen, &labels, state);
    } else {
        // Instruments and the path of the sun have labels in the first rows.
        pen.write_centered(area.height - 3, &status_line(bundle, state), TEXT);
    }
    if state.full_screen.is_travelling() {
        draw_timeline(&mut pen, state);
    }
}

fn is_roomy(area: Rect) -> bool {
    area.width >= ROOMY.0 && area.height >= ROOMY.1
}

fn write_on_landscape(pen: &mut Pen, bundle: &ForecastBundle, state: &AppState) {
    if is_roomy(pen.area) {
        write_beside_numerals(pen, bundle, state);
    } else {
        pen.write_centered(0, &status_line(bundle, state), TEXT);
    }
    if !state.full_screen.is_travelling() {
        let keys = "Z back   ← → travel in time   Space play   H next view   M sound";
        pen.write_centered(pen.area.height - 1, keys, QUIET);
    }
}

/// Whose painting it is, in the corner that nothing else needs.
fn write_credit(pen: &mut Pen, labels: &[Label], state: &AppState) {
    let last = pen.area.height - 1;
    let credit = labels.iter().find(|label| label.y == last);
    if let (Some(credit), false) = (credit, state.full_screen.is_travelling()) {
        pen.write_right(INSET, last - 2, credit.text.trim(), QUIET);
    }
}

/// Writes on the scene, as clearly as everything else there.
struct Pen<'a> {
    buf: &'a mut Buffer,
    area: Rect,
    opacity: f32,
    capability: ColorCapability,
}

impl Pen<'_> {
    fn write(&mut self, column: u16, row: u16, text: &str, color: Rgb) {
        let ink = Ink {
            color,
            opacity: self.opacity,
        };
        let at = (self.area.x + column, self.area.y + row);
        write_faded(self.buf, self.area, at, text, ink, self.capability);
    }

    /// Writes a text that ends `inset` columns before the right edge.
    fn write_right(&mut self, inset: u16, row: u16, text: &str, color: Rgb) {
        let width = text.chars().count() as u16 + inset;
        self.write(self.area.width.saturating_sub(width), row, text, color);
    }

    fn write_centered(&mut self, row: u16, text: &str, color: Rgb) {
        let width = text.chars().count() as u16;
        self.write(self.area.width.saturating_sub(width) / 2, row, text, color);
    }
}

/// The temperature on the left and the clock on the right.
fn paint_numerals(
    canvas: &mut PixelCanvas,
    bundle: &ForecastBundle,
    state: &AppState,
    (theme, opacity): (&Theme, f32),
) {
    let left = f32::from(INSET);
    let color = Rgb::from_color(temp_color(theme, bundle.current.temperature_2m_c));
    let color = color.map_or(TITLE, |color| color.mix(TITLE, 0.35));
    let temperature = format!("{}°", bundle.current_temp(state.units));
    let at = Point { x: left, y: 2.0 };
    numerals::paint(canvas, at, &temperature, (color, opacity));

    let clock = clock(bundle, state).format("%H:%M").to_string();
    let x = canvas.width() - left - f32::from(numerals::columns(&clock));
    numerals::paint(canvas, Point { x, y: 2.0 }, &clock, (TITLE, opacity));
}

fn write_beside_numerals(pen: &mut Pen, bundle: &ForecastBundle, state: &AppState) {
    let current = &bundle.current;
    let below = numerals::ROWS as u16 + 1;
    let label = weather_label_for_time(current.weather_code, current.is_day);
    pen.write(INSET, below, label, TITLE);
    let feels = round_temp(convert_temp(current.apparent_temperature_c, state.units));
    let wind = round_wind_speed(current.wind_speed_10m);
    let details = format!("Feels {feels}° · Wind {wind} m/s");
    pen.write(INSET, below + 1, &details, TEXT);

    let date = clock(bundle, state).format("%A %-d %B").to_string();
    pen.write_right(INSET, below, &date, TITLE);
    pen.write_right(INSET, below + 1, &bundle.location.name, TEXT);
}

/// Everything in one line, for small terminals and for pictures with labels.
fn status_line(bundle: &ForecastBundle, state: &AppState) -> String {
    let current = &bundle.current;
    format!(
        "{} · {} · {}° {}",
        clock(bundle, state).format("%a %H:%M"),
        bundle.location.name,
        bundle.current_temp(state.units),
        weather_label_for_time(current.weather_code, current.is_day),
    )
}

/// The time at the place that the scene shows.
fn clock(bundle: &ForecastBundle, state: &AppState) -> NaiveDateTime {
    let time = bundle.local_now().unwrap_or_default();
    if state.full_screen.is_travelling() {
        return time;
    }
    // The forecast may be some minutes old, the clock must not be.
    time + (chrono::Utc::now() - bundle.fetched_at).max(Duration::zero())
}

/// A line from now to the end of the forecast, with the midnights and the hour on
/// screen.
fn draw_timeline(pen: &mut Pen, state: &AppState) {
    let (Some(bundle), true) = (&state.weather, pen.area.height > 6) else {
        return;
    };
    let last = bundle.hours_ahead().max(1.0);
    let Some(start) = bundle.local_now() else {
        return;
    };
    let width = pen.area.width.saturating_sub(INSET * 2);
    let column = |hours: f32| INSET + (hours / last * f32::from(width.saturating_sub(1))) as u16;
    let row = pen.area.height - 3;
    let now = column(state.full_screen.hours_ahead());
    let track = "━".repeat(usize::from(width));
    pen.write(INSET, row, &track, TRACK);
    let done = "━".repeat(usize::from(now - INSET));
    pen.write(INSET, row, &done, MARKER);

    pen.write(INSET, row + 1, "Now", QUIET);
    let first_midnight = 24.0 - start.hour() as f32 - start.minute() as f32 / 60.0;
    for day in 0..14_u8 {
        let hours = first_midnight + f32::from(day) * 24.0;
        let at = column(hours.min(last));
        if hours >= last || at + 4 > INSET + width {
            break;
        }
        let date = start.date() + chrono::Days::new(u64::from(day) + 1);
        pen.write(at, row, "┿", QUIET);
        if at > INSET + 4 {
            pen.write(at, row + 1, &date.weekday().to_string(), QUIET);
        }
    }
    pen.write(now, row, "●", MARKER);

    let play = if state.full_screen.is_playing() {
        "stop"
    } else {
        "play"
    };
    let keys = format!("Esc back to now   ← → one hour   Space {play}");
    pen.write_centered(row + 2, &keys, QUIET);
}

/// Puts the panels back outside a circle that grows from the picture in the hero
/// panel. Its edge dissolves into cells.
fn close_in(buf: &mut Buffer, area: Rect, panels: &Buffer, opened: f32) {
    const EDGE: f32 = 9.0;
    let center = (f32::from(area.width) * 0.72, f32::from(area.height) * 0.22);
    // Rows are twice as tall as columns are wide.
    let corner = center.0.hypot((f32::from(area.height) - center.1) * 2.0);
    let radius = opened * (corner + EDGE) - EDGE;
    for position in area.positions() {
        let across = f32::from(position.x - area.x) - center.0;
        let down = (f32::from(position.y - area.y) - center.1) * 2.0;
        let grain = hash(i32::from(position.x), i32::from(position.y), 5) * EDGE;
        if across.hypot(down) <= radius + grain {
            continue;
        }
        if let (Some(cell), Some(panel)) = (buf.cell_mut(position), panels.cell(position)) {
            cell.clone_from(panel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sample_bundle, sample_hourly, state_test_cli};
    use chrono::TimeDelta;
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    use ratatui::{Terminal, backend::TestBackend};

    const WIDE: (u16, u16) = (100, 30);

    /// Full screen with ten hours of forecast, one degree warmer each.
    fn state() -> AppState {
        let mut cli = state_test_cli();
        cli.full_screen = true;
        let mut state = AppState::new(&cli);
        let mut bundle = sample_bundle();
        bundle.hourly = (0..12_u8)
            .map(|hour| crate::domain::weather::HourlyForecast {
                time: sample_hourly().time + TimeDelta::hours(i64::from(hour)),
                temperature_2m_c: Some(7.0 + f32::from(hour)),
                ..sample_hourly()
            })
            .collect();
        state.weather = Some(bundle);
        state
    }

    async fn press(state: &mut AppState, code: KeyCode) {
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        let key = Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        state
            .handle_input(key, &tx, &state_test_cli())
            .await
            .expect("key");
        assert!(rx.try_recv().is_err(), "{code:?} must not quit");
        state.handle_tick_frame();
    }

    fn draw(size: (u16, u16), state: &AppState, capability: Option<ColorCapability>) -> String {
        let mut terminal = Terminal::new(TestBackend::new(size.0, size.1)).expect("terminal");
        let bundle = state.weather_on_screen().expect("weather");
        terminal
            .draw(|frame| match capability {
                Some(capability) => {
                    let area = frame.area();
                    draw_scene(frame.buffer_mut(), area, (&bundle, state), capability);
                }
                None => draw_characters(frame, frame.area(), &bundle, state),
            })
            .expect("draw");
        let buf = terminal.backend().buffer();
        let row = |y| (0..size.0).map(move |x| buf[(x, y)].symbol()).collect();
        (0..size.1).map(row).collect::<Vec<String>>().join("\n")
    }

    #[test]
    fn paintings_name_their_painter() {
        let mut state = state();
        let is_named = |state: &AppState| {
            let screen = draw(WIDE, state, Some(ColorCapability::TrueColor));
            assert!(screen.contains("Z back"), "{screen}");
            screen.lines().nth(27).is_some_and(|it| it.contains(", 1"))
        };
        assert!(!is_named(&state));
        state.settings.hero_visual = crate::cli::HeroVisualArg::Gallery;
        assert!(is_named(&state));
    }

    #[test]
    fn it_tells_the_weather_and_the_keys() {
        let screen = draw(WIDE, &state(), Some(ColorCapability::TrueColor));
        for text in ["Overcast", "Feels 5°", "Stockholm", "Z back", "Space play"] {
            assert!(screen.contains(text), "{text}: {screen}");
        }
    }

    #[test]
    fn small_and_plain_terminals_get_one_line() {
        let small = draw((40, 12), &state(), Some(ColorCapability::Xterm256));
        assert!(small.contains("Stockholm · 7° Overcast"), "{small}");
        let plain = draw(WIDE, &state(), None);
        assert!(plain.contains("Stockholm · 7° Overcast"), "{plain}");
    }

    #[tokio::test]
    async fn plain_scenes_follow_the_trip_too() {
        let mut state = state();
        let bundle = state.weather.as_mut().expect("weather");
        let hour = bundle.hourly[0].clone();
        bundle.hourly = (0..24)
            .map(|index| {
                let mut later = hour.clone();
                later.time += Duration::hours(index);
                later.weather_code = Some(if index < 6 { 3 } else { 71 });
                later
            })
            .collect();
        assert!(!draw(WIDE, &state, None).contains("Snow"));
        press(&mut state, KeyCode::End).await;
        assert!(draw(WIDE, &state, None).contains("Snow"));
    }

    #[test]
    fn every_size_and_visual_works() {
        let mut state = state();
        for visual in [
            HeroVisualArg::AtmosCanvas,
            HeroVisualArg::Gallery,
            HeroVisualArg::GaugeCluster,
            HeroVisualArg::SkyObservatory,
        ] {
            state.settings.hero_visual = visual;
            for size in [(20, 10), (56, 16), (31, 40), (200, 12)] {
                let screen = draw(size, &state, Some(ColorCapability::TrueColor));
                assert!(!screen.trim().is_empty(), "{visual:?} {size:?}");
            }
        }
    }

    #[tokio::test]
    async fn arrows_travel_and_escape_comes_back() {
        let mut state = state();
        press(&mut state, KeyCode::Right).await;
        press(&mut state, KeyCode::Right).await;
        assert!((state.full_screen.hours_ahead() - 2.0).abs() < 0.01);
        assert_eq!(state.hourly_cursor, 0, "the panels stay where they are");
        let screen = draw(WIDE, &state, Some(ColorCapability::TrueColor));
        assert!(screen.contains("Now") && screen.contains('●'), "{screen}");
        assert!(screen.contains("back to now"));

        press(&mut state, KeyCode::Esc).await;
        assert!(state.full_screen.is_open() && !state.full_screen.is_travelling());
        press(&mut state, KeyCode::Esc).await;
        assert!(!state.full_screen.is_open());
        press(&mut state, KeyCode::Char('z')).await;
        assert!(state.full_screen.is_open());
    }

    #[test]
    fn the_scene_grows_over_the_panels() {
        let area = Rect::new(0, 0, 60, 20);
        let mut panels = Buffer::empty(area);
        for cell in &mut panels.content {
            cell.set_char('p');
        }
        let left = [0.0, 0.3, 0.6, 1.0].map(|opened| {
            let mut buf = Buffer::empty(area);
            close_in(&mut buf, area, &panels, opened);
            buf.content
                .iter()
                .filter(|cell| cell.symbol() == "p")
                .count()
        });
        assert_eq!((left[0], left[3]), (1200, 0));
        assert!(left[0] > left[1] && left[1] > left[2] && left[2] > left[3]);
    }

    #[test]
    fn without_weather_the_panels_stay() {
        let mut state = state();
        assert!(hides_panels(&state));
        state.weather = None;
        assert!(!hides_panels(&state));
    }
}
