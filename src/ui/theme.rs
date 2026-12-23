#![allow(
    clippy::cast_lossless,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::doc_markdown,
    clippy::manual_midpoint,
    clippy::match_same_arms,
    clippy::must_use_candidate
)]

use ratatui::style::Color;

use crate::{
    app::state::AppState,
    cli::{ColorArg, ThemeArg},
    domain::weather::WeatherCategory,
    ui::pixel::blend,
};

mod auto;
mod basic16;
mod capability;
mod contrast;
mod data;
mod extended;
mod quantize;
mod resolve;

#[cfg(test)]
use capability::{Terminal, detect_color_capability_from};
#[cfg(test)]
use contrast::{contrast_ratio, min_contrast_ratio, relative_luminance};
use contrast::{ensure_contrast, ensure_contrast_multi, luma, mix_rgb};
pub use quantize::{quantize, terminal_rgb};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorCapability {
    TrueColor,
    /// True colour in a terminal that keeps a picture of every symbol in every
    /// pair of colours that it ever drew. Scenes get by with few colours there.
    SteppedTrueColor,
    Xterm256,
    Basic16,
}

pub type Rgb = (u8, u8, u8);
type ThemeSeed = (Rgb, Rgb, Rgb);
/// Accent, frames of panels and frames of dialogs on 16 colours.
type Basic16Palette = (Color, Color, Color);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub top: Color,
    pub bottom: Color,
    pub surface: Color,
    pub surface_alt: Color,
    pub popup_surface: Color,
    pub accent: Color,
    pub text: Color,
    pub muted_text: Color,
    pub popup_text: Color,
    pub popup_muted_text: Color,
    pub particle: Color,
    pub border: Color,
    pub popup_border: Color,
    pub info: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub temp_freezing: Color,
    pub temp_cold: Color,
    pub temp_mild: Color,
    pub temp_warm: Color,
    pub temp_hot: Color,
    pub range_track: Color,
    pub landmark_warm: Color,
    pub landmark_cool: Color,
    pub landmark_neutral: Color,
}

pub fn detect_color_capability(mode: ColorArg) -> ColorCapability {
    resolve::detect_color_capability(mode)
}

/// Whether the user turned colours off, so that 16 say nothing about the terminal.
pub fn asks_for_no_color(mode: ColorArg) -> bool {
    resolve::asks_for_no_color(mode)
}

pub fn resolved_theme(state: &AppState) -> Theme {
    resolve::resolved_theme(state)
}

pub fn theme_preview(state: &AppState) -> String {
    resolve::theme_preview(state)
}

pub fn theme_for(
    category: WeatherCategory,
    is_day: bool,
    capability: ColorCapability,
    mode: ThemeArg,
) -> Theme {
    resolve::theme_for(category, is_day, capability, mode)
}

pub fn condition_color(theme: &Theme, category: WeatherCategory) -> Color {
    weather_category_color(theme, category)
}

pub fn icon_color(theme: &Theme, category: WeatherCategory) -> Color {
    weather_category_color(theme, category)
}

fn weather_category_color(theme: &Theme, category: WeatherCategory) -> Color {
    match category {
        WeatherCategory::Clear => theme.warning,
        WeatherCategory::Cloudy => theme.muted_text,
        WeatherCategory::Rain => theme.info,
        WeatherCategory::Snow => theme.text,
        WeatherCategory::Fog => theme.landmark_neutral,
        WeatherCategory::Thunder => theme.danger,
        WeatherCategory::Unknown => theme.accent,
    }
}

/// Colour for a temperature in Celsius. It runs smoothly through the five
/// temperature colours of the theme.
pub fn temp_color(theme: &Theme, celsius: f32) -> Color {
    let stops = [
        (-12.0, theme.temp_freezing),
        (-1.0, theme.temp_cold),
        (10.0, theme.temp_mild),
        (21.0, theme.temp_warm),
        (32.0, theme.temp_hot),
    ];
    let next = stops
        .partition_point(|(degrees, _)| *degrees < celsius)
        .clamp(1, stops.len() - 1);
    let ((low, cooler), (high, warmer)) = (stops[next - 1], stops[next]);
    blend(cooler, warmer, (celsius - low) / (high - low))
}

#[cfg(test)]
mod tests;
