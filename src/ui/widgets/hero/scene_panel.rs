//! The picture that fills the hero panel: a landscape, a painting, instruments in
//! front of the landscape, or one day of sun and moon.

use ratatui::{Frame, buffer::Buffer, layout::Rect};

use super::dials::{self, Label};
use crate::{
    app::state::AppState,
    cli::HeroVisualArg,
    domain::weather::ForecastBundle,
    ui::{
        motion_context,
        pixel::{PixelCanvas, Rgb, Stage, label::write_over, noise::smoothstep},
        theme::{ColorCapability, Theme},
        widgets::{
            landmark::vista::{
                self, Vista,
                dome::{Dome, Mark},
                gallery,
            },
            scene::{grade, reveal},
        },
    },
};

/// How much further clouds and waves are for each hour of a trip through the
/// forecast.
const SECONDS_PER_HOUR: f32 = 14.0;

const CAPTION: Rgb = Rgb::hex(0x00ee_f2fa);
const QUIET: Rgb = Rgb::hex(0x00a9_b6cc);
const SUN: Rgb = Rgb::hex(0x00ff_d892);
const MOON: Rgb = Rgb::hex(0x00cf_dcff);

/// Rows that a panel needs before captions may cover part of the scene.
const CAPTION_ROWS: u16 = 8;

/// How much of the scene shows behind the text. More looks better and reads
/// worse.
const BEHIND_TEXT: f32 = 0.20;

/// Whether the terminal and the panel allow a picture.
pub(super) fn fits(area: Rect, state: &AppState, capability: ColorCapability) -> bool {
    state.weather.is_some() && capability != ColorCapability::Basic16 && vista::fits(area)
}

/// Draws the picture across the whole panel. The first `text_columns` hold the
/// weather text, so the scene is only a hint there, and everything of interest
/// stays to the right of them.
pub(super) fn render(
    frame: &mut Frame,
    area: Rect,
    text_columns: u16,
    state: &AppState,
    (theme, capability): (Theme, ColorCapability),
) {
    let Some(bundle) = &state.weather else {
        return;
    };
    let has_picture = text_columns < area.width;
    let margin = if has_picture { text_columns } else { 0 };
    let scene = Stage {
        margin,
        columns: area.width - margin,
        rows: area.height,
    };
    let (mut canvas, labels) = if has_picture {
        picture(bundle, state, scene, &theme)
    } else {
        (landscape(bundle, state, scene), Vec::new())
    };
    grade(&mut canvas, state);
    let revealed = reveal(state);
    canvas.render(area, frame.buffer_mut(), capability, |column, _| {
        revealed * scrim(column, text_columns)
    });

    let area = Rect {
        x: area.x + margin,
        width: scene.columns,
        ..area
    };
    for label in labels {
        write_label(frame.buffer_mut(), area, &label, capability);
    }
}

/// The chosen visual and its labels.
pub(in crate::ui::widgets) fn picture(
    bundle: &ForecastBundle,
    state: &AppState,
    scene: Stage,
    theme: &Theme,
) -> (PixelCanvas, Vec<Label>) {
    let seconds = motion_context(state, "landmark").elapsed_seconds;
    match state.settings.hero_visual {
        HeroVisualArg::GaugeCluster if dials::fit(scene.columns, scene.rows) => {
            let mut canvas = landscape(bundle, state, scene);
            let readings = (bundle, state.units, theme);
            let labels = dials::paint(&mut canvas, readings, seconds, reveal(state));
            (canvas, labels)
        }
        HeroVisualArg::SkyObservatory => Dome::new(bundle, seconds).map_or_else(
            || (landscape(bundle, state, scene), Vec::new()),
            |dome| {
                (
                    state.dome_cache.paint(&dome, scene),
                    dome_labels(&dome, scene),
                )
            },
        ),
        HeroVisualArg::Gallery if gallery::fits(scene) => {
            let motion = motion_context(state, "landmark");
            let vista = Vista::from_bundle(bundle, motion, state.particles.strike());
            let painting = state.gallery_cache.paint(bundle, &vista, scene);
            painting.map_or_else(
                || (landscape(bundle, state, scene), next_view_label(scene)),
                |(canvas, credit)| {
                    let mut labels = next_view_label(scene);
                    labels.push(caption(scene, scene.rows - 1, credit, QUIET));
                    (canvas, labels)
                },
            )
        }
        _ => (landscape(bundle, state, scene), next_view_label(scene)),
    }
}

