//! What the sound follows, and the keys for it.

use std::time::Duration;

use super::{AppState, cycle};
use crate::sound::{Ambience, Sound, SoundMode};

pub(super) const SOUND_OPTIONS: [SoundMode; 3] =
    [SoundMode::Off, SoundMode::Weather, SoundMode::Noise];

const VOLUME_STEP: u8 = 10;

/// Seconds that a notice stays, the last of them fading.
const NOTICE_SECONDS: f32 = 3.5;

/// A short answer to a key.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub text: String,
    seconds_left: f32,
}

impl Notice {
    fn new(text: String) -> Self {
        Self {
            text,
            seconds_left: NOTICE_SECONDS,
        }
    }

    /// How clearly it shows, from 0 to 1.
    #[must_use]
    pub fn opacity(&self) -> f32 {
        self.seconds_left.clamp(0.0, 1.0)
    }
}

impl AppState {
    pub(crate) fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice::new(text.into()));
    }

    pub(super) fn tick_notice(&mut self, delta: Duration) {
        self.notice = self.notice.take().and_then(|mut notice| {
            notice.seconds_left -= delta.as_secs_f32();
            (notice.seconds_left > 0.0).then_some(notice)
        });
    }

    pub(super) fn tick_sound(&mut self, delta: Duration) {
        let was_unavailable = self.sound.is_unavailable();
        let air = self.audible_weather();
        self.sound.update(air, delta.as_secs_f32());
        if let Some(strike) = self.particles.strike() {
            self.sound.strike(strike.id);
        }
        if self.sound.is_unavailable() && !was_unavailable {
            self.notify(Sound::missing());
        }
    }

    fn audible_weather(&self) -> Option<Ambience> {
        let mode = self.settings.sound;
        let air = self
            .weather_on_screen()
            .filter(|_| mode != SoundMode::Off)
            .map(|bundle| Ambience::from_bundle(&bundle))
            .unwrap_or_default();
        mode.mix(air, self.settings.sound_volume)
    }

    pub(super) fn command_cycle_sound(&mut self) {
        let next = cycle(&SOUND_OPTIONS, self.settings.sound, 1);
        self.set_sound(next);
    }

    pub(super) fn set_sound(&mut self, mode: SoundMode) {
        self.settings.sound = mode;
        self.persist_settings();
        self.notify_sound();
    }

    /// Changes the volume by some steps.
    pub(super) fn command_change_volume(&mut self, steps: i8) {
        self.set_volume(change_volume(self.settings.sound_volume, steps));
    }

    pub(super) fn set_volume(&mut self, volume: u8) {
        self.settings.sound_volume = volume.min(100);
        self.persist_settings();
        self.notify_sound();
    }

    fn notify_sound(&mut self) {
        let volume = self.settings.sound_volume;
        self.notify(match self.settings.sound {
            SoundMode::Off => "Sound off · M turns it on".to_string(),
            mode => format!("♪ {} · volume {volume}% · - + change it", mode.label()),
        });
    }
}

/// A volume some steps higher or lower.
pub(super) fn change_volume(volume: u8, steps: i8) -> u8 {
    let change = steps.saturating_mul(VOLUME_STEP.cast_signed());
    volume.saturating_add_signed(change).min(100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sample_bundle, state_test_cli};

    fn state() -> AppState {
        let mut state = AppState::new(&state_test_cli());
        state.weather = Some(sample_bundle());
        state
    }

    fn notice(state: &AppState) -> &str {
        state.notice.as_ref().map_or("", |notice| &notice.text)
    }

    #[test]
    fn it_is_silent_until_somebody_turns_it_on() {
        let mut state = state();
        assert_eq!(state.audible_weather(), None);
        state.command_cycle_sound();
        assert_eq!(state.settings.sound, SoundMode::Weather);
        assert!(state.audible_weather().is_some_and(|air| air.volume > 0.3));
        assert!(notice(&state).contains("volume 60%"));
        state.command_cycle_sound();
        state.command_cycle_sound();
        assert_eq!(state.settings.sound, SoundMode::Off);
        assert!(notice(&state).contains("off"));
    }

    #[test]
    fn the_volume_stays_between_silence_and_full() {
        let mut state = state();
        for _ in 0..12 {
            state.command_change_volume(1);
        }
        assert_eq!(state.settings.sound_volume, 100);
        for _ in 0..12 {
            state.command_change_volume(-1);
        }
        assert_eq!(state.settings.sound_volume, 0);
    }

    #[test]
    fn a_trip_through_the_forecast_changes_the_sound() {
        let mut state = state();
        state.settings.sound = SoundMode::Weather;
        let mut later = state.weather.clone().expect("weather").hourly[0].clone();
        later.time += chrono::Duration::hours(1);
        later.weather_code = Some(65);
        let bundle = state.weather.as_mut().expect("weather");
        bundle.hourly = vec![bundle.hourly[0].clone(), later.clone(), later];
        let now = state.audible_weather().expect("sound");
        state.full_screen = crate::app::state::FullScreen::new(true);
        assert!(state.handle_full_screen_key(crossterm::event::KeyCode::End));
        state.tick_full_screen();
        let then = state.audible_weather().expect("sound");
        assert!(now.rain <= 0.0 && then.rain > 0.5);
    }

    #[test]
    fn notices_fade_and_go() {
        let mut state = state();
        state.notify("hello");
        state.tick_notice(Duration::from_secs(1));
        assert!(state.notice.as_ref().is_some_and(|it| it.opacity() >= 1.0));
        state.tick_notice(Duration::from_secs(2));
        assert!(state.notice.as_ref().is_some_and(|it| it.opacity() < 1.0));
        state.tick_notice(Duration::from_secs(1));
        assert_eq!(state.notice, None);
    }

    #[tokio::test]
    async fn sound_commands_set_the_mode_and_the_volume() {
        let mut state = AppState::new(&crate::test_support::state_test_cli());
        let (tx, _rx) = tokio::sync::mpsc::channel(2);
        let cli = crate::test_support::state_test_cli();
        for command in [":sound noise", ":volume 30%"] {
            state.command_bar.buffer = command.to_string();
            state.execute_command_bar(&tx, &cli).await;
            assert_eq!(state.command_bar.parse_error, None);
        }
        assert_eq!(state.settings.sound, SoundMode::Noise);
        assert_eq!(state.settings.sound_volume, 30);
        for command in [":sound loud", ":volume 130", ":volume"] {
            state.command_bar.buffer = command.to_string();
            state.execute_command_bar(&tx, &cli).await;
            assert!(state.command_bar.parse_error.is_some(), "{command}");
        }
    }
}
