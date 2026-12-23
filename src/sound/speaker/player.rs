//! Plays on Linux and its relatives, through the programs that come with their
//! sound systems.

use std::{
    io::Write,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};

use super::{Speaker, Synth};

pub(super) const MISSING: &str =
    "No sound: this needs aplay (alsa-utils), pacat (pulseaudio-utils) or pw-cat (pipewire)";

const RATE: u16 = 48_000;

/// Frames written at once: a fiftieth of a second.
const FRAMES: usize = 960;

/// A program that stops earlier than this cannot play here.
const WORKS_AFTER: Duration = Duration::from_secs(3);

/// Programs that play samples from their standard input, the best ones first.
const PLAYERS: [(&str, &str); 4] = [
    (
        "pacat",
        "--playback --raw --format=s16le --rate=48000 --channels=2 --latency-msec=120 \
         --client-name=terminal-weather --stream-name=weather",
    ),
    (
        "pw-cat",
        "--playback --raw --format=s16 --rate=48000 --channels=2 -",
    ),
    (
        "aplay",
        "-q -t raw -f S16_LE -r 48000 -c 2 --buffer-time=200000 -",
    ),
    ("play", "-q -t raw -r 48000 -e signed -b 16 -c 2 -"),
];

pub(super) struct Output {
    shared: Arc<Shared>,
    writer: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Shared {
    is_over: AtomicBool,
    has_failed: AtomicBool,
    program: Mutex<Option<Child>>,
}

impl Shared {
    fn program(&self) -> MutexGuard<'_, Option<Child>> {
        self.program.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Acquire)
    }

    /// Starts a program, unless everything is over.
    fn run(&self, name: &str, arguments: &str) -> Option<ChildStdin> {
        let mut program = self.program();
        if self.is_over() {
            return None;
        }
        let mut child = Command::new(name)
            .args(arguments.split_whitespace())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let input = child.stdin.take();
        *program = Some(child);
        input
    }

    /// Ends the program and waits until it is gone.
    fn end_program(&self) {
        if let Some(mut child) = self.program().take() {
            // It may have ended by itself, then there is nothing to do.
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Output {
    pub(super) fn start(synth: impl FnOnce(f32) -> Synth) -> Result<Self> {
        Self::with_players(synth(f32::from(RATE)), &PLAYERS)
    }

    fn with_players(mut synth: Synth, players: &'static [(&str, &str)]) -> Result<Self> {
        let shared = Arc::new(Shared::default());
        let for_writer = Arc::clone(&shared);
        let writer = std::thread::Builder::new()
            .name("sound".to_string())
            .spawn(move || {
                play_with_any(&for_writer, &mut synth, players);
                for_writer.has_failed.store(true, Ordering::Release);
            })
            .context("start the sound thread")?;
        Ok(Self {
            shared,
            writer: Some(writer),
        })
    }
}

impl Speaker for Output {
    fn has_failed(&self) -> bool {
        self.shared.has_failed.load(Ordering::Acquire)
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.shared.is_over.store(true, Ordering::Release);
        // A full pipe holds the writer up until the program is gone.
        self.shared.end_program();
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

/// Plays with the first program that works. Returns when none does.
fn play_with_any(shared: &Shared, synth: &mut Synth, players: &[(&str, &str)]) {
    for (name, arguments) in players {
        let Some(input) = shared.run(name, arguments) else {
            continue;
        };
        let started = Instant::now();
        feed(shared, synth, input);
        shared.end_program();
        if shared.is_over() || started.elapsed() > WORKS_AFTER {
            return;
        }
    }
}

/// Writes samples until the program or the sound ends. The program takes them as
/// fast as it plays, so this thread sleeps most of the time.
fn feed(shared: &Shared, synth: &mut Synth, mut input: ChildStdin) {
    let mut bytes = Vec::with_capacity(FRAMES * 4);
    while !shared.is_over() {
        bytes.clear();
        for _ in 0..FRAMES {
            for side in synth.next_frame() {
                bytes.extend_from_slice(&to_sample(side).to_le_bytes());
            }
        }
        if input.write_all(&bytes).is_err() {
            return;
        }
    }
}

#[allow(clippy::cast_possible_truncation)]
fn to_sample(value: f32) -> i16 {
    (value.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::{Ambience, Cue};
    use std::sync::mpsc::channel;

    fn synth() -> Synth {
        let (sender, cues) = channel();
        let air = Ambience {
            volume: 1.0,
            rain: 1.0,
            ..Ambience::default()
        };
        sender.send(Cue::Air(air)).expect("send");
        Synth::new(f32::from(RATE), 1, cues)
    }

    fn wait_for(output: &Output, has_failed: bool) {
        let start = Instant::now();
        while output.has_failed() != has_failed {
            assert!(start.elapsed() < Duration::from_secs(5), "{has_failed}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn samples_cover_the_whole_range() {
        assert_eq!(
            [-2.0, -1.0, 0.0, 1.0].map(to_sample),
            [-32767, -32767, 0, 32767]
        );
    }

    #[test]
    fn it_fails_when_no_program_works() {
        const NONE: [(&str, &str); 2] = [("terminal-weather-no-such-player", ""), ("false", "")];
        let output = Output::with_players(synth(), &NONE).expect("start");
        wait_for(&output, true);
    }

    #[test]
    fn it_skips_programs_that_fail_and_ends_the_one_that_plays() {
        // Reads nothing, so the pipe fills up and the writer has to wait.
        const SLEEPY: [(&str, &str); 2] = [("false", ""), ("sleep", "60")];
        let output = Output::with_players(synth(), &SLEEPY).expect("start");
        let start = Instant::now();
        while output.shared.program().is_none() {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(50));
        assert!(!output.has_failed());
        let shared = Arc::clone(&output.shared);
        drop(output);
        assert!(start.elapsed() < Duration::from_secs(5));
        assert!(shared.program().is_none());
    }
}
