//! Forecasts from earlier: they fill the screen until a new one arrives, and
//! move along with the clock while there is no network.

use chrono::{DateTime, Duration, Utc};

use super::{AppMode, AppState, LocationKey, input::plain};
use crate::{
    app::forecast_store,
    cli::Cli,
    domain::weather::{ForecastBundle, evaluate_freshness},
    ui::animation::SceneTransitionState,
};

/// From this age on, what the forecast said about now is better than what was
/// measured then.
const TOO_OLD_TO_STAND: Duration = Duration::minutes(30);

/// Hours that have to be left in a forecast to make a useful screen.
const FEWEST_HOURS: f32 = 12.0;

/// What a forecast says about `now`. Young ones stay as they are, and so do
/// those that end too soon.
pub(super) fn at(bundle: ForecastBundle, now: DateTime<Utc>) -> ForecastBundle {
    let age = now - bundle.fetched_at;
    if age < TOO_OLD_TO_STAND || !reaches(&bundle, now) {
        return bundle;
    }
    bundle.ahead(hours(age))
}

#[allow(clippy::cast_precision_loss)]
fn hours(age: Duration) -> f32 {
    age.num_minutes() as f32 / 60.0
}

fn reaches(bundle: &ForecastBundle, now: DateTime<Utc>) -> bool {
    hours(now - bundle.fetched_at) + FEWEST_HOURS <= bundle.hours_ahead()
}

impl AppState {
    pub(super) fn load_forecasts(&mut self) {
        let Some(path) = &self.settings_path else {
            return;
        };
        // The one that goes in last is the last used one.
        for bundle in forecast_store::load(path).into_iter().rev() {
            let key = LocationKey::from(&bundle.location);
            self.forecast_cache.put(key, bundle);
        }
    }

    /// Saves the forecasts of the recent places, and forgets all others.
    pub(super) fn save_forecasts(&self) {
        let Some(path) = self.settings_path.as_ref().filter(|_| !self.demo_mode) else {
            return;
        };
        let recent = &self.settings.recent_locations;
        let is_recent = |bundle: &&ForecastBundle| {
            let mut places = recent.iter().map(super::RecentLocation::to_location);
            places.any(|place| place.same_coordinates(&bundle.location))
        };
        let forecasts: Vec<&ForecastBundle> = self
            .forecast_cache
            .iter()
            .map(|(_, bundle)| bundle)
            .filter(is_recent)
            .collect();
        // They only make the next start faster, so this is not worth a message.
        let _ = forecast_store::save(path, &forecasts);
    }

    /// Shows the last forecast for the place that the app starts with.
    pub(super) fn show_saved_forecast(&mut self, cli: &Cli) {
        let now = Utc::now();
        let saved = self.forecast_cache.iter().map(|(_, bundle)| bundle);
        let mut fitting = saved.filter(|bundle| self.starts_with(bundle, cli));
        let Some(bundle) = fitting.find(|bundle| reaches(bundle, now)).cloned() else {
            return;
        };
        self.refresh_meta.last_success = Some(bundle.fetched_at);
        self.refresh_meta.state = evaluate_freshness(Some(bundle.fetched_at), 0);
        self.weather = Some(at(bundle, now));
        self.mode = AppMode::Ready;
        self.begin_transition(SceneTransitionState::app_ready(self.motion_mode));
        self.sync_motion_profile();
        self.last_render_signature = Some(self.render_signature());
    }

    /// Whether the app starts with the place of this forecast, as far as that is
    /// known without asking anybody.
    fn starts_with(&self, bundle: &ForecastBundle, cli: &Cli) -> bool {
        let place = &bundle.location;
        if let Some(selected) = &self.selected_location {
            return selected.same_coordinates(place);
        }
        if let (Some(lat), Some(lon)) = (cli.lat, cli.lon) {
            return (lat - place.latitude).abs() < 1e-6 && (lon - place.longitude).abs() < 1e-6;
        }
        let is_name = |city: &String| plain(city) == plain(&place.name);
        cli.country_code.is_none() && cli.city.as_ref().is_some_and(is_name)
    }

