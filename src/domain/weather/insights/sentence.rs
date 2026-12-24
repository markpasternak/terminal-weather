//! The coming day in one plain sentence: the rain or snow that is on its way, or
//! how the sky changes while it stays dry.

use chrono::{Duration, NaiveDateTime};

use super::super::{
    CurrentConditions, ForecastBundle, HourlyForecast, WeatherCategory, weather_code_to_category,
};

/// How far it looks ahead, counting the current hour.
const HOURS: usize = 24;
/// The least that a forecast can hold, apart from nothing.
const WET_MM: f32 = 0.1;
/// Dry breaks up to this many hours belong to the rain around them.
const LONGEST_BREAK: usize = 2;

/// What the next hours bring.
#[derive(Debug, Clone, PartialEq)]
pub struct ComingDay {
    pub sentence: String,
    /// The first rain or snow, if any comes.
    pub wet: Option<WetSpell>,
    /// All the rain and snow of these hours, as water.
    pub total_mm: f32,
}

/// A stretch of hours with rain or snow.
#[derive(Debug, Clone, PartialEq)]
pub struct WetSpell {
    pub from: NaiveDateTime,
    pub to: NaiveDateTime,
    kind: Kind,
    /// The water of its wettest hour in millimetres.
    peak: f32,
    has_breaks: bool,
    starts_now: bool,
    /// It goes on for longer than the forecast looks ahead.
    is_open: bool,
}

/// From mild to serious.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Drizzle,
    Showers,
    Rain,
    SnowShowers,
    Snow,
    FreezingRain,
    Thunder,
}

impl WetSpell {
    #[must_use]
    pub fn is_snow(&self) -> bool {
        matches!(self.kind, Kind::Snow | Kind::SnowShowers)
    }
}

/// `None` if the forecast has too few hours to say anything.
#[must_use]
pub fn coming_day(bundle: &ForecastBundle) -> Option<ComingDay> {
    let hours = &bundle.hourly[..bundle.hourly.len().min(HOURS)];
    if hours.len() < 2 {
        return None;
    }
    let spells = wet_spells(hours, &bundle.current);
    let sentence = match spells.as_slice() {
        [] => dry_sentence(hours, &bundle.current),
        [first, rest @ ..] => wet_sentence(first, rest.first(), hours.len()),
    };
    Some(ComingDay {
        sentence,
        wet: spells.into_iter().next(),
        total_mm: hours.iter().map(water).sum(),
    })
}

fn water(hour: &HourlyForecast) -> f32 {
    hour.precipitation_mm.unwrap_or(0.0).max(0.0)
}

fn wet_spells(hours: &[HourlyForecast], current: &CurrentConditions) -> Vec<WetSpell> {
    let is_wet = |index: usize| {
        let hour = &hours[index];
        let falls_now = index == 0 && kind_of_code(current.weather_code).is_some();
        falls_now || water(hour) >= WET_MM || hour.weather_code.and_then(kind_of_code).is_some()
    };
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for index in (0..hours.len()).filter(|index| is_wet(*index)) {
        match groups.last_mut() {
            Some(group) if index - group[group.len() - 1] <= LONGEST_BREAK + 1 => group.push(index),
            _ => groups.push(vec![index]),
        }
    }
    groups
        .iter()
        .map(|group| wet_spell(hours, group, current))
        .collect()
}

fn wet_spell(hours: &[HourlyForecast], group: &[usize], current: &CurrentConditions) -> WetSpell {
    let (first, last) = (group[0], group[group.len() - 1]);
    let (kind, peak) = kind_of(hours, group, current);
    WetSpell {
        from: hours[first].time,
        to: hours[last].time + Duration::hours(1),
        kind,
        peak,
        has_breaks: last - first + 1 > group.len(),
        starts_now: first == 0,
        is_open: last + 1 == hours.len(),
    }
}

/// What a spell is called after, and how strong it gets: its wettest hour, or
/// thunder or ice if there is any.
fn kind_of(hours: &[HourlyForecast], group: &[usize], current: &CurrentConditions) -> (Kind, f32) {
    let kind = |index: usize| {
        let hour = &hours[index];
        let now = (index == 0).then_some(current.weather_code);
        let code = [hour.weather_code, now].into_iter().flatten();
        let freezes = hour.temperature_2m_c.is_some_and(|celsius| celsius <= 0.0);
        let unnamed = match water(hour) {
            _ if freezes => Kind::Snow,
            1.0.. => Kind::Rain,
            _ => Kind::Drizzle,
        };
        code.filter_map(kind_of_code).max().unwrap_or(unnamed)
    };
    let amount = |index: &&usize| water(&hours[**index]);
    let wettest = group.iter().max_by(|a, b| {
        let by_amount = amount(a).total_cmp(&amount(b));
        by_amount.then_with(|| kind(**a).cmp(&kind(**b)))
    });
    let serious = group
        .iter()
        .map(|index| kind(*index))
        .filter(|kind| *kind >= Kind::FreezingRain)
        .max();
    let peak = wettest.map_or(0.0, |index| water(&hours[*index]));
    let usual = wettest.map_or(Kind::Drizzle, |index| kind(*index));
    (serious.unwrap_or(usual), peak)
}

