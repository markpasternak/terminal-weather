//! What fills the terminal while there is no forecast, or no room for one.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
};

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
        theme::{ColorCapability, Theme, resolved_theme},
    },
};

const QUIET: Rgb = Rgb::hex(0x00a6_b4cc);
const GLOW: Rgb = Rgb::hex(0x00ff_bf6e);

/// Longest line of text before it wraps.
const LINE: usize = 56;

/// Columns of the line that shimmers while the forecast loads.
const SHIMMER: u16 = 28;

/// Seconds until the sun has made most of its way up.
const SUNRISE_SECONDS: f32 = 2.4;

/// What a piece of text is for.
#[derive(Debug, Clone, Copy)]
enum Tone {
    Title,
    Text,
    Quiet,
    /// Part of the shimmering line, from 0 for dim to 1 for bright.
    Shimmer(f32),
}

impl Tone {
    fn over_scene(self) -> Rgb {
        match self {
            Self::Title => Rgb::hex(0x00ff_f4dc),
            Self::Text => Rgb::hex(0x00e4_ebf7),
            Self::Quiet => QUIET,
            Self::Shimmer(glow) => QUIET.mix(GLOW, glow).scale(0.62 + glow * 0.38),
        }
    }

    fn in_theme(self, theme: Theme) -> Color {
        match self {
            Self::Title => theme.accent,
            Self::Text => theme.text,
            Self::Shimmer(glow) if glow > 0.4 => theme.accent,
            Self::Quiet | Self::Shimmer(_) => theme.muted_text,
        }
    }
}

/// What the text stands on: a scene, or the bare terminal if it has 16 colours.
#[derive(Clone, Copy)]
enum Ground {
    Scene(ColorCapability),
    Plain(Theme),
}

/// One row of text: its words, each with its tone.
type Row = Vec<(String, Tone)>;

/// Fills the terminal while there is no forecast.
pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    draw_waiting(frame, area, state, scene_colors(state));
}

/// Shows the weather in a few words, for terminals that are too small for the
/// panels.
pub fn render_tiny(frame: &mut Frame, area: Rect, state: &AppState) {
    draw_tiny(frame, area, state, scene_colors(state));
}

fn draw_waiting(frame: &mut Frame, area: Rect, state: &AppState, colors: Option<ColorCapability>) {
    let motion = motion_context(state, "landmark");
    let failed = state.mode == AppMode::Error;
    let ground = lay_ground(frame, area, state, colors, || {
        if failed {
            return Vista::murk(motion);
        }
        let progress = if motion.animate {
            // In steps, so that not every frame repaints the whole terminal.
            let seconds = (motion.elapsed_seconds * 10.0).floor() / 10.0;
            1.0 - (-seconds / SUNRISE_SECONDS).exp()
        } else {
            0.8
        };
        Vista::daybreak(motion, progress)
    });

    let message = if failed {
        error_rows(state)
    } else {
        loading_rows(state, motion.elapsed_seconds)
    };
    let buf = frame.buffer_mut();
    let top = area.y + (area.height / 3).saturating_sub(1);
    for (y, row) in (top..area.bottom()).zip(&message) {
        write_centered(buf, area, y, row, ground);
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
    write_centered(buf, area, area.bottom() - 1, &key_row(keys), ground);
}

fn draw_tiny(frame: &mut Frame, area: Rect, state: &AppState, colors: Option<ColorCapability>) {
    let motion = motion_context(state, "landmark");
    let ground = lay_ground(frame, area, state, colors, || {
        state.weather.as_ref().map_or_else(
            || Vista::daybreak(motion, 0.8),
            |bundle| Vista::from_bundle(bundle, motion, state.particles.strike()),
        )
    });

    let mut rows = Vec::new();
    if let Some(bundle) = &state.weather {
        let label = weather_label_for_time(bundle.current.weather_code, bundle.current.is_day);
        let temperature = format!("{}°", bundle.current_temp(state.units));
        rows.push(vec![(temperature, Tone::Title)]);
        rows.push(vec![(label.to_string(), Tone::Text)]);
        rows.push(vec![(bundle.location.name.clone(), Tone::Quiet)]);
    } else {
        rows.push(vec![("terminal weather".to_string(), Tone::Title)]);
    }
    let needed = format!("{MIN_RENDER_WIDTH}x{MIN_RENDER_HEIGHT} for more");
    rows.push(vec![(needed, Tone::Quiet)]);

    let spare = area.height.saturating_sub(rows.len() as u16);
    let buf = frame.buffer_mut();
    for (y, row) in (area.y + spare / 2..area.bottom()).zip(&rows) {
        write_centered(buf, area, y, row, ground);
    }
}

/// Paints the scene, or fills the area where the terminal cannot show one.
fn lay_ground(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    colors: Option<ColorCapability>,
    vista: impl FnOnce() -> Vista,
) -> Ground {
    let Some(capability) = colors else {
        let theme = resolved_theme(state);
        let plain = Style::default().fg(theme.text).bg(theme.surface);
        frame.buffer_mut().set_style(area, plain);
        return Ground::Plain(theme);
    };
    if !area.is_empty() {
        paint(frame, area, state, &vista(), capability);
    }
    Ground::Scene(capability)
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
        ("━".to_string(), Tone::Shimmer(glow))
    });
    vec![
        vec![("terminal weather".to_string(), Tone::Title)],
        shimmer.collect(),
        vec![(state.loading_message.clone(), Tone::Text)],
    ]
}