    /// Moves a forecast that could not be refreshed on to the current hour.
    pub(super) fn follow_the_clock(&mut self) {
        let now = Utc::now();
        let Some(shown) = &self.weather else {
            return;
        };
        if now - shown.fetched_at < TOO_OLD_TO_STAND {
            return;
        }
        let key = LocationKey::from(&shown.location);
        if let Some(bundle) = self.forecast_cache.peek(&key).cloned() {
            let moved = at(bundle, now);
            (self.hourly_cursor, self.hourly_offset) = self.hourly_position_after_refresh(&moved);
            self.weather = Some(moved);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sample_bundle, sample_hourly, state_test_cli};
    use chrono::Timelike;

    /// Two days of hours, one degree warmer each, fetched some hours ago.
    fn fetched(hours_ago: i64) -> ForecastBundle {
        let mut bundle = sample_bundle();
        bundle.fetched_at = Utc::now() - Duration::hours(hours_ago);
        let start = bundle.fetched_at.naive_utc();
        let start = start.date().and_hms_opt(start.hour(), 0, 0).expect("hour");
        bundle.hourly = (0..48_u8)
            .map(|index| {
                let mut hour = sample_hourly();
                hour.time = start + Duration::hours(i64::from(index));
                hour.temperature_2m_c = Some(f32::from(index));
                hour
            })
            .collect();
        bundle
    }

    fn with_saved(bundle: &ForecastBundle) -> AppState {
        let mut state = AppState::new(&state_test_cli());
        let key = LocationKey::from(&bundle.location);
        state.forecast_cache.put(key, bundle.clone());
        state
    }

    fn temperature(state: &AppState) -> f32 {
        let shown = state.weather.as_ref().expect("weather");
        shown.current.temperature_2m_c
    }

    #[test]
    fn it_starts_with_what_the_forecast_said_about_now() {
        let saved = fetched(5);
        let mut state = with_saved(&saved);
        state.selected_location = Some(saved.location.clone());
        state.show_saved_forecast(&state_test_cli());
        assert_eq!(state.mode, AppMode::Ready);
        assert!((5.0..=6.1).contains(&temperature(&state)));
        assert_eq!(state.refresh_meta.last_success, Some(saved.fetched_at));
        let kept = state.forecast_cache.iter().next().expect("cache").1;
        assert_eq!(kept.fetched_at, saved.fetched_at, "the original stays");
    }

    #[test]
    fn young_forecasts_stay_as_they_were_measured() {
        let saved = fetched(0);
        let shown = at(saved.clone(), saved.fetched_at + Duration::minutes(20));
        assert_eq!(shown.fetched_at, saved.fetched_at);
    }

    #[test]
    fn other_places_and_ended_forecasts_do_not_show() {
        let mut cli = state_test_cli();
        cli.city = Some("Oslo".to_string());
        let mut state = with_saved(&fetched(5));
        state.show_saved_forecast(&cli);
        assert!(state.weather.is_none());

        cli.city = Some("stockholm".to_string());
        let mut state = with_saved(&fetched(40));
        state.show_saved_forecast(&cli);
        assert!(state.weather.is_none(), "only a few hours are left of it");
        let mut state = with_saved(&fetched(5));
        state.show_saved_forecast(&cli);
        assert!(state.weather.is_some());
    }

    #[test]
    fn coordinates_find_their_forecast() {
        let saved = fetched(1);
        let mut cli = state_test_cli();
        (cli.lat, cli.lon) = (
            Some(saved.location.latitude),
            Some(saved.location.longitude),
        );
        let mut state = with_saved(&saved);
        state.show_saved_forecast(&cli);
        assert!(state.weather.is_some());
    }

    #[test]
    fn without_a_network_the_weather_follows_the_clock() {
        let saved = fetched(3);
        let mut state = with_saved(&saved);
        state.weather = Some(saved.clone());
        state.hourly_cursor = 6;
        let reading = saved.hourly[6].time;
        state.follow_the_clock();
        assert!((3.0..=4.1).contains(&temperature(&state)));
        let shown = state.weather.as_ref().expect("weather");
        assert_eq!(shown.hourly[state.hourly_cursor].time, reading);
    }

    #[test]
    fn only_recent_places_are_saved() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("settings.json");
        let saved = fetched(1);
        let mut state = with_saved(&saved);
        state.settings_path = Some(path.clone());
        state.push_recent_location(&saved.location);
        state.save_forecasts();
        assert_eq!(forecast_store::load(&path).len(), 1);
        state.clear_recent_locations();
        assert!(forecast_store::load(&path).is_empty());

        let mut next = AppState::new(&state_test_cli());
        next.settings_path = Some(path);
        state.push_recent_location(&saved.location);
        state.save_forecasts();
        next.load_forecasts();
        assert_eq!(next.forecast_cache.len(), 1);
    }
}
