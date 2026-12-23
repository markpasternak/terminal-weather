//! What fills the terminal while there is no forecast, or no room for one.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use ratatui::{Frame, buffer::Buffer, layout::Rect};

use super::{
    landmark::vista::Vista,
    scene::{grade, reveal, scene_colors},
};
use crate::{
    app::state::{AppMode, AppState},
    domain::weather::weather_label_for_time,
    ui::{
        MIN_RENDER_HEIGHT, MIN_RENDER_WIDTH, motion_context,
        pixel::{Rgb, Stage, label::write_over},
        theme::ColorCapability,
    },
};

const TITLE: Rgb = Rgb::hex(0x00ff_f4dc);
const TEXT: Rgb = Rgb::hex(0x00e4_ebf7);
const QUIET: Rgb = Rgb::hex(0x00a6_b4cc);
const GLOW: Rgb = Rgb::hex(0x00ff_bf6e);

/// Longest line of text before it wraps.
const LINE: usize = 56;

/// Columns of the line that shimmers while the forecast loads.
const SHIMMER: u16 = 28;

/// Seconds until the sun has made most of its way up.
const SUNRISE_SECONDS: f32 = 2.4;

/// One row of text: its words, each in its own colour.
type Row = Vec<(String, Rgb)>;

/// Fills the terminal when there is no forecast yet. Returns false if there is
/// one, or if the terminal cannot show scenes.
pub fn render(frame: &mut Frame, area: Rect, state: &AppState) -> bool {
    let capability = scene_colors(state).filter(|_| state.weather.is_none());
    if let Some(capability) = capability {
        draw_waiting(frame, area, state, capability);
    }
    capability.is_some()
}

fn draw_waiting(frame: &mut Frame, area: Rect, state: &AppState, capability: ColorCapability) {
    let motion = motion_context(state, "landmark");
    let failed = state.mode == AppMode::Error;
    let vista = if failed {
        Vista::murk(motion)
    } else {
        let progress = if motion.animate {
            // In steps, so that not every frame repaints the whole terminal.
            let seconds = (motion.elapsed_seconds * 10.0).floor() / 10.0;
            1.0 - (-seconds / SUNRISE_SECONDS).exp()
        } else {
            0.8
        };
        Vista::daybreak(motion, progress)
    };
    paint(frame, area, state, &vista, capability);

    let message = if failed {
        error_rows(state)
    } else {
        loading_rows(state, motion.elapsed_seconds)
    };
    let buf = frame.buffer_mut();
    let top = area.y + (area.height / 3).saturating_sub(1);
    for (y, row) in (top..area.bottom()).zip(&message) {
        write_centered(buf, area, y, row, capability);
    }
    let keys: &[_] = if failed {
        &[
            ("R", "try now"),
            ("L", "cities"),
            ("S", "settings"),
            ("Q", "quit"),
        ]
    } else {
        &[("L", "cities"), ("S", "settings"), ("Q", "quit")]
    };
    write_centered(buf, area, area.bottom() - 1, &key_row(keys), capability);
}

/// The weather in a few words, for terminals that are too small for the panels.
/// Returns false if the terminal cannot show scenes.
pub fn render_tiny(frame: &mut Frame, area: Rect, state: &AppState) -> bool {
    let capability = scene_colors(state).filter(|_| !area.is_empty());
    if let Some(capability) = capability {
        draw_tiny(frame, area, state, capability);
    }
    capability.is_some()
}

fn draw_tiny(frame: &mut Frame, area: Rect, state: &AppState, capability: ColorCapability) {
    let motion = motion_context(state, "landmark");
    let vista = state.weather.as_ref().map_or_else(
        || Vista::daybreak(motion, 0.8),
        |bundle| Vista::from_bundle(bundle, motion, state.particles.strike()),
    );
    paint(frame, area, state, &vista, capability);

    let mut rows = Vec::new();
    if let Some(bundle) = &state.weather {
        let label = weather_label_for_time(bundle.current.weather_code, bundle.current.is_day);
        let temperature = format!("{}°", bundle.current_temp(state.units));
        rows.push(vec![(temperature, TITLE)]);
        rows.push(vec![(label.to_string(), TEXT)]);
        rows.push(vec![(bundle.location.name.clone(), QUIET)]);
    } else {
        rows.push(vec![("terminal weather".to_string(), TITLE)]);
    }
    let needed = format!("{MIN_RENDER_WIDTH}x{MIN_RENDER_HEIGHT} for more");
    rows.push(vec![(needed, QUIET)]);

    let spare = area.height.saturating_sub(rows.len() as u16);
    let buf = frame.buffer_mut();
    for (y, row) in (area.y + spare / 2..area.bottom()).zip(&rows) {
        write_centered(buf, area, y, row, capability);
    }
}

