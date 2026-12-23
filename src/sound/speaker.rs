//! The way from the synthesizer to the loudspeaker.

#[cfg(any(target_os = "macos", target_os = "windows"))]
#[path = "speaker/native.rs"]
mod backend;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[path = "speaker/player.rs"]
mod backend;

use std::sync::mpsc::Receiver;

use anyhow::Result;

use super::{Cue, Synth};

/// Something that plays until it is dropped.
pub(super) trait Speaker: Send {
    /// Whether it went silent by itself, for example with its headphones.
    fn has_failed(&self) -> bool;
}

/// What to tell when nothing can play.
pub(super) const MISSING: &str = backend::MISSING;

/// Starts to play what the cues say.
pub(super) fn start(cues: Receiver<Cue>) -> Result<Box<dyn Speaker>> {
    anyhow::ensure!(!cfg!(test), "tests are silent");
    let play = |rate| Synth::new(rate, seed(), cues);
    Ok(Box::new(backend::Output::start(play)?))
}

/// Another start sounds different.
#[allow(clippy::cast_possible_truncation)]
fn seed() -> u32 {
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    time.map_or(1, |time| time.as_millis() as u32)
}
