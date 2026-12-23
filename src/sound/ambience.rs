//! What there is to hear in a weather.

use chrono::Timelike;

use crate::domain::weather::{
    CurrentConditions, ForecastBundle, WeatherCategory, convert_wind_speed,
    weather_code_to_category,
};

/// How loud everything is, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Ambience {
    pub volume: f32,
    pub rain: f32,
    pub wind: f32,
    pub gusts: f32,
    /// Waves on the shore. A frozen lake is silent.
    pub water: f32,
    pub birds: f32,
    /// How close sunrise is, when most birds sing.
    pub dawn: f32,
    pub crickets: f32,
    pub owl: f32,
    pub storm: f32,
    /// Steady noise under everything.
    pub noise: f32,
    /// Crickets chirp faster when it is warm.
    pub temperature_c: f32,
}

impl Ambience {
    /// The sounds of a forecast right now.
    #[must_use]
    pub fn from_bundle(bundle: &ForecastBundle) -> Self {
        let current = &bundle.current;
        let category = weather_code_to_category(current.weather_code);
        let wind_speed = convert_wind_speed(current.wind_speed_10m);
        let gust_speed = convert_wind_speed(current.wind_gusts_10m);
        let wind = share(wind_speed, 1.0, 16.0);
        let rain = rain(current, category);
        let is_storm = category == WeatherCategory::Thunder;
        // Animals wait for better weather.
        let calm = (1.0 - rain * 3.0).max(0.0) * (1.0 - wind * 1.6).max(0.0);
        let calm = if is_storm { 0.0 } else { calm };
        let warmth = current.temperature_2m_c;
        let is_frozen = warmth < -1.0 || category == WeatherCategory::Snow;
        let dawn = if current.is_day { dawn(bundle) } else { 0.0 };
        let night = if current.is_day { 0.0 } else { calm };
        Self {
            volume: 1.0,
            rain,
            wind,
            gusts: share(gust_speed - wind_speed, 0.0, 10.0),
            water: if is_frozen { 0.0 } else { 0.35 + wind * 0.65 },
            birds: if current.is_day {
                calm * share(warmth, -4.0, 12.0) * (0.45 + dawn * 0.55)
            } else {
                0.0
            },
            dawn,
            crickets: night * share(warmth, 10.0, 17.0),
            owl: night * (1.0 - share(warmth, 12.0, 20.0) * 0.6),
            storm: if is_storm { 1.0 } else { 0.0 },
            noise: 0.0,
            temperature_c: warmth,
        }
    }

    /// Moves every sound a part of the way to `target`.
    pub(super) fn glide(&mut self, target: &Self, amount: f32) {
        let pairs = [
            (&mut self.volume, target.volume),
            (&mut self.rain, target.rain),
            (&mut self.wind, target.wind),
            (&mut self.gusts, target.gusts),
            (&mut self.water, target.water),
            (&mut self.birds, target.birds),
            (&mut self.dawn, target.dawn),
            (&mut self.crickets, target.crickets),
            (&mut self.owl, target.owl),
            (&mut self.storm, target.storm),
            (&mut self.noise, target.noise),
            (&mut self.temperature_c, target.temperature_c),
        ];
        for (value, target) in pairs {
            *value += (target - *value) * amount;
        }
    }
}

/// Where a value lies between two others, from 0 to 1.
fn share(value: f32, from: f32, to: f32) -> f32 {
    ((value - from) / (to - from)).clamp(0.0, 1.0)
}

/// How loud rain is for each weather code.
const RAIN: [(&[u8], f32); 7] = [
    (&[51, 56], 0.16),
    (&[53, 57], 0.25),
    (&[55, 61, 66, 80], 0.38),
    (&[63, 81], 0.6),
    (&[65, 67, 82], 0.88),
    (&[95, 96], 0.65),
    (&[99], 0.9),
];

/// The weather code gives a first idea, the measured amount refines it.
fn rain(current: &CurrentConditions, category: WeatherCategory) -> f32 {
    if !matches!(category, WeatherCategory::Rain | WeatherCategory::Thunder) {
        return 0.0;
    }
    let expected = RAIN
        .iter()
        .find(|(codes, _)| codes.contains(&current.weather_code))
        .map_or(0.0, |(_, level)| *level);
    let measured = (current.precipitation_mm / 9.0).clamp(0.0, 1.0).sqrt();
    if current.precipitation_mm > 0.0 {
        f32::midpoint(expected, measured)
    } else {
        expected
    }
}

