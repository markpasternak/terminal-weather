//! Large numerals for temperatures and clocks, three rows tall.

use crate::ui::pixel::{PixelCanvas, Rgb, canvas::Point};

/// Rows that a large number takes.
pub(super) const ROWS: usize = 3;

/// The same in pixels.
const HEIGHT: f32 = 6.0;

type Glyph = [&'static str; ROWS];

const DIGITS: [Glyph; 10] = [
    ["▟▀▀▙", "█  █", "▜▄▄▛"],
    ["▗█ ", " █ ", "▄█▄"],
    ["▟▀▀▙", " ▗▞▘", "▟▙▄▄"],
    ["▝▀▀▙", " ▝▀▙", "▜▄▄▛"],
    [" ▄▜▌", "█▄▟▙", "  ▐▌"],
    ["█▀▀▀", "▀▀▀▙", "▜▄▄▛"],
    ["▟▀▀▘", "█▀▀▙", "▜▄▄▛"],
    ["▀▀▜▛", " ▗▛ ", " █  "],
    ["▟▀▀▙", "▟▀▀▙", "▜▄▄▛"],
    ["▟▀▀▙", "▜▄▄█", "▗▄▄▛"],
];
const MINUS: Glyph = ["  ", "▄▄", "  "];
const COLON: Glyph = ["▗▖", "  ", "▝▘"];
const DEGREE: Glyph = ["▞▚", "▚▞", "  "];

/// How dark the shadow behind numerals on a scene is.
const SHADOW: f32 = 0.56;

/// The rows of a whole number, from top to bottom. All have the same width.
pub(super) fn large_number(value: i32) -> [String; ROWS] {
    large_text(&value.to_string())
}

/// Columns that a text of numerals takes.
pub(super) fn columns(text: &str) -> u16 {
    u16::try_from(large_text(text)[0].chars().count()).unwrap_or(u16::MAX)
}

/// Paints numerals on a scene, with a soft shadow. `at` is the upper left corner.
#[allow(clippy::cast_precision_loss)]
pub(super) fn paint(canvas: &mut PixelCanvas, at: Point, text: &str, (color, opacity): (Rgb, f32)) {
    const AROUND: [(f32, f32); 5] = [
        (-0.5, 0.0),
        (0.5, 0.0),
        (0.0, -1.0),
        (0.0, 1.0),
        (-0.5, -1.0),
    ];
    let shape = Shape(large_text(text).map(|row| row.chars().map(quarters).collect()));
    let first = Point {
        x: at.x - 1.0,
        y: at.y - 1.0,
    };
    let last = Point {
        x: at.x + shape.0[0].len() as f32 + 1.0,
        y: at.y + HEIGHT + 1.0,
    };
    canvas.cover_box(first, last, |point| {
        let (x, y) = (point.x - at.x, point.y - at.y);
        if shape.covers(x, y) {
            // The numerals catch light from above.
            return Some((color.scale(1.0 - y / HEIGHT * 0.22), opacity));
        }
        let touching = AROUND
            .iter()
            .filter(|(dx, dy)| shape.covers(x + dx, y + dy));
        let shadow = (touching.count() as f32 * 0.5).min(1.0);
        (shadow > 0.0).then_some((Rgb::default(), shadow * SHADOW * opacity))
    });
}

/// The quarters of the cells of a text that are filled.
struct Shape([Vec<[bool; 4]>; ROWS]);

impl Shape {
    /// Whether the text covers a point, in columns and half rows from its corner.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn covers(&self, x: f32, y: f32) -> bool {
        if x < 0.0 || y < 0.0 {
            return false;
        }
        let (column, half_row) = (x as usize, y as usize);
        let cells = self.0.get(half_row / 2);
        let quarter = usize::from(x.fract() >= 0.5) + half_row % 2 * 2;
        cells
            .and_then(|cells| cells.get(column))
            .is_some_and(|cell| cell[quarter])
    }
}

/// Which quarters of a cell a block fills: upper left, upper right, lower left,
/// lower right.
fn quarters(block: char) -> [bool; 4] {
    const BLOCKS: [char; 16] = [
        ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
    ];
    let mask = BLOCKS.iter().position(|other| *other == block).unwrap_or(0);
    std::array::from_fn(|bit| mask >> bit & 1 == 1)
}

fn large_text(text: &str) -> [String; ROWS] {
    let glyphs: Vec<Glyph> = text
        .chars()
        .map(|symbol| match symbol {
            ':' => COLON,
            '°' => DEGREE,
            _ => symbol
                .to_digit(10)
                .and_then(|digit| DIGITS.get(digit as usize).copied())
                .unwrap_or(MINUS),
        })
        .collect();
    std::array::from_fn(|row| {
        glyphs
            .iter()
            .map(|glyph| glyph[row])
            .collect::<Vec<_>>()
            .join(" ")
    })
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss)]
mod tests {
    use super::*;

    #[test]
    fn rows_of_a_number_line_up() {
        for value in -40..=120 {
            let widths = large_number(value).map(|row| row.chars().count());
            assert!(widths.iter().all(|width| *width == widths[0]), "{value}");
        }
    }

    #[test]
    fn numerals_on_a_scene_look_like_those_in_a_panel() {
        let mut canvas = PixelCanvas::new(16, 5);
        canvas.shade(|_, _| Rgb::new(90.0, 90.0, 90.0));
        let at = Point { x: 2.0, y: 2.0 };
        paint(&mut canvas, at, "4°", (Rgb::WHITE, 1.0));
        let luma = |x, y| canvas.sample(Point { x, y }).luma();
        for (row, line) in large_text("4°").iter().enumerate() {
            for (column, block) in line.chars().enumerate() {
                for (bit, filled) in quarters(block).into_iter().enumerate() {
                    let x = 2.25 + column as f32 + (bit % 2) as f32 * 0.5;
                    let y = 2.5 + row as f32 * 2.0 + (bit / 2) as f32;
                    assert_eq!(luma(x, y) > 150.0, filled, "{row} {column} {bit}");
                }
            }
        }
        assert!((luma(14.0, 8.5) - 90.0).abs() < 1.0, "far away");
        assert_eq!(columns("4°"), 7);
    }

    #[test]
    fn every_digit_looks_different() {
        for (index, digit) in DIGITS.iter().enumerate() {
            assert!(!DIGITS[index + 1..].contains(digit), "{index}");
        }
    }

    #[test]
    fn negative_numbers_start_with_a_minus() {
        assert!(large_number(-7)[1].starts_with("▄▄ "));
        assert!(!large_number(7)[1].starts_with("▄▄ "));
    }
}