fn paint(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    vista: &Vista,
    capability: ColorCapability,
) {
    let size = Stage {
        margin: 0,
        columns: area.width,
        rows: area.height,
    };
    let mut canvas = state.vista_cache.paint(vista, size);
    grade(&mut canvas, state);
    let revealed = reveal(state);
    canvas.render(area, frame.buffer_mut(), capability, |_, _| revealed);
}

fn loading_rows(state: &AppState, seconds: f32) -> Vec<Row> {
    // A light runs along the line and starts again on the left.
    let light = (seconds * 0.55).fract() * 1.6 - 0.3;
    let shimmer = (0..SHIMMER).map(|column| {
        let away = f32::from(column) / f32::from(SHIMMER) - light;
        let glow = (-(away / 0.13).powi(2)).exp();
        (
            "━".to_string(),
            QUIET.mix(GLOW, glow).scale(0.62 + glow * 0.38),
        )
    });
    vec![
        vec![("terminal weather".to_string(), TITLE)],
        shimmer.collect(),
        vec![(state.loading_message.clone(), TEXT)],
    ]
}

fn error_rows(state: &AppState) -> Vec<Row> {
    let mut rows = vec![vec![("No weather right now".to_string(), TITLE)]];
    let reason = state.last_error.as_deref().unwrap_or("Unknown error");
    rows.extend(wrap(reason).into_iter().map(|line| vec![(line, TEXT)]));
    if let Some(seconds) = state.refresh_meta.retry_in_seconds() {
        rows.push(vec![(format!("Next try in {seconds}s"), QUIET)]);
    }
    rows
}

/// Breaks text between words.
fn wrap(text: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let Some(line) = lines.last_mut() else {
            break;
        };
        if line.is_empty() {
            line.push_str(word);
        } else if line.chars().count() + 1 + word.chars().count() <= LINE {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

fn key_row(keys: &[(&str, &str)]) -> Row {
    let words = keys.iter().enumerate().flat_map(|(index, (key, action))| {
        let gap = if index > 0 { "   " } else { "" };
        [
            (format!("{gap}{key} "), TITLE),
            ((*action).to_string(), QUIET),
        ]
    });
    words.collect()
}

fn write_centered(buf: &mut Buffer, area: Rect, y: u16, row: &Row, capability: ColorCapability) {
    let width: usize = row.iter().map(|(text, _)| text.chars().count()).sum();
    let mut x = area.x + area.width.saturating_sub(width as u16) / 2;
    for (text, color) in row {
        write_over(buf, area, (x, y), text, *color, capability);
        x += text.chars().count() as u16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sample_bundle, state_test_cli};
    use ratatui::{Terminal, backend::TestBackend};

    fn draw(
        (width, height): (u16, u16),
        state: &AppState,
        paint: fn(&mut Frame, Rect, &AppState, ColorCapability),
    ) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
        terminal
            .draw(|frame| paint(frame, frame.area(), state, ColorCapability::Xterm256))
            .expect("draw");
        let buf = terminal.backend().buffer();
        let row = |y| {
            (0..width)
                .map(move |x| buf[(x, y)].symbol())
                .collect::<String>()
        };
        (0..height).map(|y| row(y) + "\n").collect()
    }

    fn state() -> AppState {
        AppState::new(&state_test_cli())
    }

    #[test]
    fn loading_says_what_happens() {
        let mut state = state();
        state.loading_message = "Fetching weather...".to_string();
        let screen = draw((80, 24), &state, draw_waiting);
        assert!(screen.contains("terminal weather"));
        assert!(screen.contains("Fetching weather..."));
        assert!(screen.contains("Q quit"));
    }

    #[test]
    fn errors_name_the_reason_and_the_way_out() {
        let mut state = state();
        state.mode = AppMode::Error;
        state.last_error = Some("No results for 'Atlantis'".to_string());
        let screen = draw((60, 20), &state, draw_waiting);
        assert!(screen.contains("No results for 'Atlantis'"));
        assert!(screen.contains("R try now"));
    }

    #[test]
    fn every_tiny_size_shows_something() {
        let mut state = state();
        state.weather = Some(sample_bundle());
        for width in 1..=19 {
            for height in 1..=9 {
                assert!(!draw((width, height), &state, draw_tiny).trim().is_empty());
            }
        }
        let screen = draw((19, 9), &state, draw_tiny);
        assert!(screen.contains('°') && screen.contains("20x10"));
    }

    #[test]
    fn long_reasons_wrap_between_words() {
        let lines = wrap(&"storm ".repeat(40));
        assert!(lines.len() > 3);
        assert!(lines.iter().all(|line| line.chars().count() <= LINE));
        assert!(lines.iter().all(|line| line.ends_with("storm")));
        assert_eq!(wrap(""), [""]);
    }
}
