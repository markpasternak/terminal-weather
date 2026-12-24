//! What a forecast means for the reader: advice, the next change and an outlook.

mod action;
mod change;
mod outlook;
mod sentence;
#[cfg(test)]
mod tests;
mod types;

pub use change::next_notable_change;
pub use sentence::{ComingDay, WetSpell, coming_day};
pub use types::{
    ActionCue, ChangeEvent, ChangeKind, InsightConfidence, NowcastInsight, ReliabilitySummary,
};

use super::{ForecastBundle, HourlyForecast, RefreshMetadata, Units};

#[must_use]
pub fn derive_nowcast_insight(
    bundle: &ForecastBundle,
    units: Units,
    refresh_meta: &RefreshMetadata,
) -> NowcastInsight {
    let action = action::choose_action(bundle);
    NowcastInsight {
        action,
        action_text: action::action_text(action, bundle, units),
        next_change: next_notable_change(bundle, units),
        reliability: ReliabilitySummary {
            state: refresh_meta.state,
            age_minutes: refresh_meta.age_minutes(),
            retry_in_seconds: refresh_meta.retry_in_seconds(),
            consecutive_failures: refresh_meta.consecutive_failures,
        },
        confidence: outlook::confidence(&bundle.hourly, refresh_meta.state),
        next_6h_summary: outlook::summarize_next_6h(&bundle.hourly, units),
    }
}

fn highest(values: impl Iterator<Item = f32>) -> Option<f32> {
    values.max_by(f32::total_cmp)
}

/// The wind that matters: gusts, or the mean speed if those are unknown.
fn wind_reference(hour: &HourlyForecast) -> Option<f32> {
    hour.wind_gusts_10m.or(hour.wind_speed_10m)
}
