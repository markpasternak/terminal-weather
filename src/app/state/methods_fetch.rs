use super::*;
use std::future::Future;

impl AppState {
    pub(crate) async fn start_fetch(
        &mut self,
        tx: &mpsc::Sender<AppEvent>,
        cli: &Cli,
    ) -> Result<()> {
        if self.fetch_blocked() {
            return Ok(());
        }
        tx.send(AppEvent::FetchStarted).await?;
        if let Some(location) = self.selected_location.clone() {
            self.refresh_location(tx, location);
        } else if let (Some(lat), Some(lon)) = (cli.lat, cli.lon) {
            self.start_coords_lookup(tx, lat, lon);
        } else if Self::should_auto_lookup(cli) {
            self.start_auto_location_lookup(tx, cli.country_code.clone());
        } else {
            self.start_city_lookup(tx, cli.default_city(), cli.country_code.clone());
        }
        Ok(())
    }

    fn fetch_blocked(&self) -> bool {
        self.fetch_in_flight || self.mode == AppMode::SelectingLocation
    }

    fn should_auto_lookup(cli: &Cli) -> bool {
        cli.city.is_none() && cli.lat.is_none()
    }

    /// Runs `lookup` in the background as the only active one.
    ///
    /// Starting a new lookup cancels the previous one, so a slow answer to an
    /// old request can never replace what the user asked for since.
    fn spawn_lookup(&mut self, lookup: impl Future<Output = ()> + Send + 'static) {
        self.cancel_lookup();
        self.active_lookup = Some(tokio::spawn(lookup).abort_handle());
    }

    pub(crate) fn cancel_lookup(&mut self) {
        if let Some(superseded) = self.active_lookup.take() {
            superseded.abort();
        }
    }

    /// Fetches the forecast for a saved location. One saved as bare coordinates
    /// gets another chance to find its place name first.
    fn refresh_location(&mut self, tx: &mpsc::Sender<AppEvent>, location: Location) {
        if !is_coordinate_label(&location) {
            self.fetch_forecast(tx, location);
            return;
        }
        let client = self.forecast_client();
        let tx = tx.clone();
        self.spawn_lookup(async move {
            let named = match GeocodeClient::new() {
                Ok(geocoder) => reverse_resolve_name(&geocoder, &location).await,
                Err(_) => None,
            };
            let event = match named {
                Some(named) => AppEvent::GeocodeResolved(GeocodeResolution::Selected(named)),
                None => forecast_event(client, location).await,
            };
            let _ = tx.send(event).await;
        });
    }

    fn start_coords_lookup(&mut self, tx: &mpsc::Sender<AppEvent>, lat: f64, lon: f64) {
        let tx = tx.clone();
        self.spawn_lookup(async move {
            let location = Location::from_coords(lat, lon);
            let named = match GeocodeClient::new() {
                Ok(geocoder) => reverse_resolve_name(&geocoder, &location).await,
                Err(_) => None,
            };
            let resolution = GeocodeResolution::Selected(named.unwrap_or(location));
            let _ = tx.send(AppEvent::GeocodeResolved(resolution)).await;
        });
    }

    pub(crate) fn start_auto_location_lookup(
        &mut self,
        tx: &mpsc::Sender<AppEvent>,
        country_code: Option<String>,
    ) {
        self.loading_message = "Detecting location...".to_string();
        let tx = tx.clone();
        self.spawn_lookup(async move {
            if let Some(location) = crate::data::geoip::detect_location().await {
                let resolution = GeocodeResolution::Selected(location);
                let _ = tx.send(AppEvent::GeocodeResolved(resolution)).await;
                return;
            }
            let fallback = city_event("Stockholm".to_string(), country_code).await;
            // The notice goes last because switching location clears it. Both slots
            // are reserved first: handling the fallback cancels this lookup.
            if let (Ok(first), Ok(second)) = (tx.reserve().await, tx.reserve().await) {
                first.send(fallback);
                second.send(AppEvent::AutoLocateFailed);
            }
        });
    }

    pub(crate) fn start_city_lookup(
        &mut self,
        tx: &mpsc::Sender<AppEvent>,
        city: String,
        country_code: Option<String>,
    ) {
        let tx = tx.clone();
        self.spawn_lookup(async move {
            let _ = tx.send(city_event(city, country_code).await).await;
        });
    }

