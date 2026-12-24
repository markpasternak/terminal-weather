pub mod alerts;
pub mod city_picker;
pub mod command_bar;
pub mod daily;
mod dialog;
pub mod full_screen;
pub mod help;
pub mod hero;
pub mod hourly;
pub mod landmark;
pub mod notice;
mod numerals;
mod places;
mod scene;
pub mod selector;
pub mod settings;
pub(super) mod shared;
pub mod waiting;

/// Whether panels draw scenes on this terminal, or their character versions.
pub(crate) fn draws_scenes(state: &crate::app::state::AppState) -> bool {
    scene::scene_colors(state).is_some()
}
