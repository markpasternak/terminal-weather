pub mod background;
mod calm;
pub(super) mod dials;
mod header;
pub mod landmark_panel;
mod metrics;
pub(super) mod scene_panel;
mod shared;
#[cfg(test)]
mod test_support;
mod text;
mod tidy;
pub mod weather;

use crate::ui::widgets::shared::panel_block;
use crate::{
    app::{settings::Details, state::AppState},
    domain::weather::{ForecastBundle, WeatherCategory},
    ui::{
        animation::{CloudDensity, UiMotionContext, VisibilityBand},
        motion_context,
        particles::Strike,
        pixel::blend,
        theme::{detect_color_capability, resolved_theme},
    },
};
use background::GradientBackground;
use landmark_panel::render_landmark;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders},
};
use weather::render_weather_info;

/// Columns that leave room for a blank one on both sides.
const INSET_NEEDS: u16 = 44;

/// Columns that the text takes when it is short.
const CALM_COLUMNS: u16 = 46;

fn inset_rect(r: Rect, dw: u16, dh: u16) -> Rect {
    let w = r.width.saturating_sub(dw * 2);
    let h = r.height.saturating_sub(dh * 2);
    Rect {
        x: r.x.saturating_add(dw),
        y: r.y.saturating_add(dh),
        width: w,
        height: h,
    }
}

pub fn render(frame: &mut Frame, area: Rect, state: &AppState, bundle: &ForecastBundle) {
    let theme = resolved_theme(state);
    let inner = panel_block().inner(area);
    let capability = detect_color_capability(state.color_mode);
    let has_scene = scene_panel::fits(inner, state, capability);
    let columns = split_hero_columns(inner, has_scene, state.settings.details);
    render_hero_background(frame, area, state, theme, !has_scene);
    if has_scene {
        scene_panel::render(frame, inner, columns[0].width, state, (theme, capability));
    }

    let title_prefix = if state.panel_focus == crate::app::state::PanelFocus::Hero {
        "▶ "
    } else {
        ""
    };
    let title = Line::from(vec![
        Span::styled(
            format!("{title_prefix}Current · "),
            Style::default().fg(theme.text),
        ),
        Span::styled(
            "L",
            Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" cities · ", Style::default().fg(theme.muted_text)),
        Span::styled(
            "S",
            Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" settings · ", Style::default().fg(theme.muted_text)),
        Span::styled(
            "?",
            Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" help", Style::default().fg(theme.muted_text)),
    ]);

    let block = panel_block()
        .title(title)
        .border_style(Style::default().fg(theme.border));
    frame.render_widget(block, area);

    let left_area = left_weather_area(columns[0]);
    render_weather_info(frame, left_area, state, bundle, theme);

    if columns.len() > 1 && !has_scene {
        render_right_landmark(frame, columns[1], state, bundle, theme);
    }
}

fn render_hero_background(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: crate::ui::theme::Theme,
    with_particles: bool,
) {
    let motion = motion_context(state, "hero-background");
    let (top, bottom) = animated_background_colors(theme, motion);
    let bg = GradientBackground {
        top,
        bottom,
        text: theme.text,
        particle: theme.particle,
        particles: if with_particles {
            &state.particles.particles
        } else {
            &[]
        },
        glow: state.particles.strike().map_or(0.0, Strike::brightness),
        capability: detect_color_capability(state.color_mode),
    };
    frame.render_widget(bg, area);
}

fn animated_background_colors(
    theme: crate::ui::theme::Theme,
    motion: UiMotionContext,
) -> (ratatui::style::Color, ratatui::style::Color) {
    let Some(profile) = motion.weather_profile else {
        return (theme.top, theme.bottom);
    };

    let pulse = motion.lane("gradient").pulse(
        motion.elapsed_seconds,
        0.18 + profile.wind_strength * 0.20,
        0,
    );
    let settle = motion.transition_mix();
    let transition_boost = (1.0 - settle) * 0.12;

    match profile.category {
        WeatherCategory::Clear => clear_background(theme, pulse, transition_boost),
        WeatherCategory::Cloudy => cloudy_background(theme, profile),
        WeatherCategory::Rain => rain_background(theme, profile, pulse),
        WeatherCategory::Snow => snow_background(theme, profile, pulse),
        WeatherCategory::Fog => fog_background(theme, profile.visibility_band),
        WeatherCategory::Thunder => thunder_background(theme, profile, pulse),
        WeatherCategory::Unknown => (theme.top, theme.bottom),
    }
}

fn clear_background(
    theme: crate::ui::theme::Theme,
    pulse: f32,
    transition_boost: f32,
) -> (ratatui::style::Color, ratatui::style::Color) {
    (
        blend(
            theme.top,
            theme.accent,
            0.05 + pulse * 0.06 + transition_boost,
        ),
        blend(theme.bottom, theme.info, 0.04 + pulse * 0.04),
    )
}