    pub(crate) fn fetch_forecast(&mut self, tx: &mpsc::Sender<AppEvent>, location: Location) {
        let client = self.forecast_client();
        let tx = tx.clone();
        self.spawn_lookup(async move {
            let _ = tx.send(forecast_event(client, location).await).await;
        });
    }

    /// Returns the shared client. Reusing it keeps connections open between
    /// fetches, which makes switching cities faster.
    fn forecast_client(&mut self) -> Result<ForecastClient> {
        if let Some(client) = &self.forecast_client {
            return Ok(client.clone());
        }
        let client = self.build_forecast_client()?;
        self.forecast_client = Some(client.clone());
        Ok(client)
    }

    fn build_forecast_client(&self) -> Result<ForecastClient> {
        ForecastClient::from_overrides(
            self.forecast_url_override.as_deref(),
            self.air_quality_url_override.as_deref(),
        )
    }

    pub(crate) async fn handle_demo_action(
        &mut self,
        action: DemoAction,
        tx: &mpsc::Sender<AppEvent>,
    ) -> Result<()> {
        if matches!(action, DemoAction::Quit) {
            tx.send(AppEvent::Quit).await?;
            return Ok(());
        }
        self.apply_demo_action(action, tx);
        Ok(())
    }

    fn apply_demo_action(&mut self, action: DemoAction, tx: &mpsc::Sender<AppEvent>) {
        match action {
            DemoAction::OpenCityPicker(query) => self.demo_open_city_picker(&query),
            DemoAction::SwitchCity(location) => self.demo_switch_city(tx, location),
            DemoAction::OpenSettings => self.demo_open_settings(),
            DemoAction::SetHeroVisual(visual) => self.demo_set_hero_visual(visual),
            DemoAction::SetTheme(theme) => self.demo_set_theme(theme),
            DemoAction::CloseSettings => self.settings_open = false,
            DemoAction::Quit => {}
        }
    }

    pub(crate) fn demo_open_city_picker(&mut self, query: &str) {
        self.settings_open = false;
        self.city_picker_open = true;
        self.city_query.clear();
        self.city_query.push_str(query);
        self.city_history_selected = 0;
        self.city_status = Some(format!("Demo: search for {query}"));
    }

    pub(crate) fn demo_switch_city(&mut self, tx: &mpsc::Sender<AppEvent>, location: Location) {
        self.settings_open = false;
        self.city_picker_open = true;
        self.city_status = Some(format!("Demo: selected {}", location.display_name()));
        self.city_query.clear();
        self.city_picker_open = false;
        self.switch_to_location(tx, location);
    }

    pub(crate) fn demo_open_settings(&mut self) {
        self.city_picker_open = false;
        self.settings_open = true;
        self.settings_selected = SettingsSelection::HeroVisual;
    }

    pub(crate) fn demo_set_hero_visual(&mut self, visual: HeroVisualArg) {
        self.settings_open = true;
        self.settings_selected = SettingsSelection::HeroVisual;
        if self.settings.hero_visual != visual {
            self.settings.hero_visual = visual;
            self.apply_runtime_settings();
            self.persist_settings();
        }
    }

    pub(crate) fn demo_set_theme(&mut self, theme: ThemeArg) {
        self.settings_open = true;
        self.settings_selected = SettingsSelection::Theme;
        if self.settings.theme != theme {
            self.settings.theme = theme;
            self.apply_runtime_settings();
            self.persist_settings();
        }
    }
}

async fn reverse_resolve_name(geocoder: &GeocodeClient, location: &Location) -> Option<Location> {
    geocoder
        .reverse_resolve(location.latitude, location.longitude)
        .await
        .ok()
        .flatten()
}

fn is_coordinate_label(location: &Location) -> bool {
    location.name.trim() == format!("{:.4}, {:.4}", location.latitude, location.longitude)
}

async fn city_event(city: String, country_code: Option<String>) -> AppEvent {
    let resolution = match GeocodeClient::new() {
        Ok(geocoder) => geocoder.resolve(city, country_code).await,
        Err(err) => Err(err),
    };
    resolution.map_or_else(
        |err| AppEvent::FetchFailed(err.to_string()),
        AppEvent::GeocodeResolved,
    )
}

async fn forecast_event(client: Result<ForecastClient>, location: Location) -> AppEvent {
    let forecast = match client {
        Ok(client) => client.fetch(location).await,
        Err(err) => Err(err),
    };
    forecast.map_or_else(
        |err| AppEvent::FetchFailed(err.to_string()),
        AppEvent::FetchSucceeded,
    )
}

#[cfg(test)]
mod tests;
