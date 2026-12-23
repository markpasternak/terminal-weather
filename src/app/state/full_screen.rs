//! The scene on the whole terminal, and trips through the forecast in it.

use std::borrow::Cow;

use crossterm::event::KeyCode;

use super::AppState;
use crate::domain::weather::ForecastBundle;

/// Seconds that the scene takes to open and to close.
const OPENING: f32 = 0.7;

/// Seconds without a key before the clock and the weather fade out, and until
/// they are gone.
const FADES_AFTER: f32 = 6.0;
const GONE_AFTER: f32 = 7.5;

/// Hours that pass per second while the forecast plays.
const PLAYS: f32 = 2.0;

/// How quickly the scene catches up with the hour that was asked for.
const CATCHES_UP: f32 = 5.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct FullScreen {
    open: bool,
    /// How far it has opened, from 0 to 1.
    opened: f32,
    /// Hours from now on screen, and where the trip is going.
    ahead: f32,
    target: f32,
    playing: bool,
    /// Seconds since the last key.
    idle: f32,
}

impl FullScreen {
    /// Full screen from the start, or the panels.
    #[must_use]
    pub fn new(open: bool) -> Self {
        Self {
            open,
            opened: if open { 1.0 } else { 0.0 },
            ..Self::default()
        }
    }

    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// How far the scene covers the panels, from 0 to 1.
    #[must_use]
    pub fn opened(&self) -> f32 {
        self.opened * self.opened * (3.0 - 2.0 * self.opened)
    }

    #[must_use]
    pub fn hours_ahead(&self) -> f32 {
        self.ahead
    }

    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Whether the scene shows another time than now.
    #[must_use]
    pub fn is_travelling(&self) -> bool {
        self.playing || self.target > 0.0 || self.ahead > 0.01
    }

    /// How clearly the clock and the weather show, from 0 to 1. A trip always
    /// tells its time.
    #[must_use]
    pub fn text_opacity(&self) -> f32 {
        if self.is_travelling() {
            return 1.0;
        }
        1.0 - ((self.idle - FADES_AFTER) / (GONE_AFTER - FADES_AFTER)).clamp(0.0, 1.0)
    }

    /// Whether something moves that needs a high frame rate.
    #[must_use]
    pub(super) fn is_moving(&self) -> bool {
        let is_opening = self.opened > 0.0 && self.opened < 1.0;
        is_opening || self.playing || (self.target - self.ahead).abs() > 0.01
    }

    pub(crate) fn toggle(&mut self) {
        *self = Self {
            open: !self.open,
            opened: self.opened,
            ..Self::default()
        };
    }

    /// Moves everything on by `seconds`. The trip ends after `last` hours.
    fn advance(&mut self, seconds: f32, animates: bool, last: f32) {
        self.idle += seconds;
        let step = if animates { seconds / OPENING } else { 1.0 };
        let change = if self.open { step } else { -step };
        self.opened = (self.opened + change).clamp(0.0, 1.0);

        if self.playing {
            self.target += seconds * PLAYS;
            self.playing = self.target < last;
        }
        self.target = self.target.clamp(0.0, last);
        let share = 1.0 - (-seconds * CATCHES_UP).exp();
        let rest = self.target - self.ahead;
        if animates && rest.abs() > 0.01 {
            self.ahead += rest * share;
        } else {
            self.ahead = self.target;
        }
    }

    /// Back to now, and from there or on the way there to the panels.
    fn go_back(&mut self) {
        if self.playing || self.target > 0.0 {
            self.playing = false;
            self.target = 0.0;
        } else {
            self.toggle();
        }
    }

    fn travel(&mut self, hours: f32) {
        self.playing = false;
        // Whole hours from where the trip stopped.
        self.target = (self.target + hours).round().max(0.0);
    }

    /// Starts the trip, or stops it where it is. At the end it starts anew.
    fn play(&mut self, last: f32) {
        self.playing = !self.playing;
        if self.playing && self.target >= last {
            self.target = 0.0;
        }
    }
}

impl AppState {
    /// Handles the keys that work differently in full screen.
    pub(super) fn handle_full_screen_key(&mut self, code: KeyCode) -> bool {
        if !self.full_screen.open {
            return false;
        }
        self.full_screen.idle = 0.0;
        let last = self.last_hour_ahead();
        match code {
            KeyCode::Esc | KeyCode::Enter => self.full_screen.go_back(),
            KeyCode::Char(' ') => self.full_screen.play(last),
            // Without panels there is no focus to move.
            KeyCode::Tab | KeyCode::BackTab => {}
            _ => {
                let Some(hours) = hours_for_key(code, last) else {
                    return false;
                };
                self.full_screen.travel(hours);
            }
        }
        true
    }