fn landscape(bundle: &ForecastBundle, state: &AppState, scene: Stage) -> PixelCanvas {
    let mut motion = motion_context(state, "landmark");
    // Clouds race by while the hours do.
    motion.elapsed_seconds += state.full_screen.hours_ahead() * SECONDS_PER_HOUR;
    let vista = Vista::from_bundle(bundle, motion, state.particles.strike());
    state.vista_cache.paint(&vista, scene)
}

/// Share of the scene that shows at a column: faint behind the text, then a soft
/// edge, then all of it.
#[allow(clippy::cast_precision_loss)]
fn scrim(column: usize, text_columns: u16) -> f32 {
    let edge = f32::from(text_columns);
    let clear = smoothstep(edge - 9.0, edge + 7.0, column as f32);
    BEHIND_TEXT + (1.0 - BEHIND_TEXT) * clear
}

/// The weather itself stands in the text next to the scene.
fn next_view_label(scene: Stage) -> Vec<Label> {
    if scene.rows < CAPTION_ROWS {
        return Vec::new();
    }
    vec![caption(scene, 0, "H next view", QUIET)]
}

/// Times of sunrise, noon and sunset where they happen, and the hours below.
fn dome_labels(dome: &Dome, scene: Stage) -> Vec<Label> {
    let mut labels = hour_labels(scene);
    if scene.rows >= CAPTION_ROWS {
        labels.extend(dome_captions(dome, scene));
    }
    let place = |mark: Mark, rows_up: f32, text: String| Label {
        x: mark.at.x,
        y: row(mark.at.y / 2.0 - rows_up),
        text,
        color: SUN,
    };
    let (noon, height) = dome.noon(scene);
    if height > 0.0 {
        let text = format!("{} · {height:.0}°", clock(noon.hour));
        labels.push(place(noon, 1.8, text));
    }
    let turns = dome.crossings(scene).into_iter().zip(["↑", "↓"]);
    labels.extend(turns.filter_map(|(mark, arrow)| {
        let mark = mark?;
        Some(place(mark, -1.0, format!("{arrow} {}", clock(mark.hour))))
    }));
    labels
}

fn dome_captions(dome: &Dome, scene: Stage) -> impl Iterator<Item = Label> {
    let phase = if dome.moon_grows() {
        "growing"
    } else {
        "waning"
    };
    let moon = format!("Moon {:.0}%, {phase}", dome.moonlight() * 100.0);
    let title = "Sun and moon · H next view".to_string();
    let is_late = dome.is_late();
    [(0, title, CAPTION), (1, moon, MOON)]
        .into_iter()
        .map(move |(y, text, color)| {
            let label = caption(scene, y, &text, color);
            // Out of the way of what stands in the sky now.
            let x = if is_late {
                half_width(&label.text)
            } else {
                label.x
            };
            Label { x, ..label }
        })
}

/// Hours of the day along the bottom row.
fn hour_labels(scene: Stage) -> Vec<Label> {
    let step: u16 = if scene.columns >= 56 { 3 } else { 6 };
    (0..24 / step)
        .map(|index| {
            let hour = index * step;
            Label {
                x: f32::from(hour) / 24.0 * f32::from(scene.columns) + 2.0,
                y: scene.rows - 1,
                text: format!("{hour:02}"),
                color: QUIET,
            }
        })
        .collect()
}

