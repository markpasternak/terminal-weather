//! Text on top of a scene that has already been drawn.

use ratatui::{buffer::Buffer, layout::Rect, style::Modifier};

use super::Rgb;
use crate::ui::theme::ColorCapability;

const SHADE: Rgb = Rgb::hex(0x0008_0c18);

/// Writes over the scene from `x` onwards, as far as `area` goes. The scene
/// stays visible under the text, darkened as much as reading needs.
pub fn write_over(
    buf: &mut Buffer,
    area: Rect,
    (x, y): (u16, u16),
    text: &str,
    color: Rgb,
    capability: ColorCapability,
) {
    if y < area.y || y >= area.bottom() {
        return;
    }
    for (x, symbol) in (x..area.right()).zip(text.chars()) {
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
        let shade = scene.mix(SHADE, 0.18 + scene.luma() / 255.0 * 0.55);
        cell.set_char(symbol)
            .set_fg(color.to_color(capability))
            .set_bg(shade.to_color(capability));
        cell.modifier.insert(Modifier::BOLD);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Color;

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
        write(&mut buf, (16, 0));
        write(&mut buf, (3, 2));
        let row = |y| (0..24).map(|x| buf[(x, y)].symbol()).collect::<String>();
        assert_eq!(row(0).trim(), "Clear");
        assert_eq!(row(2).trim(), "", "below the area");
        let bg = Rgb::from_color(buf[(17, 0)].bg).expect("background");
        assert!(bg.luma() < 120.0, "{bg:?}");
        assert_eq!(buf[(1, 0)].bg, Color::White);
    }
}
