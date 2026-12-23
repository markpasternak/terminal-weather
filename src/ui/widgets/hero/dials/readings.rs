//! Turns the current weather into instruments.

use super::{Dial, Lit, face::Face};
use crate::domain::weather::{
    ForecastBundle, HourlyForecast, Units, WeatherCategory, convert_temp, round_temp,
    round_wind_speed, weather_code_to_category,
};
use crate::ui::pixel::Rgb;
use crate::ui::theme::{Theme, temp_color};
use crate::ui::widgets::hero::metrics::{compass, format_visibility, pressure_trend_marker};

const HUMID: [Rgb; 2] = [Rgb::hex(0x0074_c7ec), Rgb::hex(0x002f_6fe0)];
const PRESSURE: [Rgb; 3] = [
    Rgb::hex(0x007a_9cff),
    Rgb::hex(0x0084_dcc6),
    Rgb::hex(0x00ff_c46b),
];
const UV: [Rgb; 5] = [
    Rgb::hex(0x0062_d26f),
    Rgb::hex(0x00f4_d94c),
    Rgb::hex(0x00ff_9a3c),
    Rgb::hex(0x00f2_4e4e),
    Rgb::hex(0x00b4_62f0),
];
const RAIN: [Rgb; 3] = [
    Rgb::hex(0x008f_d6ff),
    Rgb::hex(0x003f_8dfa),
    Rgb::hex(0x0084_4df0),
];
const SIGHT: [Rgb; 3] = [
    Rgb::hex(0x00f0_6a55),
    Rgb::hex(0x00f2_c14e),
    Rgb::hex(0x006f_d6a0),
];
const AIR: [Rgb; 6] = [
    Rgb::hex(0x0062_d26f),
    Rgb::hex(0x00f4_d94c),
    Rgb::hex(0x00ff_9a3c),
    Rgb::hex(0x00f2_4e4e),
    Rgb::hex(0x00b4_62f0),
    Rgb::hex(0x0095_2f4c),
];

/// All instruments, the most important ones first.
pub(super) fn dials(bundle: &ForecastBundle, units: Units, theme: &Theme) -> Vec<Dial> {
    let mut dials = vec![
        temperature(bundle, units, theme),
        wind(bundle),
        rain(bundle),
        humidity(bundle, units),
        pressure(bundle),
        uv(bundle),
        sight(bundle),
    ];
    dials.extend(air(bundle));
    dials
}

fn share(value: f32, low: f32, high: f32) -> f32 {
    ((value - low) / (high - low)).clamp(0.0, 1.0)
}