fn kind_of_code(code: u8) -> Option<Kind> {
    match code {
        51 | 53 | 55 => Some(Kind::Drizzle),
        61 | 63 | 65 => Some(Kind::Rain),
        80..=82 => Some(Kind::Showers),
        71 | 73 | 75 | 77 => Some(Kind::Snow),
        85 | 86 => Some(Kind::SnowShowers),
        56 | 57 | 66 | 67 => Some(Kind::FreezingRain),
        95 | 96 | 99 => Some(Kind::Thunder),
        _ => None,
    }
}

impl Kind {
    /// `peak` is the water of the wettest hour in millimetres.
    fn name(self, peak: f32) -> &'static str {
        let (names, heavy_from) = match self {
            Self::Drizzle => (["Light drizzle", "Drizzle", "Drizzle"], 4.0),
            Self::Rain => (["Light rain", "Rain", "Heavy rain"], 4.0),
            Self::Showers => (["Showers", "Showers", "Heavy showers"], 4.0),
            Self::Snow => (["Light snow", "Snow", "Heavy snow"], 2.0),
            Self::SnowShowers => (["Snow showers"; 3], 2.0),
            Self::FreezingRain => (["Freezing rain"; 3], 4.0),
            Self::Thunder => (["Thunderstorms"; 3], 4.0),
        };
        names[usize::from(peak >= 0.5) + usize::from(peak >= heavy_from)]
    }
}

fn wet_sentence(spell: &WetSpell, next: Option<&WetSpell>, hours: usize) -> String {
    let times = if spell.has_breaks { " at times" } else { "" };
    let what = format!("{}{times}", spell.kind.name(spell.peak));
    let (from, to) = (clock(spell.from), clock(spell.to));
    match (spell.starts_now, spell.is_open, next) {
        (true, true, _) => format!("{what} for the next {hours} hours."),
        (true, false, None) => format!("{what} until {to}, then dry."),
        (true, false, Some(next)) => {
            format!("{what} until {to}, then dry until {}.", clock(next.from))
        }
        (false, true, _) => format!("Dry until {from}, then {}.", what.to_lowercase()),
        (false, false, None) => format!("{what} from {from} to {to}."),
        (false, false, Some(next)) => {
            format!(
                "{what} from {from} to {to}, again from {}.",
                clock(next.from)
            )
        }
    }
}

fn dry_sentence(hours: &[HourlyForecast], current: &CurrentConditions) -> String {
    let now = weather_code_to_category(current.weather_code);
    let sky = |hour: &HourlyForecast| hour.weather_code.map_or(now, weather_code_to_category);
    // A single hour that differs is not worth a word.
    let change = hours[1..].windows(2).find_map(|pair| {
        let to = sky(&pair[0]);
        (to != now && to == sky(&pair[1])).then(|| (clock(pair[0].time), to))
    });
    let Some((from, to)) = change else {
        return steady_sentence(now, hours.len());
    };
    match (now, to) {
        (WeatherCategory::Fog, _) => {
            let looks = looks(to).map_or_else(String::new, |looks| format!(" and {looks}"));
            format!("Fog until {from}, then dry{looks}.")
        }
        (_, WeatherCategory::Clear) => format!("Dry, with clear skies from {from}."),
        (_, WeatherCategory::Fog) => format!("Dry, with fog from {from}."),
        _ => format!("Dry, with clouds from {from}."),
    }
}

/// Dry weather that stays as it is.
fn steady_sentence(sky: WeatherCategory, hours: usize) -> String {
    if sky == WeatherCategory::Fog {
        return format!("Fog for the next {hours} hours.");
    }
    let looks = looks(sky).map_or_else(String::new, |looks| format!(" and {looks}"));
    format!("Dry{looks} for the next {hours} hours.")
}

