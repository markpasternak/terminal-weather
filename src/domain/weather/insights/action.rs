//! What to do about the weather of the next hours.

use super::{
    super::{
        ForecastBundle, HourlyForecast, Units, WeatherCategory, convert_temp, round_temp,
        round_wind_speed, weather_code_to_category,
    },
    ActionCue, highest, wind_reference,
};

/// Hours in which precipitation calls for something right now.
const PRECIP_HOURS: usize = 4;
/// Hours in which gusts call for something right now.
const GUST_HOURS: usize = 12;
const PROBABLE_PRECIP_PERCENT: f32 = 70.0;
const PRECIP_NOW_MM: f32 = 0.2;
const PRECIP_HOUR_MM: f32 = 0.5;
const PRECIP_TOTAL_MM: f32 = 1.0;
const FREEZING_TEMP_C: f32 = 1.0;

pub(super) fn choose_action(bundle: &ForecastBundle) -> ActionCue {
    let soon = &bundle.hourly[..bundle.hourly.len().min(PRECIP_HOURS)];
    if !expects_precipitation(bundle, soon) {
        return choose_dry_action(bundle);
    }
    if expects_ice(bundle, soon) {
        ActionCue::WinterTraction
    } else {
        ActionCue::CarryUmbrella
    }
}

fn choose_dry_action(bundle: &ForecastBundle) -> ActionCue {
    let now = &bundle.current;
    let cues = [
        (strongest_gust(bundle) >= 60.0, ActionCue::SecureLooseItems),
        (
            uv_today(bundle).unwrap_or(0.0) >= 7.0,
            ActionCue::SunProtection,
        ),
        (now.temperature_2m_c >= 32.0, ActionCue::Hydrate),
        (now.temperature_2m_c <= 0.0, ActionCue::LayerUp),
        (now.visibility_m < 3_000.0, ActionCue::LowVisibility),
    ];
    cues.into_iter()
        .find_map(|(applies, cue)| applies.then_some(cue))
        .unwrap_or(ActionCue::Comfortable)
}

fn strongest_gust(bundle: &ForecastBundle) -> f32 {
    let soon = bundle.hourly.iter().take(GUST_HOURS);
    highest(soon.filter_map(wind_reference)).unwrap_or(bundle.current.wind_gusts_10m)
}

fn uv_today(bundle: &ForecastBundle) -> Option<f32> {
    bundle.daily.first().and_then(|day| day.uv_index_max)
}

fn expects_precipitation(bundle: &ForecastBundle, soon: &[HourlyForecast]) -> bool {
    let amounts = || {
        soon.iter()
            .map(|hour| hour.precipitation_mm.unwrap_or(0.0).max(0.0))
    };
    let chance = highest(
        soon.iter()
            .filter_map(|hour| hour.precipitation_probability),
    );
    bundle.current.precipitation_mm >= PRECIP_NOW_MM
        || chance.unwrap_or(0.0) >= PROBABLE_PRECIP_PERCENT
        || highest(amounts()).unwrap_or(0.0) >= PRECIP_HOUR_MM
        || amounts().sum::<f32>() >= PRECIP_TOTAL_MM
}

/// Whether what comes down is snow, or freezes on the ground.
fn expects_ice(bundle: &ForecastBundle, soon: &[HourlyForecast]) -> bool {
    let now = bundle.current.temperature_2m_c;
    let freezes = |hour: &HourlyForecast| hour.temperature_2m_c.unwrap_or(now) <= FREEZING_TEMP_C;
    let snows = |hour: &HourlyForecast| {
        hour.weather_code.is_some_and(is_icy)
            || (hour.snowfall_cm.unwrap_or(0.0) > 0.0 && freezes(hour))
    };
    is_icy(bundle.current.weather_code)
        || soon.iter().any(snows)
        || (now <= FREEZING_TEMP_C && soon.iter().any(freezes))
}

fn is_icy(code: u8) -> bool {
    let freezing_rain = matches!(code, 56 | 57 | 66 | 67);
    freezing_rain || weather_code_to_category(code) == WeatherCategory::Snow
}

pub(super) fn action_text(action: ActionCue, bundle: &ForecastBundle, units: Units) -> String {
    let detail = action_detail(action, bundle, units)
        .map(|detail| format!(" ({detail})"))
        .unwrap_or_default();
    format!("Now action: {}{detail}", advice(action))
}

const fn advice(action: ActionCue) -> &'static str {
    match action {
        ActionCue::CarryUmbrella => "keep precipitation gear ready",
        ActionCue::LowVisibility => "travel with extra visibility caution",
        ActionCue::Comfortable => "conditions look comfortable",
        ActionCue::WinterTraction => "use winter traction + warm layers",
        ActionCue::SecureLooseItems => "secure loose items",
        ActionCue::SunProtection => "sun protection advised",
        ActionCue::Hydrate => "hydrate and limit heat load",
        ActionCue::LayerUp => "layer up for cold",
    }
}

/// The number that the advice rests on.
fn action_detail(action: ActionCue, bundle: &ForecastBundle, units: Units) -> Option<String> {
    match action {
        ActionCue::WinterTraction | ActionCue::Hydrate | ActionCue::LayerUp => {
            let temperature = round_temp(convert_temp(bundle.current.temperature_2m_c, units));
            Some(format!("{temperature:>2}°{}", units.symbol()))
        }
        ActionCue::SecureLooseItems => {
            let gust = round_wind_speed(strongest_gust(bundle));
            Some(format!("gusts {gust} m/s"))
        }
        ActionCue::SunProtection => {
            let uv = uv_today(bundle);
            Some(uv.map_or_else(|| "UV --".to_string(), |uv| format!("UV {uv:.0}")))
        }
        ActionCue::CarryUmbrella | ActionCue::LowVisibility | ActionCue::Comfortable => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::sample_bundle;

    #[test]
    fn gusts_later_today_are_the_ones_it_warns_about() {
        let mut bundle = sample_bundle();
        bundle.current.precipitation_mm = 0.0;
        bundle.current.wind_gusts_10m = 10.0;
        let hour = bundle.hourly[0].clone();
        bundle.hourly = (0..12_u8)
            .map(|index| HourlyForecast {
                precipitation_mm: Some(0.0),
                precipitation_probability: Some(0.0),
                wind_gusts_10m: Some(if index == 9 { 90.0 } else { 10.0 }),
                ..hour.clone()
            })
            .collect();
        let action = choose_action(&bundle);
        assert_eq!(action, ActionCue::SecureLooseItems);
        let text = action_text(action, &bundle, Units::Celsius);
        assert_eq!(text, "Now action: secure loose items (gusts 25 m/s)");
    }

    #[test]
    fn advice_names_the_number_behind_it() {
        let mut bundle = sample_bundle();
        bundle.current.temperature_2m_c = 35.0;
        let text = |cue| action_text(cue, &bundle, Units::Fahrenheit);
        assert!(text(ActionCue::Hydrate).ends_with("(95°F)"));
        assert!(text(ActionCue::SunProtection).contains("(UV "));
        assert!(text(ActionCue::Comfortable).ends_with("comfortable"));
    }
}
