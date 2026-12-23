//! Text on top of a scene that has already been drawn.

use ratatui::{
    Frame,
    buffer::{Buffer, Cell},
    layout::Rect,
    style::Modifier,
    widgets::Widget,
};

use super::Rgb;
use crate::ui::theme::ColorCapability;

const SHADE: Rgb = Rgb::hex(0x0008_0c18);

/// Text fainter than this is left out, so that it does not wipe out the scene.
const FAINTEST: f32 = 0.08;

/// The colour of text, and how clearly it shows from 0 to 1.
#[derive(Debug, Clone, Copy)]
pub struct Ink {
    pub color: Rgb,
    pub opacity: f32,
}

/// Writes over the scene from `x` onwards, as far as `area` goes. The scene
/// stays visible under the text, darkened as much as reading needs.
pub fn write_over(
    buf: &mut Buffer,
    area: Rect,
    at: (u16, u16),
    text: &str,
    color: Rgb,
    capability: ColorCapability,
) {
    let ink = Ink {
        color,
        opacity: 1.0,
    };
    write_faded(buf, area, at, text, ink, capability);
}

/// Like [`write_over`], for text that appears and disappears.
pub fn write_faded(
    buf: &mut Buffer,
    area: Rect,
    (x, y): (u16, u16),
    text: &str,
    ink: Ink,
    capability: ColorCapability,
) {
    if y < area.y || y >= area.bottom() || ink.opacity < FAINTEST {
        return;
    }
    for (x, symbol) in (x..area.right()).zip(text.chars()) {
        let Some(cell) = buf.cell_mut((x, y)) else {
            continue;
        };
        let scene = scene_color(cell);
        // Bright skies need more shade under the text than a night does.
        let shade = scene.mix(SHADE, (0.18 + scene.luma() / 255.0 * 0.55) * ink.opacity);
        let color = shade.mix(ink.color, ink.opacity);
        cell.set_char(symbol)
            .set_fg(color.to_color(capability))
            .set_bg(shade.to_color(capability));
        cell.modifier.insert(Modifier::BOLD);
    }
}

/// Draws a widget onto a dimmed scene, which goes on around and behind its text.
pub fn lay_over(frame: &mut Frame, area: Rect, widget: impl Widget, capability: ColorCapability) {
    let mut text = Buffer::empty(area);
    widget.render(area, &mut text);
    let buf = frame.buffer_mut();
    for position in area.positions() {
        let (Some(from), Some(cell)) = (text.cell(position), buf.cell_mut(position)) else {
            continue;
        };
        if from.symbol().trim().is_empty() {
            continue;
        }
        let behind = scene_color(cell).to_color(capability);
        cell.clone_from(from);
        cell.set_bg(behind);
    }
}

/// The colour of a cell seen from a distance.
pub(in crate::ui) fn scene_color(cell: &Cell) -> Rgb {
    let behind = Rgb::from_color(cell.bg).unwrap_or_default();
    // Only blocks are part of the picture. A star or a drop just goes.
    let is_block = cell
        .symbol()
        .starts_with(|symbol| ('▀'..='▟').contains(&symbol));
    Rgb::from_color(cell.fg)
        .filter(|_| is_block)
        .map_or(behind, |fg| behind.mix(fg, 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend, style::Color, text::Line};

    #[test]
    fn text_stays_readable_on_a_bright_scene_and_inside_the_area() {
        let area = Rect::new(2, 0, 20, 2);
        let mut buf = Buffer::empty(Rect::new(0, 0, 24, 3));
        for x in 0..24 {
            buf[(x, 0)].set_bg(Color::White);
        }
        let write = |buf: &mut Buffer, at| {
            write_over(
                buf,
                area,
                at,
                "Clear sky",
                Rgb::WHITE,
                ColorCapability::TrueColor,
            );
        };
        let nothing = Ink {
            color: Rgb::WHITE,
            opacity: 0.0,
        };
        write_faded(
            &mut buf,
            area,
            (5, 0),
            "gone",
            nothing,
            ColorCapability::TrueColor,
        );
        write(&mut buf, (16, 0));
        write(&mut buf, (3, 2));
        let row = |y| (0..24).map(|x| buf[(x, y)].symbol()).collect::<String>();
        assert_eq!(row(0).trim(), "Clear");
        assert_eq!(row(2).trim(), "", "below the area");
        let bg = Rgb::from_color(buf[(17, 0)].bg).expect("background");
        assert!(bg.luma() < 120.0, "{bg:?}");
        assert_eq!(buf[(1, 0)].bg, Color::White);
    }

    #[test]
    fn a_table_leaves_the_scene_between_its_words() {
        let area = Rect::new(0, 0, 4, 1);
        let mut terminal = Terminal::new(TestBackend::new(4, 1)).expect("terminal");
        let scene = Line::styled("▀▀▀▀", (Color::White, Color::Black));
        terminal
            .draw(|frame| {
                frame.render_widget(scene, area);
                let words = Line::styled(" 9°", Color::Yellow);
                lay_over(frame, area, words, ColorCapability::TrueColor);
            })
            .expect("draw");
        let buf = terminal.backend().buffer();
        let symbols: String = (0..4).map(|x| buf[(x, 0)].symbol()).collect();
        assert_eq!(symbols, "▀9°▀");
        assert_eq!(buf[(1, 0)].fg, Color::Yellow);
        let bg = Rgb::from_color(buf[(1, 0)].bg).expect("background");
        assert!((60.0..200.0).contains(&bg.luma()), "{bg:?}");
    }
}
