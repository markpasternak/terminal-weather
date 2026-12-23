use super::*;

impl AppState {
    pub(crate) fn handle_sync_event(&mut self, event: AppEvent, tx: &mpsc::Sender<AppEvent>) {
        match event {
            AppEvent::UpdateCheckFinished(status) => self.handle_update_check_finished(status),
            AppEvent::Caption(text) => self.notify(text),
            AppEvent::Quit => self.mode = AppMode::Quit,
            other => self.handle_sync_fetch_event(other, tx),
        }
    }

    fn handle_sync_fetch_event(&mut self, event: AppEvent, tx: &mpsc::Sender<AppEvent>) {
        match event {
            AppEvent::TickFrame => self.handle_tick_frame(),
            AppEvent::FetchStarted => self.handle_fetch_started(),
            AppEvent::GeocodeResolved(resolution) => self.handle_geocode_resolved(tx, resolution),
            AppEvent::AutoLocateFailed => self.auto_locate_failed = true,
            AppEvent::FetchSucceeded(bundle) => self.handle_fetch_succeeded(bundle),
            AppEvent::FetchFailed(err) => self.handle_fetch_failed(tx, &err),
            AppEvent::Bootstrap
            | AppEvent::TickRefresh
            | AppEvent::ForceRedraw
            | AppEvent::Input(_)
            | AppEvent::Caption(_)
            | AppEvent::UpdateCheckFinished(_)
            | AppEvent::Quit => {}
        }
    }

    pub(crate) async fn handle_bootstrap(
        &mut self,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) -> Result<()> {
        cli.validate()?;
        self.last_render_signature = Some(self.render_signature());
        self.sync_motion_profile();
        if cli.demo {
            self.start_demo(tx);
            return Ok(());
        }
        start_refresh_task(tx.clone(), self.refresh_interval_secs_runtime.clone());
        self.start_update_check_if_needed(tx, cli);
        self.show_saved_forecast(cli);
        self.start_fetch(tx, cli).await
    }

    /// Starts the walkthrough with the forecasts of all its places in the cache,
    /// so that it never asks the network.
    fn start_demo(&mut self, tx: &mpsc::Sender<AppEvent>) {
        for bundle in demo::forecasts().into_iter().rev() {
            self.push_recent_location(&bundle.location);
            self.forecast_cache.put((&bundle.location).into(), bundle);
        }
        demo::start_demo_task(tx.clone());
    }

    pub(crate) fn handle_tick_frame(&mut self) {
        let now = Instant::now();
        let delta = now.duration_since(self.last_frame_at);
        self.last_frame_at = now;
        self.frame_tick = self.frame_tick.saturating_add(1);
        self.animation_clock.advance(delta);

        if let Some(active_transition) = self.active_transition.as_mut() {
            active_transition.advance(self.animation_clock.dt_seconds);
            if active_transition.finished() {
                self.active_transition = None;
            }
        }

        let previous_freshness = self.refresh_meta.state;
        self.refresh_meta.state = evaluate_freshness(
            self.refresh_meta.last_success,
            self.refresh_meta.consecutive_failures,
        );
        if previous_freshness != self.refresh_meta.state && self.active_transition.is_none() {
            self.begin_transition(crate::ui::animation::SceneTransitionState::freshness_pulse(
                self.motion_mode,
            ));
        }

        self.tick_full_screen();
        self.sync_motion_profile();
        self.particles.update(
            self.weather_motion_profile,
            delta,
            self.motion_seed("hero-particles"),
        );
        self.tick_sound(delta);
        self.tick_notice(delta);
        self.last_render_signature = Some(self.render_signature());
    }

    pub(crate) async fn handle_tick_refresh(
        &mut self,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) -> Result<()> {
        if matches!(
            self.mode,
            AppMode::Ready | AppMode::Error | AppMode::Loading
        ) {
            self.follow_the_clock();
            self.start_fetch(tx, cli).await?;
        }
        Ok(())
    }