fn cloudy_background(
    theme: crate::ui::theme::Theme,
    profile: crate::ui::animation::WeatherMotionProfile,
) -> (ratatui::style::Color, ratatui::style::Color) {
    (
        blend(
            theme.top,
            theme.border,
            0.05 + cloud_mix(profile.cloud_density) * 0.10,
        ),
        blend(
            theme.bottom,
            theme.surface_alt,
            0.06 + profile.wind_strength * 0.08,
        ),
    )
}

fn rain_background(
    theme: crate::ui::theme::Theme,
    profile: crate::ui::animation::WeatherMotionProfile,
    pulse: f32,
) -> (ratatui::style::Color, ratatui::style::Color) {
    (
        blend(theme.top, theme.surface, 0.10 + pulse * 0.08),
        blend(theme.bottom, theme.info, 0.05 + profile.intensity * 0.08),
    )
}

fn snow_background(
    theme: crate::ui::theme::Theme,
    profile: crate::ui::animation::WeatherMotionProfile,
    pulse: f32,
) -> (ratatui::style::Color, ratatui::style::Color) {
    (
        blend(theme.top, theme.info, 0.06 + pulse * 0.05),
        blend(theme.bottom, theme.text, 0.04 + profile.intensity * 0.05),
    )
}

fn fog_background(
    theme: crate::ui::theme::Theme,
    visibility_band: VisibilityBand,
) -> (ratatui::style::Color, ratatui::style::Color) {
    let fog_mix = match visibility_band {
        VisibilityBand::Open => 0.12,
        VisibilityBand::Muted => 0.20,
        VisibilityBand::Obscured => 0.28,
    };
    let midpoint = blend(theme.top, theme.bottom, 0.50);
    (
        blend(theme.top, midpoint, fog_mix),
        blend(theme.bottom, midpoint, fog_mix + 0.06),
    )
}

fn thunder_background(
    theme: crate::ui::theme::Theme,
    profile: crate::ui::animation::WeatherMotionProfile,
    pulse: f32,
) -> (ratatui::style::Color, ratatui::style::Color) {
    (
        blend(theme.top, theme.surface_alt, 0.16 + pulse * 0.12),
        blend(theme.bottom, theme.accent, 0.03 + profile.intensity * 0.07),
    )
}

fn cloud_mix(density: CloudDensity) -> f32 {
    match density {
        CloudDensity::Sparse => 0.25,
        CloudDensity::Layered => 0.55,
        CloudDensity::Dense => 0.85,
    }
}

/// The text on the left and the picture on the right. A scene still works in few
/// rows, while the character visuals need more.
fn split_hero_columns(inner: Rect, has_scene: bool, details: Details) -> Vec<Rect> {
    let rows = if has_scene { 6 } else { 8 };
    if inner.width < 58 || inner.height < rows {
        return vec![inner];
    }

    let share = Constraint::Percentage(text_share(inner.width));
    let [left, _] = Layout::horizontal([share, Constraint::Fill(1)]).areas(inner);
    // A few words need less room, which the picture gets.
    let width = match details {
        Details::Few => left.width.min(CALM_COLUMNS),
        Details::All => left.width,
    };
    let [text, picture] =
        Layout::horizontal([Constraint::Length(width), Constraint::Fill(1)]).areas(inner);
    vec![text, picture]
}

/// Percentage of the hero that its text may have. Wide panels need less.
fn text_share(width: u16) -> u16 {
    match width {
        170.. => 38,
        140.. => 40,
        120.. => 42,
        96.. => 48,
        _ => 58,
    }
}

fn left_weather_area(column: Rect) -> Rect {
    if column.width >= INSET_NEEDS {
        inset_rect(column, 1, 0)
    } else {
        column
    }
}

fn render_right_landmark(
    frame: &mut Frame,
    right_column: Rect,
    state: &AppState,
    bundle: &ForecastBundle,
    theme: crate::ui::theme::Theme,
) {
    let separator = Block::default()
        .borders(Borders::LEFT)
        .border_style(Style::default().fg(theme.border));
    let right_inner = separator.inner(right_column);
    frame.render_widget(separator, right_column);

    let right_content = if right_inner.width >= 78 && right_inner.height >= 14 {
        inset_rect(right_inner, 3, 1)
    } else if right_inner.width >= 60 && right_inner.height >= 10 {
        inset_rect(right_inner, 2, 1)
    } else if right_inner.width >= 48 {
        inset_rect(right_inner, 2, 0)
    } else {
        right_inner
    };
    render_landmark(frame, right_content, state, bundle, theme);
}
