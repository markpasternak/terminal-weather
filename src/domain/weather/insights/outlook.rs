//! The next hours in numbers, and how much these are worth.

use super::{
    super::{HourlyForecast, Units, convert_temp, round_temp, round_wind_speed},
    InsightConfidence, highest, wind_reference,
};
use crate::resilience::freshness::FreshnessState;

/// Hours that the confidence rests on.
const CONFIDENCE_HOURS: usize = 12;

pub(super) fn summarize_next_6h(hourly: &[HourlyForecast], units: Units) -> String {
    let window = &hourly[..hourly.len().min(6)];
    if window.is_empty() {
        return "Next 6h: data unavailable".to_string();
    }
    let amounts = window.iter().filter_map(|hour| hour.precipitation_mm);
    let total = amounts.fold(0.0, |sum, amount| sum + amount.max(0.0));
    let chances = window
        .iter()
        .filter_map(|hour| hour.precipitation_probability);
    let chance = highest(chances).map(|percent| format!("{percent:.0}%"));
    let gusts = window.iter().filter_map(wind_reference);
    let gust = highest(gusts).map(|speed| round_wind_speed(speed).to_string());
    format!(
        "Next 6h: P {total:.1}mm · Pmax {} · Gust {} m/s · ΔT {}",
        or_dashes(chance),
        or_dashes(gust),
        or_dashes(temperature_change(window, units))
    )
}

fn or_dashes(text: Option<String>) -> String {
    text.unwrap_or_else(|| "--".to_string())
}

fn temperature_change(window: &[HourlyForecast], units: Units) -> Option<String> {
    let start = convert_temp(window.first()?.temperature_2m_c?, units);
    let end = convert_temp(window.last()?.temperature_2m_c?, units);
    Some(format!("{:+}°{}", round_temp(end - start), units.symbol()))
}

pub(super) fn confidence(
    hourly: &[HourlyForecast],
    freshness: FreshnessState,
) -> InsightConfidence {
    match (freshness, completeness(hourly)) {
        (FreshnessState::Fresh, completeness) => completeness,
        (FreshnessState::Stale, InsightConfidence::High) => InsightConfidence::Medium,
        (FreshnessState::Stale | FreshnessState::Offline, _) => InsightConfidence::Low,
    }
}

/// How much of the forecast is there at all.
fn completeness(hourly: &[HourlyForecast]) -> InsightConfidence {
    let known = |hour: &HourlyForecast| {
        [
            hour.temperature_2m_c.is_some(),
            hour.precipitation_probability.is_some(),
            wind_reference(hour).is_some(),
            hour.weather_code.is_some(),
        ]
    };
    let window = hourly.iter().take(CONFIDENCE_HOURS);
    let values: Vec<bool> = window.flat_map(known).collect();
    let present = values.iter().filter(|is_there| **is_there).count();
    match (present * 100).checked_div(values.len()) {
        Some(75..) => InsightConfidence::High,
        Some(45..) => InsightConfidence::Medium,
        _ => InsightConfidence::Low,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hours(temperatures: &[f32]) -> Vec<HourlyForecast> {
        let hour = |celsius: &f32| HourlyForecast {
            temperature_2m_c: Some(*celsius),
            ..HourlyForecast::default()
        };
        temperatures.iter().map(hour).collect()
    }

    #[test]
    fn a_change_of_temperature_is_a_difference_in_both_units() {
        let cooling = hours(&[20.0, 17.0, 15.0]);
        let summary = |units| summarize_next_6h(&cooling, units);
        assert!(summary(Units::Celsius).ends_with("ΔT -5°C"));
        assert!(summary(Units::Fahrenheit).ends_with("ΔT -9°F"));
    }

    #[test]
    fn missing_values_show_as_dashes() {
        let text = summarize_next_6h(&[HourlyForecast::default()], Units::Celsius);
        assert_eq!(text, "Next 6h: P 0.0mm · Pmax -- · Gust -- m/s · ΔT --");
        assert!(summarize_next_6h(&[], Units::Celsius).contains("unavailable"));
    }

    #[test]
    fn gaps_and_age_cost_confidence() {
        let sparse = hours(&[1.0; 12]);
        let of = |hourly: &[HourlyForecast], state| confidence(hourly, state);
        assert_eq!(of(&sparse, FreshnessState::Fresh), InsightConfidence::Low);
        assert_eq!(of(&[], FreshnessState::Fresh), InsightConfidence::Low);
        let full = vec![crate::test_support::sample_hourly(); 12];
        assert_eq!(of(&full, FreshnessState::Fresh), InsightConfidence::High);
        assert_eq!(of(&full, FreshnessState::Stale), InsightConfidence::Medium);
        assert_eq!(of(&full, FreshnessState::Offline), InsightConfidence::Low);
    }
}
