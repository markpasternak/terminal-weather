use ratatui::{Frame, buffer::Buffer, layout::Rect};

use crate::{
    app::state::AppState,
    cli::{HeroVisualArg, ThemeArg},
    domain::weather::weather_code_to_category,
    ui::{
        animation::{SceneTransitionState, TransitionKind},
        motion_context,
        pixel::{Rgb, Stage, noise::smoothstep},
        theme::ColorCapability,
        widgets::landmark::{
            atmos::atmos_context_line,
            scene_name,
            vista::{self, Vista},
        },
    },
};

const CAPTION: Rgb = Rgb::hex(0x00ee_f2fa);
const CAPTION_SHADE: Rgb = Rgb::hex(0x000a_0f1c);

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
    if state.settings.theme == ThemeArg::Mono {
        canvas.recolor(|color| color.saturate(0.0));
    }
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

/// How much of the scene shows. It fades in when the place or the visual
/// changes, but not when only the data is refreshed.
fn reveal(state: &AppState) -> f32 {
    state
        .active_transition
        .filter(|transition| {
            !matches!(
                transition.kind,
                TransitionKind::FreshnessPulse | TransitionKind::FetchReveal
            )
        })
        .map_or(1.0, SceneTransitionState::eased_progress)
}

/// Writes text at the right edge of a row, on a darkened strip of the scene.
fn caption(buf: &mut Buffer, area: Rect, y: u16, text: &str, capability: ColorCapability) {
    let room = usize::from(area.width.saturating_sub(4));
    let text: String = text.chars().take(room).collect();
    let padded = format!(" {text} ");
    let width = u16::try_from(padded.chars().count()).unwrap_or(area.width);
    let left = area.right().saturating_sub(width);
    for (x, symbol) in (left..area.right()).zip(padded.chars()) {
        let Some(cell) = buf.cell_mut((x, y)) else {
            continue;
        };
        let behind = Rgb::from_color(cell.bg).unwrap_or_default();
        // Only blocks are part of the picture. A star or a drop just goes.
        let is_block = cell
            .symbol()
            .starts_with(|symbol| ('▀'..='▟').contains(&symbol));
        let scene = Rgb::from_color(cell.fg)
            .filter(|_| is_block)
            .map_or(behind, |fg| behind.mix(fg, 0.5));
        // Bright skies need more shade under the text than a night does.
        let shade = scene.mix(CAPTION_SHADE, 0.18 + scene.luma() / 255.0 * 0.55);
        cell.set_char(symbol)
            .set_fg(CAPTION.to_color(capability))
            .set_bg(shade.to_color(capability));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        test_support::sample_bundle,
        ui::animation::{MotionMode, SceneTransitionState},
    };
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

    #[test]
    fn captions_stay_readable_on_a_bright_scene() {
        let area = Rect::new(0, 0, 24, 1);
        let mut buf = Buffer::empty(area);
        for x in 0..24 {
            buf[(x, 0)].set_bg(Color::White);
        }
        caption(&mut buf, area, 0, "Clear sky", ColorCapability::TrueColor);
        let row: String = (0..24).map(|x| buf[(x, 0)].symbol()).collect();
        assert!(row.ends_with(" Clear sky "));
        let bg = Rgb::from_color(buf[(22, 0)].bg).expect("background");
        assert!(bg.luma() < 120.0, "{bg:?}");
    }

    #[test]
    fn only_new_scenes_fade_in() {
        let mut state = state();
        assert!((reveal(&state) - 1.0).abs() < f32::EPSILON);
        state.active_transition = SceneTransitionState::city_switch(MotionMode::Cinematic);
        assert!(reveal(&state) < 0.1);
        state.active_transition = SceneTransitionState::fetch_reveal(MotionMode::Cinematic);
        assert!((reveal(&state) - 1.0).abs() < f32::EPSILON);
    }
}
