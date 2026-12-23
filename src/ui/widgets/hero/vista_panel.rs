use ratatui::{Frame, buffer::Buffer, layout::Rect};

use crate::{
    app::state::AppState,
    cli::{HeroVisualArg, ThemeArg},
    domain::weather::weather_code_to_category,
    ui::{
        animation::{SceneTransitionState, TransitionKind},
        motion_context,
        pixel::Rgb,
        theme::{ColorCapability, detect_color_capability},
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

/// Draws the Atmos canvas as a lit landscape across the whole column. Returns
/// `false` when the terminal, the panel or the settings call for another visual.
pub(super) fn render(frame: &mut Frame, area: Rect, state: &AppState) -> bool {
    let capability = detect_color_capability(state.color_mode);
    let Some(bundle) = &state.weather else {
        return false;
    };
    if state.settings.hero_visual != HeroVisualArg::AtmosCanvas
        || capability == ColorCapability::Basic16
        || !vista::fits(area)
    {
        return false;
    }

    let motion = motion_context(state, "landmark");
    let scene = Vista::from_bundle(bundle, motion, state.particles.strike());
    let mut canvas = state.vista_cache.paint(&scene, area.width, area.height);
    if state.settings.theme == ThemeArg::Mono {
        canvas.recolor(|color| color.saturate(0.0));
    }
    vista::render(frame, area, &canvas, capability, reveal(state));

    if area.height >= CAPTION_ROWS {
        let category = weather_code_to_category(bundle.current.weather_code);
        let title = format!("{} · V view", scene_name(category, bundle.current.is_day));
        let summary = atmos_context_line(bundle, state.units, category);
        let buf = frame.buffer_mut();
        caption(buf, area, area.y, &title, capability);
        caption(buf, area, area.bottom() - 1, &summary, capability);
    }
    true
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
        let fg = Rgb::from_color(cell.fg).unwrap_or_default();
        let behind = Rgb::from_color(cell.bg).unwrap_or_default();
        let scene = behind.mix(fg, 0.5);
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
        cli::ColorArg,
        test_support::sample_bundle,
        ui::animation::{MotionMode, SceneTransitionState},
    };
    use ratatui::{Terminal, backend::TestBackend};

    fn draw(state: &AppState) -> (bool, Buffer) {
        let mut terminal = Terminal::new(TestBackend::new(60, 12)).expect("terminal");
        let mut drawn = false;
        terminal
            .draw(|frame| drawn = render(frame, frame.area(), state))
            .expect("draw");
        (drawn, terminal.backend().buffer().clone())
    }

    fn state() -> AppState {
        let mut state = AppState::new(&crate::test_support::state_test_cli());
        state.weather = Some(sample_bundle());
        state
    }

    #[test]
    fn leaves_plain_terminals_and_other_visuals_alone() {
        let mut plain = state();
        plain.color_mode = ColorArg::Never;
        assert!(!draw(&plain).0);

        let mut gauge = state();
        gauge.settings.hero_visual = HeroVisualArg::GaugeCluster;
        assert!(!draw(&gauge).0);
    }

    #[test]
    fn captions_stay_readable_on_a_bright_scene() {
        let area = Rect::new(0, 0, 24, 1);
        let mut buf = Buffer::empty(area);
        for x in 0..24 {
            buf[(x, 0)].set_bg(ratatui::style::Color::White);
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
