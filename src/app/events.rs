#![allow(clippy::cast_precision_loss)]

use crossterm::event::{Event, EventStream};
use futures::StreamExt;
use rand::Rng;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::time::sleep;

use crate::{
    domain::weather::{ForecastBundle, GeocodeResolution},
    update::UpdateStatus,
};

#[derive(Debug)]
pub enum AppEvent {
    Bootstrap,
    TickFrame,
    TickRefresh,
    ForceRedraw,
    Input(Event),
    FetchStarted,
    GeocodeResolved(GeocodeResolution),
    AutoLocateFailed,
    FetchSucceeded(ForecastBundle),
    FetchFailed(String),
    UpdateCheckFinished(UpdateStatus),
    /// A line of text for a few seconds, from the walkthrough.
    Caption(&'static str),
    Quit,
}

pub fn spawn_input_task() -> impl futures::Stream<Item = Event> {
    EventStream::new().filter_map(|event| async move { event.ok() })
}

pub fn start_refresh_task(tx: tokio::sync::mpsc::Sender<AppEvent>, refresh_secs: Arc<AtomicU64>) {
    tokio::spawn(async move {
        loop {
            let base = refresh_secs.load(Ordering::Relaxed).max(10);
            let wait_secs = {
                let mut rng = rand::rng();
                let jitter = rng.random_range(-0.1f32..0.1f32);
                ((base as f32) * (1.0 + jitter)).max(1.0)
            };
            sleep(Duration::from_secs_f32(wait_secs)).await;
            if tx.send(AppEvent::TickRefresh).await.is_err() {
                break;
            }
        }
    });
}

pub fn schedule_retry(tx: tokio::sync::mpsc::Sender<AppEvent>, delay_secs: u64) {
    tokio::spawn(async move {
        sleep(Duration::from_secs(delay_secs.max(1))).await;
        let _ = tx.send(AppEvent::TickRefresh).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;
    use tokio::time::{Duration, timeout};

    #[tokio::test]
    async fn schedule_retry_sends_tick_refresh() {
        let (tx, mut rx) = mpsc::channel(2);
        schedule_retry(tx, 0);
        let event = timeout(Duration::from_secs(2), rx.recv())
            .await
            .expect("retry event should arrive")
            .expect("channel event");
        assert!(matches!(event, AppEvent::TickRefresh));
    }
}
