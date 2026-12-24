//! The walkthrough of `--demo`: it presses keys and says what they do. The
//! weather is made up, so that every kind of it comes by, also without network.

mod weather;

use std::time::Duration;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use tokio::{sync::mpsc, time::sleep};

use super::events::AppEvent;
use crate::domain::weather::ForecastBundle;

/// The forecasts of all places, the one that the walkthrough starts with first.
pub(crate) fn forecasts() -> Vec<ForecastBundle> {
    weather::forecasts(chrono::Utc::now())
}

enum Step {
    /// Shows a line of text for a few seconds.
    Say(&'static str),
    Press(KeyCode),
    /// Presses the keys of a text, one after the other.
    Type(&'static str),
}

/// Seconds between the keys of a text.
const TYPING: f32 = 0.09;

/// What happens, and how many seconds pass before it.
const SCRIPT: &[(f32, Step)] = &[
    // The hero: landscape, painting, instruments, sun and moon.
    (1.6, Step::Say("Your terminal, as a window on the weather")),
    (3.6, Step::Say("H  paintings of weather like this")),
    (0.6, Step::Type("h")),
    (3.6, Step::Say("H  the same weather on instruments")),
    (0.6, Step::Type("h")),
    (3.4, Step::Say("H  one day of sun and moon")),
    (0.4, Step::Type("h")),
    (3.0, Step::Type("h")),
    // The hours.
    (0.6, Step::Say("← →  go through the hours")),
    (0.4, Step::Press(KeyCode::Right)),
    (0.2, Step::Press(KeyCode::Right)),
    (0.2, Step::Press(KeyCode::Right)),
    (0.2, Step::Press(KeyCode::Right)),
    (0.2, Step::Press(KeyCode::Right)),
    (0.2, Step::Press(KeyCode::Right)),
    (0.2, Step::Press(KeyCode::Right)),
    (0.2, Step::Press(KeyCode::Right)),
    (
        1.0,
        Step::Say("V  as a chart, as a table, or by part of the day"),
    ),
    (0.6, Step::Type("v")),
    (2.0, Step::Type("v")),
    (2.0, Step::Type("v")),
    // Full screen, and a night in a few seconds.
    (1.4, Step::Say("Z  full screen")),
    (0.6, Step::Type("z")),
    (3.0, Step::Say("Space  travel through the forecast")),
    (0.6, Step::Type(" ")),
    (9.0, Step::Press(KeyCode::Esc)),
    (1.8, Step::Press(KeyCode::Esc)),
    // Another place, and other weather.
    (1.4, Step::Say("L  your places, each with its sky")),
    (0.4, Step::Type("l")),
    (2.4, Step::Type("rey")),
    (0.8, Step::Press(KeyCode::Enter)),
    // Themes, from the command bar.
    (
        3.0,
        Step::Say(":  every setting by name, Tab shows it at once"),
    ),
    (0.6, Step::Type(":theme ")),
    (0.9, Step::Press(KeyCode::Tab)),
    (0.9, Step::Press(KeyCode::Tab)),
    (0.9, Step::Press(KeyCode::Tab)),
    (0.9, Step::Press(KeyCode::Tab)),
    (0.9, Step::Press(KeyCode::Tab)),
    (1.4, Step::Press(KeyCode::Esc)),
    // Snow, and a storm to end with.
    (0.6, Step::Type("l")),
    (0.6, Step::Type("sap")),
    (0.6, Step::Press(KeyCode::Enter)),
    (1.6, Step::Type("z")),
    (3.4, Step::Type("l")),
    (0.6, Step::Type("sin")),
    (0.6, Step::Press(KeyCode::Enter)),
    (1.0, Step::Say("M  turns on the sound of the weather")),
    (5.0, Step::Type("q")),
];

/// Everything that the walkthrough sends to the app, with the pause before it.
fn events() -> Vec<(f32, AppEvent)> {
    let mut events = vec![(0.0, AppEvent::FetchStarted)];
    let first = forecasts().into_iter().next();
    events.extend(first.map(|bundle| (1.8, AppEvent::FetchSucceeded(bundle))));
    for (pause, step) in SCRIPT {
        match step {
            Step::Say(text) => events.push((*pause, AppEvent::Caption(text))),
            Step::Press(code) => events.push((*pause, press(*code))),
            Step::Type(text) => {
                let pauses = std::iter::once(*pause).chain(std::iter::repeat(TYPING));
                let keys = text.chars().map(|ch| press(KeyCode::Char(ch)));
                events.extend(pauses.zip(keys));
            }
        }
    }
    events
}

fn press(code: KeyCode) -> AppEvent {
    AppEvent::Input(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
}

pub(crate) fn start_demo_task(tx: mpsc::Sender<AppEvent>) {
    tokio::spawn(async move {
        for (pause, event) in events() {
            sleep(Duration::from_secs_f32(pause)).await;
            if tx.send(event).await.is_err() {
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests;
