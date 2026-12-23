//! The pane that every dialog opens in: frosted glass over the dimmed scene on
//! terminals that draw scenes, a plain filled box on the others.

#![allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Margin, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Clear,
};

use super::{scene::scene_colors, shared::panel_block};
use crate::{
    app::state::AppState,
    ui::{
        pixel::{Rgb, label::scene_color},
        theme::{ColorCapability, Theme, resolved_theme},
    },
};

const NIGHT: Rgb = Rgb::hex(0x0004_0710);

/// How much darker everything around the dialog gets, and its shadow on top.
const DIM: f32 = 0.42;
const SHADOW: f32 = 0.5;

/// How much of the pane is its own colour rather than the scene behind it.
const FROST: f32 = 0.84;

/// Columns and rows that blend into each other behind the pane.
const BLUR: (usize, usize) = (6, 3);

/// What a dialog says on its border, and how much room it would like to have.
pub(super) struct Dialog<'a> {
    pub title: &'a str,
    /// Keys and what they do, for the lower border.
    pub keys: &'a [(&'a str, &'a str)],
    /// Columns and rows inside the border.
    pub size: (u16, u16),
}

/// An open dialog.
#[derive(Clone, Copy)]
pub(super) struct Pane {
    /// Room for the content.
    pub area: Rect,
    pub theme: Theme,
    /// Set if the terminal draws scenes.
    pub scenes: Option<ColorCapability>,
}

impl Dialog<'_> {
    /// Opens the dialog in the middle of the screen.
    pub(super) fn open(&self, frame: &mut Frame, screen: Rect, state: &AppState) -> Pane {
        let area = self.place(screen);
        if let Some(capability) = scene_colors(state) {
            dim(frame.buffer_mut(), screen, DIM, capability);
        }
        let shadow = Rect::new(area.x + 2, area.y + 1, area.width, area.height);
        let pane = Pane::lay(frame, area, shadow.intersection(screen), state);
        let theme = pane.theme;

        let block = panel_block()
            .style(Style::default().fg(theme.popup_text))
            .border_style(Style::default().fg(theme.popup_border))
            .title(Line::from(vec![Span::styled(
                format!(" {} ", self.title),
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            )]))
            .title_bottom(keys_line(self.keys, theme).centered());
        let inner = block.inner(area);
        frame.render_widget(block, area);
        Pane {
            area: inner.inner(Margin::new(u16::from(inner.width > 20), 0)),
            ..pane
        }
    }

    fn place(&self, screen: Rect) -> Rect {
        let width = (self.size.0 + 4).min(screen.width);
        let height = (self.size.1 + 2).min(screen.height);
        Rect {
            x: screen.x + (screen.width - width) / 2,
            y: screen.y + (screen.height - height) / 2,
            width,
            height,
        }
    }
}

impl Pane {
    /// Puts frosted glass and its shadow over what is there.
    pub(super) fn lay(frame: &mut Frame, area: Rect, shadow: Rect, state: &AppState) -> Self {
        let theme = resolved_theme(state);
        let scenes = scene_colors(state);
        if let Some(capability) = scenes {
            dim(frame.buffer_mut(), shadow, SHADOW, capability);
            frost(frame.buffer_mut(), area, theme, capability);
        } else {
            frame.render_widget(Clear, area);
            let filled = Style::default().bg(theme.popup_surface);
            frame.buffer_mut().set_style(area, filled);
        }
        Self {
            area,
            theme,
            scenes,
        }
    }

    /// The bar under the selected row.
    pub(super) fn selected(&self) -> Style {
        let bold = Style::default().add_modifier(Modifier::BOLD);
        let bar = self.scenes.and_then(|capability| {
            let accent = Rgb::from_color(self.theme.accent)?;
            let surface = Rgb::from_color(self.theme.popup_surface)?;
            Some(bold.bg(surface.mix(accent, 0.19).to_color(capability)))
        });
        bar.unwrap_or_else(|| bold.fg(self.theme.accent))
    }

    pub(super) fn muted(&self) -> Style {
        Style::default().fg(self.theme.popup_muted_text)
    }

    pub(super) fn key(&self) -> Style {
        Style::default()
            .fg(self.theme.text)
            .add_modifier(Modifier::BOLD)
    }
}

