use std::time::Duration;

use super::{AppMode, AppState};
use crate::domain::weather::WeatherCategory;

/// Frame rate for rain and snow. A drop moves about one row per frame, so more
/// frames would not look smoother.
const FALLING_FPS: u8 = 20;
/// Frame rate for slow scenes, where motion moves a few cells per second.
const AMBIENT_FPS: u8 = 12;
/// Frame rate that keeps the sync spinner alive while motion is off.
const SPINNER_FPS: u8 = 4;
/// Frame rate with motion off: enough for clocks and freshness labels.
const IDLE_FPS: u8 = 1;

impl AppState {
    /// Time between frames for what is on screen right now.
    ///
    /// `max_fps` is reserved for fast motion, so a calm sky does not cost as
    /// much CPU as a thunderstorm.
    #[must_use]
    pub fn frame_interval(&self, max_fps: u8) -> Duration {
        Duration::from_secs(1) / u32::from(self.target_fps(max_fps).max(1))
    }

    fn target_fps(&self, max_fps: u8) -> u8 {
        if !self.animate_ui {
            return if self.fetch_in_flight {
                SPINNER_FPS
            } else {
                IDLE_FPS
            };
        }
        let is_changing = self.active_transition.is_some() || self.full_screen.is_moving();
        if is_changing || self.mode == AppMode::Loading {
            max_fps
        } else if self.has_falling_weather() {
            max_fps.min(FALLING_FPS)
        } else {
            max_fps.min(AMBIENT_FPS)
        }
    }

    fn has_falling_weather(&self) -> bool {
        self.weather_motion_profile.is_some_and(|profile| {
            matches!(
                profile.category,
                WeatherCategory::Rain | WeatherCategory::Snow | WeatherCategory::Thunder
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        test_support::{sample_bundle, state_test_cli},
        ui::animation::{MotionMode, SceneTransitionState},
    };

    fn ready_state(weather_code: u8) -> AppState {
        let mut state = AppState::new(&state_test_cli());
        let mut bundle = sample_bundle();
        bundle.current.weather_code = weather_code;
        state.mode = AppMode::Ready;
        state.animate_ui = true;
        state.weather = Some(bundle);
        state.sync_motion_profile();
        state
    }

    #[test]
    fn calm_weather_uses_the_ambient_rate() {
        for code in [0, 3, 45] {
            assert_eq!(ready_state(code).target_fps(60), AMBIENT_FPS);
        }
    }

    #[test]
    fn precipitation_is_faster_than_calm_weather() {
        for code in [63, 75, 95] {
            assert_eq!(ready_state(code).target_fps(60), FALLING_FPS);
        }
    }

    #[test]
    fn transitions_and_loading_use_the_full_rate() {
        let mut state = ready_state(0);
        state.active_transition = SceneTransitionState::city_switch(MotionMode::Cinematic);
        assert_eq!(state.target_fps(30), 30);

        state.active_transition = None;
        state.mode = AppMode::Loading;
        assert_eq!(state.target_fps(30), 30);
    }

    #[test]
    fn motion_off_idles_unless_syncing() {
        let mut state = ready_state(95);
        state.animate_ui = false;
        assert_eq!(state.frame_interval(60), Duration::from_secs(1));

        state.fetch_in_flight = true;
        assert_eq!(state.target_fps(60), SPINNER_FPS);
    }

    #[test]
    fn requested_rate_is_never_exceeded() {
        assert_eq!(ready_state(0).target_fps(8), 8);
    }
}