/// The word for the first limit that a value stays under.
fn level(value: f32, limits: &[(f32, &'static str)], beyond: &'static str) -> &'static str {
    limits
        .iter()
        .find(|(limit, _)| value < *limit)
        .map_or(beyond, |(_, word)| word)
}

/// Shows the span from today's low to today's high, with a mark at the
/// temperature now.
fn temperature(bundle: &ForecastBundle, units: Units, theme: &Theme) -> Dial {
    let current = &bundle.current;
    let now = current.temperature_2m_c;
    let low = current.low_today_c.unwrap_or(now).min(now);
    let high = current.high_today_c.unwrap_or(now).max(now);
    let (from, to) = ((low - 6.0).min(-20.0), (high + 6.0).max(35.0));
    let degrees = |celsius| round_temp(convert_temp(celsius, units));
    let color = |celsius| Rgb::from_color(temp_color(theme, celsius)).unwrap_or(Rgb::WHITE);
    Dial {
        name: "Temp".to_string(),
        value: format!("{}°", degrees(now)),
        note: format!("feels {}°", degrees(current.apparent_temperature_c)),
        at: share(now, from, to),
        lit: Lit::Span(share(low, from, to), share(high, from, to)),
        ramp: (0..=8_u8)
            .map(|step| color(from + (to - from) * f32::from(step) / 8.0))
            .collect(),
        face: Face::Glow(color(now)),
    }
}

fn wind(bundle: &ForecastBundle) -> Dial {
    let current = &bundle.current;
    let (speed, gust) = (current.wind_speed_10m, current.wind_gusts_10m);
    let strength = share(speed, 0.0, 70.0);
    Dial {
        name: format!("Wind {}", compass(current.wind_direction_10m)),
        value: format!("{} m/s", round_wind_speed(speed)),
        note: format!("gust {}", round_wind_speed(gust)),
        at: current.wind_direction_10m.rem_euclid(360.0) / 360.0,
        lit: Lit::Compass {
            sway: share(gust - speed, 0.0, 40.0),
        },
        ramp: vec![Rgb::hex(0x0084_e0c4), Rgb::hex(0x00f2_8b5c)],
        face: Face::Stream {
            towards: (current.wind_direction_10m + 180.0).to_radians(),
            speed: strength,
        },
    }
}

fn rain(bundle: &ForecastBundle) -> Dial {
    let current = &bundle.current;
    let amount = current.precipitation_mm.max(0.0);
    let snow = weather_code_to_category(current.weather_code) == WeatherCategory::Snow;
    let chance = bundle
        .hourly
        .first()
        .and_then(|hour| hour.precipitation_probability);
    // Light rain should still move the needle, and a cloudburst not end the scale.
    let at = share(amount, 0.0, 12.0).sqrt();
    Dial {
        name: if snow { "Snow" } else { "Rain" }.to_string(),
        value: format!("{amount:.1} mm"),
        note: chance.map_or_else(String::new, |chance| format!("{chance:.0}%")),
        at,
        lit: Lit::Span(0.0, at),
        ramp: RAIN.to_vec(),
        face: Face::Falling { strength: at, snow },
    }
}

fn humidity(bundle: &ForecastBundle, units: Units) -> Dial {
    let current = &bundle.current;
    let at = share(current.relative_humidity_2m, 0.0, 100.0);
    let dew_point = round_temp(convert_temp(current.dew_point_2m_c, units));
    Dial {
        name: "Humidity".to_string(),
        value: format!("{:.0}%", current.relative_humidity_2m),
        note: format!("dew {dew_point}°"),
        at,
        lit: Lit::Span(0.0, at),
        ramp: HUMID.to_vec(),
        face: Face::Water(at),
    }
}

/// Lights the way from the pressure now to the pressure in some hours.
fn pressure(bundle: &ForecastBundle) -> Dial {
    const HOURS_AHEAD: usize = 12;
    let now = bundle.current.pressure_msl_hpa;
    let later = |hour: &HourlyForecast| hour.pressure_msl_hpa;
    let ahead = bundle.hourly.iter().take(HOURS_AHEAD);
    let later = ahead.rev().find_map(later).unwrap_or(now);
    let place = |hpa| share(hpa, 960.0, 1050.0);
    let (at, then) = (place(now), place(later));
    Dial {
        name: "Pressure".to_string(),
        value: format!("{now:.0}"),
        note: format!("hPa {}", pressure_trend_marker(&bundle.hourly)),
        at,
        lit: Lit::Span(at.min(then), at.max(then)),
        ramp: PRESSURE.to_vec(),
        face: Face::Isobars(((later - now) / 8.0).clamp(-1.0, 1.0)),
    }
}

fn uv(bundle: &ForecastBundle) -> Dial {
    let index = bundle.daily.first().and_then(|day| day.uv_index_max);
    let index = index.unwrap_or(0.0).max(0.0);
    let at = share(index, 0.0, 12.0);
    let level = level(
        index,
        &[
            (3.0, "low"),
            (6.0, "moderate"),
            (8.0, "high"),
            (11.0, "very high"),
        ],
        "extreme",
    );
    Dial {
        name: "UV today".to_string(),
        value: format!("{index:.1}"),
        note: level.to_string(),
        at,
        lit: Lit::Span(0.0, at),
        ramp: UV.to_vec(),
        face: Face::Rays(at),
    }
}

fn sight(bundle: &ForecastBundle) -> Dial {
    let km = (bundle.current.visibility_m / 1000.0).max(0.0);
    // The first kilometre matters more than the twentieth.
    let at = share(km.ln_1p(), 0.0, 40.0_f32.ln_1p());
    let level = level(
        km,
        &[(1.0, "fog"), (4.0, "poor"), (10.0, "hazy"), (20.0, "good")],
        "clear",
    );
    Dial {
        name: "Sight".to_string(),
        value: format_visibility(bundle.current.visibility_m),
        note: level.to_string(),
        at,
        lit: Lit::Span(0.0, at),
        ramp: SIGHT.to_vec(),
        face: Face::Hills(at),
    }
}

/// Only where there are measurements.
fn air(bundle: &ForecastBundle) -> Option<Dial> {
    /// Highest index of each category. Every category gets as much of the ring.
    const LEVELS: [f32; 6] = [50.0, 100.0, 150.0, 200.0, 300.0, 500.0];
    let reading = bundle.air_quality.as_ref()?;
    let index = f32::from(reading.us_aqi?);
    let level = LEVELS.partition_point(|highest| *highest < index).min(5);
    let floor = level.checked_sub(1).map_or(0.0, |below| LEVELS[below]);
    let within = share(index, floor, LEVELS[level]);
    let at = (f32::from(u8::try_from(level).unwrap_or(5)) + within) / 6.0;
    Some(Dial {
        name: "Air".to_string(),
        value: format!("{index:.0}"),
        note: reading.category.label().to_lowercase(),
        at,
        lit: Lit::Span(0.0, at),
        ramp: AIR.to_vec(),
        face: Face::Dust(at),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::weather::AirQualityReading;
    use crate::test_support::{sample_bundle, test_theme};

    #[test]
    fn every_reading_stays_on_its_ring() {
        let mut bundle = sample_bundle();
        let theme = test_theme();
        for (extreme, code) in [(-90.0, 0), (0.0, 75), (900.0, 99)] {
            let current = &mut bundle.current;
            current.weather_code = code;
            current.temperature_2m_c = extreme;
            current.wind_speed_10m = extreme;
            current.precipitation_mm = extreme;
            current.relative_humidity_2m = extreme;
            current.visibility_m = extreme;
            for dial in dials(&bundle, Units::Celsius, &theme) {
                assert!((0.0..=1.0).contains(&dial.at), "{} {}", dial.name, dial.at);
                assert!(dial.ramp.len() > 1);
            }
        }
    }

    #[test]
    fn air_quality_only_shows_with_measurements() {
        let theme = test_theme();
        let mut bundle = sample_bundle();
        bundle.air_quality = None;
        assert_eq!(dials(&bundle, Units::Celsius, &theme).len(), 7);

        let mut place = |index| {
            bundle.air_quality = AirQualityReading::from_indices(Some(index), None);
            air(&bundle).expect("measured")
        };
        assert!(place(25.0).at < 1.0 / 6.0);
        assert_eq!(place(25.0).note, "good");
        assert!(place(175.0).at > 0.5);
        assert!(place(500.0).at <= 1.0);
    }

    #[test]
    fn temperature_span_holds_the_temperature_now() {
        let mut bundle = sample_bundle();
        bundle.current.temperature_2m_c = 24.0;
        bundle.current.low_today_c = Some(8.0);
        bundle.current.high_today_c = Some(20.0);
        let dial = temperature(&bundle, Units::Fahrenheit, &test_theme());
        assert_eq!(dial.value, "75°");
        let Lit::Span(low, high) = dial.lit else {
            panic!("temperature is a span");
        };
        assert!(low < dial.at && dial.at <= high);
    }
}
