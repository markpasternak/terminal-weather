use ratatui::{Frame, buffer::Buffer, layout::Rect};

use crate::{
    app::state::AppState,
    cli::HeroVisualArg,
    domain::weather::weather_code_to_category,
    ui::{
        motion_context,
        pixel::{Rgb, Stage, label::write_over, noise::smoothstep},
        theme::ColorCapability,
        widgets::{
            landmark::{
                atmos::atmos_context_line,
                scene_name,
                vista::{self, Vista},
            },
            scene::{grade, reveal},
        },
    },
};

const CAPTION: Rgb = Rgb::hex(0x00ee_f2fa);

/// Rows that a panel needs before captions may cover part of the scene.
const CAPTION_ROWS: u16 = 8;

/// How much of the scene shows behind the text. More looks better and reads
/// worse.
const BEHIND_TEXT: f32 = 0.20;

/// Whether the settings, the terminal and the panel allow the landscape.
pub(super) fn fits(area: Rect, state: &AppState, capability: ColorCapability) -> bool {
    state.weather.is_some()
        && state.settings.hero_visual == HeroVisualArg::AtmosCanvas
        && capability != ColorCapability::Basic16
        && vista::fits(area)
}

/// Draws the Atmos canvas as a lit landscape across the whole panel. The first
/// `text_columns` hold the weather text, so the scene is only a hint there, and
/// the sun, the cabin and the captions stay to the right of them.
pub(super) fn render(
    frame: &mut Frame,
    area: Rect,
    text_columns: u16,
    state: &AppState,
    capability: ColorCapability,
) {
    let Some(bundle) = &state.weather else {
        return;
    };
    let motion = motion_context(state, "landmark");
    let vista = Vista::from_bundle(bundle, motion, state.particles.strike());
    let has_picture = text_columns < area.width;
    let margin = if has_picture { text_columns } else { 0 };
    let scene = Stage {
        margin,
        columns: area.width - margin,
        rows: area.height,
    };
    let mut canvas = state.vista_cache.paint(&vista, scene);
    grade(&mut canvas, state);
    let revealed = reveal(state);
    canvas.render(area, frame.buffer_mut(), capability, |column, _| {
        revealed * scrim(column, text_columns)
    });

    if has_picture && area.height >= CAPTION_ROWS {
        let picture = Rect {
            x: area.x + margin,
            width: scene.columns,
            ..area
        };
        let category = weather_code_to_category(bundle.current.weather_code);
        let title = format!("{} · V view", scene_name(category, bundle.current.is_day));
        let summary = atmos_context_line(bundle, state.units, category);
        let buf = frame.buffer_mut();
        caption(buf, picture, area.y, &title, capability);
        caption(buf, picture, area.bottom() - 1, &summary, capability);
    }
}

/// Share of the scene that shows at a column: faint behind the text, then a soft
/// edge, then all of it.
#[allow(clippy::cast_precision_loss)]
fn scrim(column: usize, text_columns: u16) -> f32 {
    let edge = f32::from(text_columns);
    let clear = smoothstep(edge - 9.0, edge + 7.0, column as f32);
    BEHIND_TEXT + (1.0 - BEHIND_TEXT) * clear
}

/// Writes text at the right edge of a row.
fn caption(buf: &mut Buffer, area: Rect, y: u16, text: &str, capability: ColorCapability) {
    let room = usize::from(area.width.saturating_sub(4));
    let text: String = text.chars().take(room).collect();
    let padded = format!(" {text} ");
    let width = u16::try_from(padded.chars().count()).unwrap_or(area.width);
    let left = area.right().saturating_sub(width);
    write_over(buf, area, (left, y), &padded, CAPTION, capability);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::sample_bundle;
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
                    ColorCapability::TrueColor,
                );
            })
            .expect("draw");
        terminal.backend().buffer().clone()
    }

    fn row(buf: &Buffer, y: u16) -> String {
        (0..PANEL.width).map(|x| buf[(x, y)].symbol()).collect()
    }

    fn state() -> AppState {
        let mut state = AppState::new(&crate::test_support::state_test_cli());
        state.weather = Some(sample_bundle());
        state
    }

    #[test]
    fn leaves_plain_terminals_and_other_visuals_alone() {
        let mut state = state();
        assert!(fits(PANEL, &state, ColorCapability::Xterm256));
        assert!(!fits(PANEL, &state, ColorCapability::Basic16));

        state.settings.hero_visual = HeroVisualArg::GaugeCluster;
        assert!(!fits(PANEL, &state, ColorCapability::TrueColor));
    }

    #[test]
    fn scene_is_faint_behind_the_text() {
        let buf = draw(&state(), 50);
        let luma = |x| Rgb::from_color(buf[(x, 2)].bg).map_or(0.0, Rgb::luma);
        assert!(luma(5) < luma(75) * 0.5, "{} {}", luma(5), luma(75));
        assert!(row(&buf, 0).trim_end().ends_with("V view"));
    }

    #[test]
    fn panels_without_a_picture_have_no_captions() {
        assert!(!row(&draw(&state(), PANEL.width), 0).contains("V view"));
    }
}
