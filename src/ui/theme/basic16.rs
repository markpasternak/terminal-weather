//! Themes for terminals with 16 colours. Their colours are too few and too loud
//! for tinted panels, so everything is drawn on black, or on white in a light
//! theme, and themes differ in their accent and frames.

use ratatui::style::Color;

use crate::cli::ThemeArg;

use super::data::ThemeAppearance;
use super::resolve::theme_spec;
use super::{Basic16Palette, Theme};

/// The automatic theme brightens its accent at night, others stay the same.
pub(super) fn theme_for_basic16(mode: ThemeArg, is_day: bool) -> Theme {
    if mode != ThemeArg::Auto {
        let spec = theme_spec(mode);
        return basic16_theme(spec.appearance, spec.basic16);
    }
    let accent = if is_day {
        Color::Cyan
    } else {
        Color::LightBlue
    };
    basic16_theme(
        ThemeAppearance::Dark,
        (accent, Color::LightCyan, Color::Yellow),
    )
}

#[derive(Debug, Clone, Copy)]
struct Basic16Semantics {
    ground: Color,
    text: Color,
    muted: Color,
    particle: Color,
    info: Color,
    success: Color,
    warning: Color,
    danger: Color,
    temp_freezing: Color,
    temp_cold: Color,
    temp_mild: Color,
    temp_warm: Color,
    temp_hot: Color,
    landmark_warm: Color,
    landmark_cool: Color,
}

const BASIC16_DARK_SEMANTICS: Basic16Semantics = Basic16Semantics {
    ground: Color::Black,
    text: Color::White,
    muted: Color::Gray,
    particle: Color::DarkGray,
    info: Color::LightCyan,
    success: Color::LightGreen,
    warning: Color::Yellow,
    danger: Color::LightRed,
    temp_freezing: Color::LightBlue,
    temp_cold: Color::Cyan,
    temp_mild: Color::Green,
    temp_warm: Color::Yellow,
    temp_hot: Color::LightRed,
    landmark_warm: Color::Yellow,
    landmark_cool: Color::LightBlue,
};

const BASIC16_LIGHT_SEMANTICS: Basic16Semantics = Basic16Semantics {
    ground: Color::White,
    text: Color::Black,
    muted: Color::DarkGray,
    particle: Color::Gray,
    info: Color::Blue,
    success: Color::Green,
    warning: Color::Magenta,
    danger: Color::Red,
    temp_freezing: Color::Blue,
    temp_cold: Color::Cyan,
    temp_mild: Color::Green,
    temp_warm: Color::Magenta,
    temp_hot: Color::Red,
    landmark_warm: Color::Magenta,
    landmark_cool: Color::Blue,
};

fn basic16_semantics(appearance: ThemeAppearance) -> Basic16Semantics {
    if appearance.is_light() {
        BASIC16_LIGHT_SEMANTICS
    } else {
        BASIC16_DARK_SEMANTICS
    }
}

fn basic16_theme(
    appearance: ThemeAppearance,
    (accent, border, popup_border): Basic16Palette,
) -> Theme {
    let semantics = basic16_semantics(appearance);
    Theme {
        top: semantics.ground,
        bottom: semantics.ground,
        surface: semantics.ground,
        surface_alt: semantics.ground,
        popup_surface: semantics.ground,
        accent,
        text: semantics.text,
        muted_text: semantics.muted,
        popup_text: semantics.text,
        popup_muted_text: semantics.muted,
        particle: semantics.particle,
        border,
        popup_border,
        info: semantics.info,
        success: semantics.success,
        warning: semantics.warning,
        danger: semantics.danger,
        temp_freezing: semantics.temp_freezing,
        temp_cold: semantics.temp_cold,
        temp_mild: semantics.temp_mild,
        temp_warm: semantics.temp_warm,
        temp_hot: semantics.temp_hot,
        range_track: semantics.muted,
        landmark_warm: semantics.landmark_warm,
        landmark_cool: semantics.landmark_cool,
        landmark_neutral: semantics.muted,
    }
}