fn keys_line(keys: &[(&str, &str)], theme: Theme) -> Line<'static> {
    if keys.is_empty() {
        return Line::default();
    }
    let key_style = Style::default().fg(theme.text).add_modifier(Modifier::BOLD);
    let muted = Style::default().fg(theme.popup_muted_text);
    let mut spans = vec![Span::raw(" ")];
    for (index, (key, action)) in keys.iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled(" · ", muted));
        }
        spans.push(Span::styled((*key).to_string(), key_style));
        spans.push(Span::styled(format!(" {action}"), muted));
    }
    spans.push(Span::raw(" "));
    Line::from(spans)
}

fn dim(buf: &mut Buffer, area: Rect, amount: f32, capability: ColorCapability) {
    for position in area.positions() {
        let Some(cell) = buf.cell_mut(position) else {
            continue;
        };
        let darker = |color| {
            Rgb::from_color(color).map(|color| color.mix(NIGHT, amount).to_color(capability))
        };
        if let Some(fg) = darker(cell.fg) {
            cell.set_fg(fg);
        }
        if let Some(bg) = darker(cell.bg) {
            cell.set_bg(bg);
        }
    }
}

/// Replaces what is in the area by a blurred version of its colours.
fn frost(buf: &mut Buffer, area: Rect, theme: Theme, capability: ColorCapability) {
    let surface = Rgb::from_color(theme.popup_surface).unwrap_or_default();
    let columns = usize::from(area.width);
    let mut seen: Vec<Rgb> = area
        .positions()
        .map(|position| buf.cell(position).map_or(surface, scene_color))
        .collect();
    blur(&mut seen, columns);
    for (position, color) in area.positions().zip(seen) {
        if let Some(cell) = buf.cell_mut(position) {
            cell.reset();
            cell.set_bg(color.mix(surface, FROST).to_color(capability));
        }
    }
}

fn blur(colors: &mut [Rgb], columns: usize) {
    if columns == 0 {
        return;
    }
    for row in colors.chunks_mut(columns) {
        let blurred = averages(row, BLUR.0);
        row.copy_from_slice(&blurred);
    }
    for column in 0..columns {
        let line: Vec<Rgb> = colors[column..].iter().copied().step_by(columns).collect();
        let blurred = averages(&line, BLUR.1);
        for (color, soft) in colors[column..].iter_mut().step_by(columns).zip(blurred) {
            *color = soft;
        }
    }
}

/// Each colour averaged with its neighbours up to `reach` away.
fn averages(line: &[Rgb], reach: usize) -> Vec<Rgb> {
    (0..line.len())
        .map(|index| {
            let near = &line[index.saturating_sub(reach)..(index + reach + 1).min(line.len())];
            let mut mean = Rgb::default();
            for (count, color) in near.iter().enumerate() {
                mean = mean.mix(*color, 1.0 / (count + 1) as f32);
            }
            mean
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::test_theme;
    use ratatui::style::Color;

    #[test]
    fn glass_softens_what_is_behind_it() {
        let area = Rect::new(0, 0, 30, 9);
        let mut buf = Buffer::empty(area);
        for position in area.positions() {
            let color = if position.x < 15 {
                Color::White
            } else {
                Color::Black
            };
            buf[position].set_char('x').set_bg(color);
        }
        frost(&mut buf, area, test_theme(), ColorCapability::TrueColor);
        let luma = |x| Rgb::from_color(buf[(x, 4)].bg).map_or(0.0, Rgb::luma);
        assert_eq!(buf[(3, 4)].symbol(), " ");
        assert!(luma(1) > luma(14) && luma(14) > luma(17) && luma(17) > luma(28));
        assert!(luma(1) - luma(28) < 60.0, "text needs an even background");
    }

    #[test]
    fn dialogs_stay_on_the_screen() {
        let dialog = Dialog {
            title: "Test",
            keys: &[],
            size: (60, 20),
        };
        for (width, height) in [(20, 10), (61, 21), (200, 60)] {
            let screen = Rect::new(0, 0, width, height);
            let area = dialog.place(screen);
            assert_eq!(area.intersection(screen), area);
            assert!(area.width <= 64 && area.height <= 22);
        }
    }
}
