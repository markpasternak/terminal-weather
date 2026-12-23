//! What all panels that draw a scene have in common.

use crate::{
    app::state::AppState,
    cli::ThemeArg,
    ui::{
        animation::{SceneTransitionState, TransitionKind},
        pixel::PixelCanvas,
        theme::{ColorCapability, detect_color_capability},
    },
};

/// The colours to draw scenes with, or `None` when 16 colours are all there is.
pub(super) fn scene_colors(state: &AppState) -> Option<ColorCapability> {
    Some(detect_color_capability(state.color_mode))
        .filter(|capability| *capability != ColorCapability::Basic16)
}

/// Adapts a scene to the theme.
pub(super) fn grade(canvas: &mut PixelCanvas, state: &AppState) {
    if state.settings.theme == ThemeArg::Mono {
        canvas.recolor(|color| color.saturate(0.0));
    }
}

/// How much of a scene shows. It fades in when the place or the visual changes,
/// but not when only the data is refreshed.
pub(super) fn reveal(state: &AppState) -> f32 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::animation::MotionMode;

    #[test]
    fn only_new_scenes_fade_in() {
        let mut state = AppState::new(&crate::test_support::state_test_cli());
        assert!((reveal(&state) - 1.0).abs() < f32::EPSILON);
        state.active_transition = SceneTransitionState::city_switch(MotionMode::Cinematic);
        assert!(reveal(&state) < 0.1);
        state.active_transition = SceneTransitionState::fetch_reveal(MotionMode::Cinematic);
        assert!((reveal(&state) - 1.0).abs() < f32::EPSILON);
    }
}