/// 1 at sunrise, 0 from three hours after it and before it.
fn dawn(bundle: &ForecastBundle) -> f32 {
    let Some(now) = bundle.local_now() else {
        return 0.0;
    };
    let sunrise = bundle
        .daily
        .iter()
        .find(|day| day.date == now.date())
        .and_then(|day| day.sunrise);
    let minutes = sunrise.map_or(6 * 60, |time| time.hour() * 60 + time.minute());
    let now = now.hour() * 60 + now.minute();
    1.0 - share(now.abs_diff(minutes) as f32, 30.0, 180.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::sample_bundle;

    fn weather(code: u8, temperature: f32, wind_kmh: f32, is_day: bool) -> Ambience {
        let mut bundle = sample_bundle();
        bundle.current.weather_code = code;
        bundle.current.temperature_2m_c = temperature;
        bundle.current.wind_speed_10m = wind_kmh;
        bundle.current.wind_gusts_10m = wind_kmh * 1.5;
        bundle.current.is_day = is_day;
        Ambience::from_bundle(&bundle)
    }

    #[test]
    fn more_rain_is_louder_and_silences_birds() {
        let levels = [0, 51, 61, 63, 65].map(|code| weather(code, 15.0, 5.0, true));
        assert!(levels.windows(2).all(|pair| pair[0].rain < pair[1].rain));
        assert!(levels.windows(2).all(|pair| pair[0].birds >= pair[1].birds));
        assert!(levels[0].birds > 0.3 && levels[4].birds <= 0.0);
    }

    #[test]
    fn the_measured_amount_refines_the_code() {
        let mut bundle = sample_bundle();
        bundle.current.weather_code = 63;
        let expected = Ambience::from_bundle(&bundle).rain;
        bundle.current.precipitation_mm = 0.2;
        assert!(Ambience::from_bundle(&bundle).rain < expected);
        bundle.current.precipitation_mm = 9.0;
        assert!(Ambience::from_bundle(&bundle).rain > expected);
    }

    #[test]
    fn days_have_birds_and_nights_have_crickets_or_owls() {
        let day = weather(1, 22.0, 5.0, true);
        assert!(day.birds > 0.3 && day.crickets <= 0.0 && day.owl <= 0.0);
        let warm = weather(1, 22.0, 5.0, false);
        assert!(warm.birds <= 0.0 && warm.crickets > 0.8);
        let cold = weather(1, 2.0, 5.0, false);
        assert!(cold.crickets <= 0.0 && cold.owl > warm.owl);
    }

    #[test]
    fn animals_hide_from_wind_and_storm() {
        assert!(weather(1, 20.0, 60.0, true).birds <= 0.0);
        assert!(weather(95, 20.0, 5.0, false).crickets <= 0.0);
        assert!(weather(95, 20.0, 5.0, true).storm > 0.9);
    }

    #[test]
    fn a_frozen_lake_is_silent() {
        assert!(weather(73, -3.0, 5.0, true).water <= 0.0);
        assert!(weather(3, 9.0, 5.0, true).water > 0.3);
    }

    #[test]
    fn birds_sing_most_at_sunrise() {
        let at = |hour: u32| {
            let mut bundle = sample_bundle();
            bundle.hourly[0].time = bundle.hourly[0].time.with_hour(hour).expect("hour");
            bundle.current.weather_code = 0;
            Ambience::from_bundle(&bundle)
        };
        assert!(at(6).dawn > at(8).dawn && at(6).birds > at(13).birds);
        assert!(at(13).dawn <= 0.0);
    }

    #[test]
    fn gliding_ends_at_the_target() {
        let target = weather(65, 20.0, 30.0, true);
        let mut air = Ambience::default();
        air.glide(&target, 0.5);
        assert!((air.rain - target.rain / 2.0).abs() < 0.001);
        for _ in 0..40 {
            air.glide(&target, 0.5);
        }
        assert!((air.temperature_c - 20.0).abs() < 0.01);
    }
}
