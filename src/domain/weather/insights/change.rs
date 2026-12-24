//! The next change of the weather that is worth a mention.

use super::{
    super::{
        ForecastBundle, HourlyForecast, Units, WeatherCategory, convert_temp, round_temp,
        round_wind_speed, weather_code_to_category, weather_label_for_time,
    },
    ChangeEvent, ChangeKind, wind_reference,
};

/// How far it looks ahead, counting the current hour.
const HOURS: usize = 24;
const PRECIP_MM: f32 = 0.2;
const WIND_JUMP_KMH: f32 = 18.0;
const TEMP_SHIFT_C: f32 = 4.0;

type Change = Option<(ChangeKind, String)>;

#[must_use]
pub fn next_notable_change(bundle: &ForecastBundle, units: Units) -> Option<ChangeEvent> {
    let hourly = &bundle.hourly;
    let base = hourly.first()?;
    // The first hour is a forecast too, and may differ from what is outside now.
    let now = weather_code_to_category(bundle.current.weather_code);
    let mut steps = hourly.iter().zip(hourly.iter().skip(1)).take(HOURS - 1);
    steps.find_map(|(previous, hour)| {
        let (kind, message) = precipitation_start(previous, hour)
            .or_else(|| condition_shift(now, hour))
            .or_else(|| wind_increase(base, hour))
            .or_else(|| temperature_shift(base, hour, units))?;
        let hours = (hour.time - base.time).num_hours();
        Some(ChangeEvent {
            hours_from_now: usize::try_from(hours).unwrap_or(0),
            kind,
            message,
        })
    })
}

fn precipitation_start(previous: &HourlyForecast, hour: &HourlyForecast) -> Change {
    let is_wet = |hour: &HourlyForecast| hour.precipitation_mm.unwrap_or(0.0) >= PRECIP_MM;
    (!is_wet(previous) && is_wet(hour))
        .then(|| (ChangeKind::PrecipStart, "Precipitation starts".to_string()))
}

fn condition_shift(now: WeatherCategory, hour: &HourlyForecast) -> Change {
    let to = hour.weather_code?;
    if weather_code_to_category(to) == now {
        return None;
    }
    let label = weather_label_for_time(to, hour.is_day.unwrap_or(true));
    Some((
        ChangeKind::ConditionShift,
        format!("Conditions shift to {label}"),
    ))
}

fn wind_increase(base: &HourlyForecast, hour: &HourlyForecast) -> Change {
    let (from, to) = (wind_reference(base)?, wind_reference(hour)?);
    (to - from >= WIND_JUMP_KMH).then(|| {
        let speed = round_wind_speed(to);
        (
            ChangeKind::WindIncrease,
            format!("Wind picks up to {speed} m/s"),
        )
    })
}

fn temperature_shift(base: &HourlyForecast, hour: &HourlyForecast, units: Units) -> Change {
    let (from, to) = (base.temperature_2m_c?, hour.temperature_2m_c?);
    if (to - from).abs() < TEMP_SHIFT_C {
        return None;
    }
    let verb = if to > from { "rises" } else { "drops" };
    let degrees = round_temp(convert_temp(to, units));
    Some((
        ChangeKind::TempShift,
        format!("Temperature {verb} to {degrees}°{}", units.symbol()),
    ))
}
