//! Block-character ramp primitives shared by sparkline-style renderers.
//!
//! Every sparkline/bar band in the app (hero trends, hourly timeline, chart
//! precip band, one-shot output) maps values onto one of these ramps. Keeping
//! the normalization math here means the epsilon and rounding behavior stay
//! identical everywhere.

/// Standard eight-step block ramp from lowest to highest.
pub(crate) const BLOCK_RAMP: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

/// Ramp whose lowest step is a dot, for bands where zero should read as "none".
pub(crate) const DOTTED_BLOCK_RAMP: [char; 8] = ['·', '▁', '▂', '▃', '▄', '▅', '▆', '█'];

/// Minimum span used when normalizing, so uniform series map to the lowest step
/// instead of dividing by zero.
pub(crate) const SPAN_EPSILON: f32 = 0.001;

/// Returns `(min, max)` over the values, or `None` when empty.
pub(crate) fn value_bounds(values: impl IntoIterator<Item = f32>) -> Option<(f32, f32)> {
    values.into_iter().fold(None, |bounds, value| {
        Some(bounds.map_or((value, value), |(min, max): (f32, f32)| {
            (min.min(value), max.max(value))
        }))
    })
}

/// Normalizes `value` into `0.0..=1.0` within `min..=max`.
pub(crate) fn normalized(value: f32, min: f32, max: f32) -> f32 {
    ((value - min) / (max - min).max(SPAN_EPSILON)).clamp(0.0, 1.0)
}

/// Maps a normalized `0.0..=1.0` value onto a ramp index.
#[allow(clippy::cast_precision_loss, clippy::cast_sign_loss)]
pub(crate) fn ramp_level(norm: f32, ramp_len: usize) -> usize {
    if ramp_len == 0 {
        return 0;
    }
    let level = (norm.clamp(0.0, 1.0) * (ramp_len - 1) as f32).round() as usize;
    level.min(ramp_len - 1)
}

/// Maps a normalized `0.0..=1.0` value onto a ramp character.
pub(crate) fn ramp_char(norm: f32, ramp: &[char]) -> char {
    ramp.get(ramp_level(norm, ramp.len()))
        .copied()
        .unwrap_or(' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_bounds_handles_empty_and_ranges() {
        assert_eq!(value_bounds(std::iter::empty()), None);
        assert_eq!(value_bounds([4.0]), Some((4.0, 4.0)));
        assert_eq!(value_bounds([3.0, -1.0, 7.5]), Some((-1.0, 7.5)));
    }

    #[test]
    fn normalized_clamps_and_survives_uniform_span() {
        assert!((normalized(5.0, 0.0, 10.0) - 0.5).abs() < f32::EPSILON);
        assert!((normalized(-3.0, 0.0, 10.0)).abs() < f32::EPSILON);
        assert!((normalized(30.0, 0.0, 10.0) - 1.0).abs() < f32::EPSILON);
        // Uniform series: span collapses to epsilon, value maps to 0.
        assert!(normalized(5.0, 5.0, 5.0).abs() < f32::EPSILON);
    }

    #[test]
    fn ramp_level_covers_full_ramp() {
        assert_eq!(ramp_level(0.0, 8), 0);
        assert_eq!(ramp_level(1.0, 8), 7);
        assert_eq!(ramp_level(0.5, 8), 4);
        assert_eq!(ramp_level(2.0, 8), 7);
        assert_eq!(ramp_level(0.5, 0), 0);
    }

    #[test]
    fn ramp_char_maps_extremes() {
        assert_eq!(ramp_char(0.0, &BLOCK_RAMP), '▁');
        assert_eq!(ramp_char(1.0, &BLOCK_RAMP), '█');
        assert_eq!(ramp_char(0.0, &DOTTED_BLOCK_RAMP), '·');
        assert_eq!(ramp_char(1.0, &DOTTED_BLOCK_RAMP), '█');
        assert_eq!(ramp_char(0.5, &[]), ' ');
    }
}
