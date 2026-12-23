//! Plays on macOS and Windows.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use anyhow::{Context, Result, bail};
use cpal::{
    Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use super::{Speaker, Synth};

pub(super) const MISSING: &str = "No sound: there is no output device";

pub(super) struct Output {
    _stream: Stream,
    failed: Arc<AtomicBool>,
}

impl Output {
    pub(super) fn start(synth: impl FnOnce(f32) -> Synth) -> Result<Self> {
        let device = cpal::default_host()
            .default_output_device()
            .context("no sound output device")?;
        let config = device
            .default_output_config()
            .context("no format for the sound output device")?;
        let format = config.sample_format();
        let config = StreamConfig::from(config);
        let synth = synth(config.sample_rate as f32);
        match format {
            SampleFormat::F32 => Self::play::<f32>(&device, config, synth),
            SampleFormat::I16 => Self::play::<i16>(&device, config, synth),
            SampleFormat::I32 => Self::play::<i32>(&device, config, synth),
            SampleFormat::U16 => Self::play::<u16>(&device, config, synth),
            other => bail!("sound format {other} is not supported"),
        }
    }

    fn play<T: SizedSample + FromSample<f32>>(
        device: &Device,
        config: StreamConfig,
        mut synth: Synth,
    ) -> Result<Self> {
        let channels = usize::from(config.channels).max(1);
        let failed = Arc::new(AtomicBool::new(false));
        let failure = Arc::clone(&failed);
        let stream = device
            .build_output_stream(
                config,
                move |samples: &mut [T], _| {
                    for frame in samples.chunks_mut(channels) {
                        fill(frame, synth.next_frame());
                    }
                },
                move |error: cpal::Error| {
                    // The others are only hiccups.
                    let is_harmless = matches!(
                        error.kind(),
                        ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied | ErrorKind::Xrun
                    );
                    if !is_harmless {
                        failure.store(true, Ordering::Relaxed);
                    }
                },
                None,
            )
            .context("open the sound output")?;
        stream.play().context("start the sound output")?;
        Ok(Self {
            _stream: stream,
            failed,
        })
    }
}

impl Speaker for Output {
    fn has_failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}

/// Puts left and right on the first two channels. One channel gets both.
fn fill<T: SizedSample + FromSample<f32>>(frame: &mut [T], [left, right]: [f32; 2]) {
    if let [only] = frame {
        *only = T::from_sample(f32::midpoint(left, right));
        return;
    }
    let sides = [left, right].into_iter().chain(std::iter::repeat(0.0));
    for (sample, value) in frame.iter_mut().zip(sides) {
        *sample = T::from_sample(value);
    }
}