    pub(crate) fn handle_fetch_started(&mut self) {
        self.fetch_in_flight = true;
        self.loading_message = "Fetching weather...".to_string();
        if self.weather.is_none() {
            self.mode = AppMode::Loading;
        }
        self.refresh_meta.last_attempt = Some(chrono::Utc::now());
        self.refresh_meta.clear_retry();
    }

    pub(crate) fn handle_geocode_resolved(
        &mut self,
        tx: &mpsc::Sender<AppEvent>,
        resolution: GeocodeResolution,
    ) {
        match resolution {
            GeocodeResolution::Selected(location) => {
                self.switch_to_location(tx, location);
            }
            GeocodeResolution::NeedsDisambiguation(locations) => {
                self.pending_locations = locations;
                self.fetch_in_flight = false;
                self.mode = AppMode::SelectingLocation;
                self.loading_message = "Choose a location (1-5)".to_string();
                self.city_picker_open = false;
                self.city_status =
                    Some("Ambiguous results: choose a matching location".to_string());
            }
            GeocodeResolution::NotFound(city) => {
                self.fetch_in_flight = false;
                self.mode = AppMode::Error;
                self.last_error = Some(format!(
                    "No results for '{city}' - check the spelling, or press L to search again"
                ));
                self.city_status = Some(format!("No results for '{city}'"));
            }
        }
    }

    /// True for a forecast that was already queued when the user switched away.
    fn is_superseded(&self, bundle: &ForecastBundle) -> bool {
        self.selected_location
            .as_ref()
            .is_some_and(|selected| !selected.same_coordinates(&bundle.location))
    }

    /// True when `bundle` updates the city on screen, rather than replacing it.
    fn is_refresh(&self, bundle: &ForecastBundle) -> bool {
        self.mode != AppMode::Loading
            && self
                .weather
                .as_ref()
                .is_some_and(|shown| shown.location.same_coordinates(&bundle.location))
    }

    /// Keeps the hourly panel on the hour the user was reading. A cursor on the
    /// first hour means "now" and moves along with the forecast.
    pub(crate) fn hourly_position_after_refresh(&self, bundle: &ForecastBundle) -> (usize, usize) {
        let focused = self
            .weather
            .as_ref()
            .filter(|_| self.hourly_cursor > 0)
            .and_then(|shown| shown.hourly.get(self.hourly_cursor))
            .map(|hour| hour.time);
        let cursor = focused
            .and_then(|time| bundle.hourly.iter().position(|hour| hour.time == time))
            .unwrap_or(0);
        let lead = self.hourly_cursor.saturating_sub(self.hourly_offset);
        (cursor, cursor.saturating_sub(lead))
    }

    pub(crate) fn handle_fetch_succeeded(&mut self, bundle: ForecastBundle) {
        if self.is_superseded(&bundle) {
            return;
        }
        let previous_signature = self
            .last_render_signature
            .clone()
            .unwrap_or_else(|| self.render_signature());
        let had_weather = self.weather.is_some();
        if self.is_refresh(&bundle) {
            (self.hourly_cursor, self.hourly_offset) = self.hourly_position_after_refresh(&bundle);
        } else {
            self.hourly_cursor = 0;
            self.hourly_offset = 0;
            self.city_status = None;
            self.city_picker_open = false;
        }
        let location = bundle.location.clone();
        let key: LocationKey = (&location).into();
        self.forecast_cache.put(key, bundle.clone());
        self.fetch_in_flight = false;
        self.refresh_meta.mark_success(bundle.fetched_at);
        self.weather = Some(saved_forecasts::at(bundle, chrono::Utc::now()));
        self.mode = AppMode::Ready;
        self.last_error = None;
        self.backoff.reset();
        self.push_recent_location(&location);
        self.persist_settings();
        self.save_forecasts();
        if self.active_transition.is_none() {
            let transition = if had_weather {
                crate::ui::animation::SceneTransitionState::fetch_reveal(self.motion_mode)
            } else {
                crate::ui::animation::SceneTransitionState::app_ready(self.motion_mode)
            };
            self.begin_transition(transition);
        }
        self.sync_motion_profile();
        let next_signature = self.render_signature();
        if previous_signature.location_name != next_signature.location_name
            && self.active_transition.is_none()
        {
            self.begin_transition(crate::ui::animation::SceneTransitionState::city_switch(
                self.motion_mode,
            ));
        }
        self.last_render_signature = Some(next_signature);
    }