fn looks(sky: WeatherCategory) -> Option<&'static str> {
    match sky {
        WeatherCategory::Clear => Some("clear"),
        WeatherCategory::Cloudy => Some("cloudy"),
        _ => None,
    }
}

fn clock(time: NaiveDateTime) -> String {
    time.format("%H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sample_bundle, sample_hourly};

    /// A day from 10:00 that is overcast, apart from the given hours.
    fn day(now: u8, changes: &[(usize, u8, f32)]) -> ForecastBundle {
        let mut bundle = sample_bundle();
        bundle.current.weather_code = now;
        bundle.hourly = (0..30_i64)
            .map(|index| {
                let mut hour = sample_hourly();
                hour.time += Duration::hours(index);
                hour
            })
            .collect();
        for (index, code, water) in changes {
            bundle.hourly[*index].weather_code = Some(*code);
            bundle.hourly[*index].precipitation_mm = Some(*water);
        }
        bundle
    }

    fn sentence(now: u8, changes: &[(usize, u8, f32)]) -> String {
        let coming = coming_day(&day(now, changes)).expect("enough hours");
        coming.sentence
    }

    fn stretch(hours: std::ops::Range<usize>, code: u8, water: f32) -> Vec<(usize, u8, f32)> {
        hours.map(|index| (index, code, water)).collect()
    }

    #[test]
    fn drizzle_counts_even_if_a_gauge_would_hardly_notice() {
        assert_eq!(
            sentence(3, &[(0, 51, 0.1), (2, 51, 0.1), (13, 51, 0.1)]),
            "Light drizzle at times until 13:00, then dry until 23:00."
        );
        assert_eq!(
            sentence(3, &[(4, 3, 0.1)]),
            "Light drizzle from 14:00 to 15:00."
        );
    }

    #[test]
    fn rain_has_a_beginning_and_an_end() {
        let rain = stretch(4..9, 65, 5.0);
        assert_eq!(sentence(3, &rain), "Heavy rain from 14:00 to 19:00.");
        let twice = [rain, stretch(14..16, 61, 1.0)].concat();
        assert_eq!(
            sentence(3, &twice),
            "Heavy rain from 14:00 to 19:00, again from 00:00."
        );
        assert_eq!(
            sentence(61, &stretch(0..3, 61, 1.0)),
            "Rain until 13:00, then dry."
        );
    }

    #[test]
    fn rain_without_an_end_says_so() {
        assert_eq!(
            sentence(73, &stretch(0..24, 73, 1.0)),
            "Snow for the next 24 hours."
        );
        assert_eq!(
            sentence(3, &stretch(20..30, 80, 1.0)),
            "Dry until 06:00, then showers."
        );
    }

    #[test]
    fn what_falls_now_counts_before_the_forecast_does() {
        assert_eq!(sentence(61, &[]), "Light rain until 11:00, then dry.");
    }

    #[test]
    fn thunder_and_ice_give_a_spell_its_name() {
        let mut hours = stretch(4..9, 63, 3.0);
        hours[4] = (8, 95, 0.2);
        assert_eq!(sentence(3, &hours), "Thunderstorms from 14:00 to 19:00.");
        hours[4] = (8, 66, 0.2);
        assert_eq!(sentence(3, &hours), "Freezing rain from 14:00 to 19:00.");
    }

    #[test]
    fn dry_days_tell_how_the_sky_changes() {
        assert_eq!(sentence(3, &[]), "Dry and cloudy for the next 24 hours.");
        assert_eq!(sentence(0, &[]), "Dry, with clouds from 11:00.");
        assert_eq!(sentence(45, &[]), "Fog until 11:00, then dry and cloudy.");
        assert_eq!(
            sentence(3, &stretch(5..30, 0, 0.0)),
            "Dry, with clear skies from 15:00."
        );
        assert_eq!(
            sentence(3, &stretch(17..19, 45, 0.0)),
            "Dry, with fog from 03:00."
        );
        assert_eq!(
            sentence(3, &[(5, 0, 0.0)]),
            "Dry and cloudy for the next 24 hours."
        );
        assert_eq!(
            sentence(45, &stretch(0..30, 45, 0.0)),
            "Fog for the next 24 hours."
        );
    }

    #[test]
    fn the_total_covers_one_day() {
        let coming = coming_day(&day(61, &stretch(0..30, 61, 0.5))).expect("enough hours");
        assert!((coming.total_mm - 12.0).abs() < 0.01);
        assert_eq!(
            coming.wet.map(|spell| spell.from),
            Some(sample_hourly().time)
        );
        assert_eq!(coming_day(&sample_bundle()), None);
    }
}
