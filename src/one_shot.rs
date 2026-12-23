//! Non-interactive `--one-shot` mode: resolves a location, fetches a forecast,
//! and prints a styled text snapshot or machine-readable JSON to stdout. With
//! `--demo` the weather is made up, and nothing goes over the network.

use anyhow::{Context, Result};

use crate::app::demo;
use crate::cli::{Cli, ColorArg, FormatArg, IconMode};
use crate::data::forecast::ForecastClient;
use crate::data::geocode::GeocodeClient;
use crate::domain::alerts::AlertSeverity;
use crate::domain::weather::{ForecastBundle, GeocodeResolution, Location, Units};

const HOURLY_STRIP_HOURS: usize = 24;
const RAIN_CHANCE_VISIBLE_THRESHOLD: f32 = 20.0;
const MAX_ALERT_LINES: usize = 2;
const JSON_SCHEMA_VERSION: u32 = 1;

pub(crate) async fn run(cli: &Cli) -> Result<()> {
    let bundle = if cli.demo {
        made_up_forecast(cli.city.as_deref())?
    } else {
        fetch_forecast(cli).await?
    };
    let options = RenderOptions::from_cli(cli);

    match cli.format {
        FormatArg::Json => println!("{}", render_json(&bundle, &options)?),
        FormatArg::Text => print!("{}", render_text(&bundle, &options)),
    }
    Ok(())
}

async fn fetch_forecast(cli: &Cli) -> Result<ForecastBundle> {
    let geocoder = GeocodeClient::new()?;
    let location = resolve_location(cli, &geocoder).await?;
    let client = ForecastClient::from_overrides(
        cli.forecast_url.as_deref(),
        cli.air_quality_url.as_deref(),
    )?;
    client.fetch(location).await
}

/// The weather of the walkthrough, at `city` or where the walkthrough starts.
fn made_up_forecast(city: Option<&str>) -> Result<ForecastBundle> {
    let forecasts = demo::forecasts();
    let names: Vec<_> = forecasts
        .iter()
        .map(|it| it.location.name.clone())
        .collect();
    let is_wanted = |name: &str| city.is_none_or(|city| name.eq_ignore_ascii_case(city.trim()));
    forecasts
        .into_iter()
        .find(|bundle| is_wanted(&bundle.location.name))
        .with_context(|| format!("--demo has made-up weather only for {}", names.join(", ")))
}

async fn resolve_location(cli: &Cli, geocoder: &GeocodeClient) -> Result<Location> {
    if let (Some(lat), Some(lon)) = (cli.lat, cli.lon) {
        return Ok(match geocoder.reverse_resolve(lat, lon).await {
            Ok(Some(location)) => location,
            Ok(None) | Err(_) => Location::from_coords(lat, lon),
        });
    }

    if let Some(city) = cli.city.clone() {
        return resolve_city(geocoder, city, cli.country_code.clone()).await;
    }

    if let Some(location) = crate::data::geoip::detect_location().await {
        return Ok(location);
    }
    resolve_city(geocoder, "Stockholm".to_string(), cli.country_code.clone()).await
}

async fn resolve_city(
    geocoder: &GeocodeClient,
    city: String,
    country_code: Option<String>,
) -> Result<Location> {
    match geocoder.resolve(city, country_code).await? {
        GeocodeResolution::Selected(loc) => Ok(loc),
        GeocodeResolution::NeedsDisambiguation(locs) => {
            locs.into_iter().next().context("no locations found")
        }
        GeocodeResolution::NotFound(name) => anyhow::bail!(
            "City not found: {name}. Check the spelling, or bias the search with --country-code."
        ),
    }
}

pub(crate) struct RenderOptions {
    pub units: Units,
    pub icon_mode: IconMode,
    pub days: usize,
    /// Where the weather comes from.
    pub source: &'static str,
    pub paint: Paint,
}

impl RenderOptions {
    fn from_cli(cli: &Cli) -> Self {
        Self {
            units: cli.units.map_or(Units::Celsius, Units::from),
            icon_mode: icon_mode_from_cli(cli),
            days: usize::from(cli.days),
            source: if cli.demo { "made up" } else { "Open-Meteo" },
            paint: Paint {
                enabled: color_enabled(cli.effective_color_mode()),
            },
        }
    }
}

fn icon_mode_from_cli(cli: &Cli) -> IconMode {
    if cli.ascii_icons {
        IconMode::Ascii
    } else if cli.emoji_icons {
        IconMode::Emoji
    } else if cli.nerd_font {
        IconMode::NerdFont
    } else {
        IconMode::Unicode
    }
}

fn color_enabled(mode: ColorArg) -> bool {
    use std::io::IsTerminal;

    match mode {
        ColorArg::Always => true,
        ColorArg::Never => false,
        ColorArg::Auto => auto_color_allowed(
            std::io::stdout().is_terminal(),
            std::env::var("NO_COLOR").ok().as_deref(),
            std::env::var("TERM").ok().as_deref(),
        ),
    }
}

fn auto_color_allowed(is_tty: bool, no_color: Option<&str>, term: Option<&str>) -> bool {
    is_tty && no_color.is_none_or(str::is_empty) && term != Some("dumb")
}

/// Minimal ANSI styling helper. Sticks to the widely supported 16-color SGR
/// palette so one-shot output renders correctly on limited terminals.
#[derive(Clone, Copy)]
pub(crate) struct Paint {
    enabled: bool,
}

impl Paint {
    fn wrap(self, codes: &str, text: &str) -> String {
        if self.enabled {
            format!("\x1b[{codes}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    fn bold(self, text: &str) -> String {
        self.wrap("1", text)
    }

    fn dim(self, text: &str) -> String {
        self.wrap("2", text)
    }

    fn fg(self, color: u8, text: &str) -> String {
        self.wrap(&color.to_string(), text)
    }

    fn bold_fg(self, color: u8, text: &str) -> String {
        self.wrap(&format!("1;{color}"), text)
    }
}

/// ANSI color for a temperature, classified in Celsius regardless of the
/// display unit so the ramp stays stable across `--units`.
fn temp_color_c(celsius: f32) -> u8 {
    if celsius <= -10.0 {
        94 // bright blue
    } else if celsius <= 0.0 {
        96 // bright cyan
    } else if celsius <= 10.0 {
        36 // cyan
    } else if celsius <= 18.0 {
        32 // green
    } else if celsius <= 26.0 {
        33 // yellow
    } else if celsius <= 32.0 {
        91 // bright red
    } else {
        31 // red
    }
}

const PRECIP_COLOR: u8 = 94;

fn severity_color(severity: AlertSeverity) -> u8 {
    match severity {
        AlertSeverity::Danger => 31,
        AlertSeverity::Warning => 33,
        AlertSeverity::Info => 36,
    }
}

fn compass_label(degrees: f32) -> &'static str {
    const DIRS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let normalized = degrees.rem_euclid(360.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let idx = ((normalized + 22.5) / 45.0) as usize % DIRS.len();
    DIRS[idx]
}

pub(crate) mod json;
pub(crate) mod text;
pub(crate) use json::render_json;
pub(crate) use text::render_text;

#[cfg(test)]
mod tests;