    pub(crate) fn handle_fetch_failed(&mut self, tx: &mpsc::Sender<AppEvent>, err: &str) {
        self.fetch_in_flight = false;
        self.last_error = Some(humanize_fetch_error(err));
        self.mode = AppMode::Error;
        self.city_status =
            Some("Failed to fetch weather; keeping last successful data".to_string());
        self.refresh_meta.mark_failure();
        self.refresh_meta.state = evaluate_freshness(
            self.refresh_meta.last_success,
            self.refresh_meta.consecutive_failures,
        );
        let delay = self.backoff.next_delay();
        self.refresh_meta.schedule_retry_in(delay);
        schedule_retry(tx.clone(), delay);
        self.sync_motion_profile();
        self.last_render_signature = Some(self.render_signature());
    }

    fn start_update_check_if_needed(&self, tx: &mpsc::Sender<AppEvent>, cli: &Cli) {
        if crate::update::update_check_disabled() {
            return;
        }
        let now = crate::update::now_unix_timestamp();
        if !should_schedule_update_check(cli, self.settings.last_update_check_unix, now) {
            return;
        }
        let tx = tx.clone();
        let formula_url = crate::update::formula_url();
        tokio::spawn(async move {
            let status =
                crate::update::check_for_update_with_url(env!("CARGO_PKG_VERSION"), &formula_url)
                    .await;
            let _ = tx.send(AppEvent::UpdateCheckFinished(status)).await;
        });
    }

    pub(crate) fn handle_update_check_finished(&mut self, status: crate::update::UpdateStatus) {
        self.settings.last_update_check_unix = Some(crate::update::now_unix_timestamp());
        if let crate::update::UpdateStatus::UpdateAvailable { latest } = &status {
            self.settings.last_seen_latest_version = Some(latest.clone());
        }
        self.update_status = status;
        self.persist_update_metadata_silently();
    }

    fn persist_update_metadata_silently(&self) {
        if self.demo_mode {
            return;
        }
        if let Some(path) = &self.settings_path {
            let _ = crate::app::settings::save_runtime_settings(path, &self.settings);
        }
    }
}

pub(super) fn should_schedule_update_check(
    cli: &Cli,
    last_check_unix: Option<i64>,
    now_unix: i64,
) -> bool {
    !cli.demo && !cli.one_shot && crate::update::should_check(now_unix, last_check_unix)
}

/// Failure fingerprints mapped to actionable hints, checked in order.
const FETCH_ERROR_HINTS: [(&[&str], &str); 3] = [
    (
        &[
            "error sending request",
            "request failed",
            "timed out",
            "connect",
            "dns",
        ],
        "Can't reach the weather service - check your connection",
    ),
    (
        &["parse", "decode", "payload"],
        "The weather service sent unexpected data",
    ),
    (
        &["non-success status", "too large"],
        "The weather service is having trouble",
    ),
];

/// Prefixes raw fetch-error chains with an actionable, human-readable hint.
/// The technical detail is preserved after the hint for diagnosis.
pub(super) fn humanize_fetch_error(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    FETCH_ERROR_HINTS
        .iter()
        .find(|(patterns, _)| patterns.iter().any(|pattern| lower.contains(pattern)))
        .map_or_else(|| raw.to_string(), |(_, hint)| format!("{hint} ({raw})"))
}