fn clock(hour: f32) -> String {
    let minutes = row(hour * 60.0);
    format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn row(value: f32) -> u16 {
    value.round().max(0.0) as u16
}

/// Text at the right edge of a row.
fn caption(scene: Stage, y: u16, text: &str, color: Rgb) -> Label {
    let room = usize::from(scene.columns.saturating_sub(4));
    let text: String = format!(" {} ", text.chars().take(room).collect::<String>());
    Label {
        x: f32::from(scene.columns) - half_width(&text),
        y,
        text,
        color,
    }
}

#[allow(clippy::cast_precision_loss)]
fn half_width(text: &str) -> f32 {
    text.chars().count() as f32 / 2.0
}

/// Writes a label around its middle, but never past the edges of the picture.
pub(in crate::ui::widgets) fn write_label(
    buf: &mut Buffer,
    area: Rect,
    label: &Label,
    capability: ColorCapability,
) {
    let width = half_width(&label.text) * 2.0;
    let last = (f32::from(area.width) - width).max(0.0);
    let left = area.x + row((label.x - width / 2.0).clamp(0.0, last));
    let place = (left, area.y + label.y);
    write_over(buf, area, place, &label.text, label.color, capability);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::sample_bundle;
    use crate::ui::theme::resolved_theme;
    use ratatui::{Terminal, backend::TestBackend, style::Color};

    const PANEL: Rect = Rect::new(0, 0, 90, 12);

    fn draw(state: &AppState, text_columns: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(90, 12)).expect("terminal");
        terminal
            .draw(|frame| {
                let black = ratatui::style::Style::default().bg(Color::Rgb(0, 0, 0));
                frame.buffer_mut().set_style(PANEL, black);
                render(
                    frame,
                    PANEL,
                    text_columns,
                    state,
                    (resolved_theme(state), ColorCapability::TrueColor),
                );
            })
            .expect("draw");
        terminal.backend().buffer().clone()
    }

    fn line(buf: &Buffer, y: u16) -> String {
        (0..PANEL.width).map(|x| buf[(x, y)].symbol()).collect()
    }

    fn state() -> AppState {
        let mut state = AppState::new(&crate::test_support::state_test_cli());
        state.weather = Some(sample_bundle());
        state
    }

    fn text(buf: &Buffer) -> String {
        (0..PANEL.height).map(|y| line(buf, y) + "\n").collect()
    }

    #[test]
    fn plain_terminals_get_no_picture() {
        let state = state();
        assert!(fits(PANEL, &state, ColorCapability::Xterm256));
        assert!(!fits(PANEL, &state, ColorCapability::Basic16));
    }

    #[test]
    fn instruments_show_their_readings() {
        let mut state = state();
        state.settings.hero_visual = HeroVisualArg::GaugeCluster;
        let picture = text(&draw(&state, 40));
        assert!(
            picture.contains("Temp") && picture.contains("Wind"),
            "{picture}"
        );
    }

    #[test]
    fn the_sky_of_a_day_has_its_times() {
        let mut state = state();
        state.settings.hero_visual = HeroVisualArg::SkyObservatory;
        if let Some(bundle) = &mut state.weather {
            let day = &mut bundle.daily[0];
            day.date = bundle.hourly[0].time.date();
            day.sunrise = day.date.and_hms_opt(7, 0, 0);
            day.sunset = day.date.and_hms_opt(17, 0, 0);
        }
        let picture = text(&draw(&state, 20));
        for expected in ["12:00 ·", "↑ 0", "↓ 1", "Moon", "18"] {
            assert!(picture.contains(expected), "{expected} in\n{picture}");
        }
    }

    #[test]
    fn paintings_name_their_painter() {
        let mut state = state();
        state.settings.hero_visual = HeroVisualArg::Gallery;
        let painting = draw(&state, 30);
        assert!(line(&painting, 0).trim_end().ends_with("H next view"));
        assert!(line(&painting, PANEL.height - 1).contains(", 1"));

        // Too little room for a painting: the landscape, without a name.
        let landscape = draw(&state, 60);
        assert!(!line(&landscape, PANEL.height - 1).contains(", 1"));
    }

    #[test]
    fn scene_is_faint_behind_the_text() {
        let buf = draw(&state(), 50);
        let luma = |x| Rgb::from_color(buf[(x, 2)].bg).map_or(0.0, Rgb::luma);
        assert!(luma(5) < luma(75) * 0.5, "{} {}", luma(5), luma(75));
        assert!(line(&buf, 0).trim_end().ends_with("H next view"));
    }

    #[test]
    fn panels_without_a_picture_have_no_captions() {
        assert!(!line(&draw(&state(), PANEL.width), 0).contains("H next view"));
    }
}