    pub(super) fn tick_full_screen(&mut self) {
        let animates = self.animate_ui && self.motion_mode.allows_animation();
        let last = self.last_hour_ahead();
        let seconds = self.animation_clock.dt_seconds;
        self.full_screen.advance(seconds, animates, last);
    }

    fn last_hour_ahead(&self) -> f32 {
        self.weather
            .as_ref()
            .map_or(0.0, ForecastBundle::hours_ahead)
    }

    /// The weather that the scene shows: now, or later in the forecast.
    #[must_use]
    pub fn weather_on_screen(&self) -> Option<Cow<'_, ForecastBundle>> {
        let bundle = self.weather.as_ref()?;
        let hours = self.full_screen.ahead;
        Some(if hours > 0.0 {
            Cow::Owned(bundle.ahead(hours))
        } else {
            Cow::Borrowed(bundle)
        })
    }
}

/// How far a key moves through a forecast of `last` hours.
fn hours_for_key(code: KeyCode, last: f32) -> Option<f32> {
    match code {
        KeyCode::Left => Some(-1.0),
        KeyCode::Right => Some(1.0),
        KeyCode::Home => Some(-last),
        KeyCode::End => Some(last),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> FullScreen {
        let mut full_screen = FullScreen::default();
        full_screen.toggle();
        full_screen
    }

    fn wait(full_screen: &mut FullScreen, seconds: f32) {
        let mut waited = 0.0;
        while waited < seconds {
            full_screen.advance(0.05, true, 48.0);
            waited += 0.05;
        }
    }

    #[test]
    fn it_opens_and_closes_gradually() {
        let mut full_screen = open();
        wait(&mut full_screen, 0.3);
        assert!(full_screen.opened() > 0.0 && full_screen.opened() < 1.0);
        assert!(full_screen.is_moving());
        wait(&mut full_screen, 1.0);
        assert!((full_screen.opened() - 1.0).abs() < f32::EPSILON);
        full_screen.toggle();
        assert!(!full_screen.is_open() && full_screen.opened() > 0.9);
        wait(&mut full_screen, 1.0);
        assert!(full_screen.opened() <= 0.0 && !full_screen.is_moving());
    }

    #[test]
    fn it_opens_at_once_without_motion() {
        let mut full_screen = open();
        full_screen.advance(0.05, false, 48.0);
        assert!((full_screen.opened() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_text_fades_unless_the_time_is_another() {
        let mut full_screen = open();
        assert!((full_screen.text_opacity() - 1.0).abs() < f32::EPSILON);
        wait(&mut full_screen, 9.0);
        assert!(full_screen.text_opacity() <= 0.0);
        full_screen.travel(3.0);
        assert!((full_screen.text_opacity() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn trips_move_smoothly_and_stay_in_the_forecast() {
        let mut full_screen = open();
        full_screen.travel(1.0);
        full_screen.travel(1.0);
        wait(&mut full_screen, 0.1);
        let on_the_way = full_screen.hours_ahead();
        assert!(on_the_way > 0.0 && on_the_way < 2.0);
        wait(&mut full_screen, 3.0);
        assert!((full_screen.hours_ahead() - 2.0).abs() < 0.02);
        full_screen.travel(-9.0);
        wait(&mut full_screen, 3.0);
        assert!(!full_screen.is_travelling());
        full_screen.travel(99.0);
        wait(&mut full_screen, 9.0);
        assert!((full_screen.hours_ahead() - 48.0).abs() < 0.02);
    }

    #[test]
    fn going_back_twice_closes_it_at_once() {
        let mut full_screen = open();
        full_screen.travel(20.0);
        wait(&mut full_screen, 5.0);
        full_screen.go_back();
        assert!(full_screen.is_open() && full_screen.is_travelling());
        full_screen.go_back();
        assert!(!full_screen.is_open());
    }

    #[test]
    fn playing_ends_with_the_forecast_and_starts_again() {
        let mut full_screen = open();
        full_screen.play(48.0);
        wait(&mut full_screen, 5.0);
        assert!(full_screen.is_playing());
        assert!((full_screen.hours_ahead() - 9.6).abs() < 1.0);
        wait(&mut full_screen, 40.0);
        assert!(!full_screen.is_playing() && full_screen.is_travelling());
        full_screen.play(48.0);
        wait(&mut full_screen, 1.5);
        assert!(full_screen.hours_ahead() < 6.0);
        full_screen.play(48.0);
        assert!(!full_screen.is_playing());
    }

    #[tokio::test]
    async fn full_command_toggles_full_screen() {
        let mut state = AppState::new(&crate::test_support::state_test_cli());
        let (tx, _rx) = tokio::sync::mpsc::channel(2);
        let cli = crate::test_support::state_test_cli();
        for is_open in [true, false] {
            state.command_bar.buffer = ":full".to_string();
            state.execute_command_bar(&tx, &cli).await;
            assert_eq!(state.full_screen.is_open(), is_open);
        }
    }
}
