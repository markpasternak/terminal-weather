//! How high the sun and the moon stand over one day at one place.

use chrono::{Datelike, NaiveDate, Timelike};

use crate::domain::weather::{ForecastBundle, Location};
use crate::ui::widgets::landmark::{moon::moon_phase, vista::model::known_sun_times};

/// Angle between the equator and the plane of the earth's orbit, in degrees.
const TILT: f32 = 23.44;

/// Days from one new moon to the next.
const MONTH: f32 = 29.53;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Orbits {
    /// In radians, like the declination.
    latitude: f32,
    /// Hour at which the sun is highest.
    pub noon: f32,
    /// Longitude of the sun on the ecliptic, in degrees.
    season: f32,
    /// Moon phase at noon: 0 is new, 0.5 full.
    pub phase: f32,
}

impl Orbits {
    pub(super) fn new(bundle: &ForecastBundle, date: NaiveDate) -> Self {
        Self::at(
            bundle.location.latitude,
            solar_noon(bundle, date),
            season(date),
            moon_phase(date),
        )
    }

    /// The orbits over a place without a forecast, with hours in UTC.
    #[allow(clippy::cast_possible_truncation)]
    pub(super) fn over(location: &Location, date: NaiveDate) -> Self {
        let noon = 12.0 - location.longitude as f32 / 15.0;
        Self::at(location.latitude, noon, season(date), moon_phase(date))
    }

    #[allow(clippy::cast_possible_truncation)]
    fn at(latitude: f64, noon: f32, season: f32, phase: f32) -> Self {
        Self {
            latitude: latitude.to_radians() as f32,
            noon,
            season,
            phase,
        }
    }

    /// Height of the sun above the horizon in degrees.
    pub(super) fn sun(&self, hour: f32) -> f32 {
        self.height(self.season, (hour - self.noon) * 15.0)
    }

    /// Height of the moon. It trails the sun by its phase and is never more than
    /// five degrees from where this puts it.
    pub(super) fn moon(&self, hour: f32) -> f32 {
        let behind = (self.phase + (hour - self.noon) / 24.0 / MONTH) * 360.0;
        self.height(self.season + behind, (hour - self.noon) * 15.0 - behind)
    }

    fn height(&self, longitude: f32, hour_angle: f32) -> f32 {
        let declination = (TILT.to_radians().sin() * longitude.to_radians().sin()).asin();
        let up = self.latitude.sin() * declination.sin()
            + self.latitude.cos() * declination.cos() * hour_angle.to_radians().cos();
        up.asin().to_degrees()
    }
}

/// Where the sun is on its yearly round, in degrees from the spring equinox.
#[allow(clippy::cast_precision_loss)]
fn season(date: NaiveDate) -> f32 {
    (date.ordinal() as f32 - 80.0) / 365.25 * 360.0
}

/// Halfway from sunrise to sunset. In polar day and night there are none, so the
/// longitude has to do.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn solar_noon(bundle: &ForecastBundle, date: NaiveDate) -> f32 {
    if let Some([sunrise, sunset]) = known_sun_times(bundle, date) {
        return f32::midpoint(sunrise, sunset);
    }
    let fetched = bundle.fetched_at.hour() as f32;
    let ahead = bundle
        .hourly
        .first()
        .map_or(0.0, |hour| hour.time.hour() as f32 - fetched);
    (12.0 + ahead - bundle.location.longitude as f32 / 15.0).rem_euclid(24.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPRING: f32 = 0.0;
    const SUMMER: f32 = 90.0;
    const WINTER: f32 = 270.0;

    fn near(value: f32, expected: f32) -> bool {
        (value - expected).abs() < 0.5
    }

    #[test]
    fn sun_height_follows_season_and_latitude() {
        assert!(near(Orbits::at(0.0, 12.0, SPRING, 0.0).sun(12.0), 90.0));
        assert!(near(Orbits::at(0.0, 12.0, SPRING, 0.0).sun(6.0), 0.0));
        // Stockholm at midsummer and midwinter.
        assert!(near(Orbits::at(59.3, 13.0, SUMMER, 0.0).sun(13.0), 54.1));
        assert!(near(Orbits::at(59.3, 12.0, WINTER, 0.0).sun(12.0), 7.3));
        // Seasons are swapped in the south.
        assert!(near(Orbits::at(-59.3, 12.0, WINTER, 0.0).sun(12.0), 54.1));
    }

    #[test]
    fn the_midnight_sun_never_sets() {
        let tromso = Orbits::at(69.6, 12.7, SUMMER, 0.0);
        assert!((0..24_u8).all(|hour| tromso.sun(f32::from(hour)) > 0.0));
    }

    #[test]
    fn full_moon_is_up_while_the_sun_is_down() {
        let night = Orbits::at(59.3, 12.0, WINTER, 0.5);
        assert!(night.sun(0.0) < -40.0);
        // Near the winter solstice a full moon rides as high as the summer sun.
        assert!(near(night.moon(24.0), 53.0) || night.moon(24.0) > 50.0);
        let new = Orbits::at(59.3, 12.0, WINTER, 0.0);
        assert!((new.moon(12.0) - new.sun(12.0)).abs() < 0.01);
    }

    #[test]
    fn noon_comes_from_the_forecast_or_the_longitude() {
        let mut bundle = crate::test_support::sample_bundle();
        let date = bundle.daily[0].date;
        bundle.daily[0].sunrise = date.and_hms_opt(7, 0, 0);
        bundle.daily[0].sunset = date.and_hms_opt(16, 0, 0);
        assert!(near(solar_noon(&bundle, date), 11.5));

        bundle.daily[0].sunrise = None;
        bundle.location.longitude = 30.0;
        let clock = bundle.hourly[0].time.hour() as f32 - bundle.fetched_at.hour() as f32;
        let expected = (10.0 + clock).rem_euclid(24.0);
        assert!(near(solar_noon(&bundle, date), expected));
    }
}
