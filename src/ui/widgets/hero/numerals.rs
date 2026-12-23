//! Large numerals for the current temperature, three rows tall.

/// Rows that a large number takes.
pub(super) const ROWS: usize = 3;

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

/// The rows of a whole number, from top to bottom. All have the same width.
pub(super) fn large_number(value: i32) -> [String; ROWS] {
    let text = value.to_string();
    let glyphs: Vec<Glyph> = text
        .chars()
        .map(|symbol| {
            symbol
                .to_digit(10)
                .and_then(|digit| DIGITS.get(digit as usize).copied())
                .unwrap_or(MINUS)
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