fn error_rows(state: &AppState) -> Vec<Row> {
    let mut rows = vec![vec![("No weather right now".to_string(), Tone::Title)]];
    let reason = state.last_error.as_deref().unwrap_or("Unknown error");
    rows.extend(
        wrap(reason)
            .into_iter()
            .map(|line| vec![(line, Tone::Text)]),
    );
    if let Some(seconds) = state.refresh_meta.retry_in_seconds() {
        rows.push(vec![(format!("Next try in {seconds}s"), Tone::Quiet)]);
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
            (format!("{gap}{key} "), Tone::Title),
            ((*action).to_string(), Tone::Quiet),
        ]
    });
    words.collect()
}

fn write_centered(buf: &mut Buffer, area: Rect, y: u16, row: &Row, ground: Ground) {
    let width: usize = row.iter().map(|(text, _)| text.chars().count()).sum();
    let mut x = area.x + area.width.saturating_sub(width as u16) / 2;
    for (text, tone) in row {
        match ground {
            Ground::Scene(capability) => {
                write_over(buf, area, (x, y), text, tone.over_scene(), capability);
            }
            Ground::Plain(theme) => {
                let style = Style::default().fg(tone.in_theme(theme));
                let room = usize::from(area.right().saturating_sub(x));
                buf.set_stringn(x, y, text, room, style.add_modifier(Modifier::BOLD));
            }
        }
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
        paint: fn(&mut Frame, Rect, &AppState, Option<ColorCapability>),
        colors: Option<ColorCapability>,
    ) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
        terminal
            .draw(|frame| paint(frame, frame.area(), state, colors))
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

    /// With scenes, and on 16 colours.
    const TERMINALS: [Option<ColorCapability>; 2] = [Some(ColorCapability::Xterm256), None];

    #[test]
    fn loading_says_what_happens() {
        let mut state = state();
        state.loading_message = "Fetching weather...".to_string();
        for colors in TERMINALS {
            let screen = draw((80, 24), &state, draw_waiting, colors);
            assert!(screen.contains("terminal weather"));
            assert!(screen.contains("Fetching weather..."));
            assert!(screen.contains("Q quit"));
        }
    }

    #[test]
    fn errors_name_the_reason_and_the_way_out() {
        let mut state = state();
        state.mode = AppMode::Error;
        state.last_error = Some("No results for 'Atlantis'".to_string());
        for colors in TERMINALS {
            let screen = draw((60, 20), &state, draw_waiting, colors);
            assert!(screen.contains("No results for 'Atlantis'"));
            assert!(screen.contains("R try now"));
        }
    }

    #[test]
    fn every_tiny_size_shows_something() {
        let mut state = state();
        state.weather = Some(sample_bundle());
        for colors in TERMINALS {
            for (width, height) in (1..=19).flat_map(|width| (1..=9).map(move |h| (width, h))) {
                let screen = draw((width, height), &state, draw_tiny, colors);
                assert!(!screen.trim().is_empty(), "{width}x{height}");
            }
            let screen = draw((19, 9), &state, draw_tiny, colors);
            assert!(screen.contains('°') && screen.contains("20x10"));
        }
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
