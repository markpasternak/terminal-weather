use chrono::NaiveDate;

/// Average days from one new moon to the next.
const SYNODIC_DAYS: f64 = 29.530_588;

/// Glyphs for the lit share of the moon, from new moon through full and back.
const PHASE_SYMBOLS: [char; 8] = ['○', '◔', '◑', '◕', '●', '◕', '◐', '◔'];

/// Moon phase at noon UTC: 0 is new, 0.25 first quarter, 0.5 full.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn moon_phase(date: NaiveDate) -> f32 {
    // A new moon fell on 2000-01-06 at 18:14 UTC, a quarter day after noon.
    let days = NaiveDate::from_ymd_opt(2000, 1, 6).map_or(0, |new_moon| {
        date.signed_duration_since(new_moon).num_days()
    });
    ((days as f64 - 0.26).rem_euclid(SYNODIC_DAYS) / SYNODIC_DAYS) as f32
}

#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn moon_symbol(phase: f32) -> char {
    let index = (phase.rem_euclid(1.0) * 8.0).round() as usize % PHASE_SYMBOLS.len();
    PHASE_SYMBOLS[index]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phase(year: i32, month: u32, day: u32) -> f32 {
        moon_phase(NaiveDate::from_ymd_opt(year, month, day).expect("valid date"))
    }

    #[test]
    fn matches_known_new_and_full_moons() {
        // New moon 2024-04-08 (total solar eclipse), full moon 2025-03-14
        // (total lunar eclipse).
        let new = phase(2024, 4, 8);
        assert!(!(0.03..=0.97).contains(&new), "{new}");
        assert!((phase(2025, 3, 14) - 0.5).abs() < 0.03);
    }

    #[test]
    fn matches_known_quarters() {
        // First quarter 2024-12-08, last quarter 2024-12-22.
        assert!((phase(2024, 12, 8) - 0.25).abs() < 0.04);
        assert!((phase(2024, 12, 22) - 0.75).abs() < 0.04);
    }

    #[test]
    fn symbols_fill_up_to_the_full_moon() {
        assert_eq!(moon_symbol(0.0), '○');
        assert_eq!(moon_symbol(0.25), '◑');
        assert_eq!(moon_symbol(0.5), '●');
        assert_eq!(moon_symbol(0.75), '◐');
        assert_eq!(moon_symbol(0.99), '○');
    }
}
