#![allow(clippy::missing_errors_doc)]

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use anyhow::Context;
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    app::private_file,
    cli::{Cli, HeroVisualArg, HourlyViewArg, IconMode, ThemeArg},
    domain::weather::{
        HourlyViewMode, Location, Units, has_valid_coordinates, place_name, sanitize_text,
    },
    sound::SoundMode,
    ui::animation::MotionMode,
};

pub(crate) const RECENT_LOCATIONS_MAX: usize = 12;
const DEFAULT_VOLUME: u8 = 60;
const DEFAULT_REFRESH_SECS: u64 = 600;
const SETTINGS_BODY_LIMIT_BYTES: u64 = 64 * 1024;

/// How much the text next to the scene says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Details {
    /// The weather now, what comes next, and three values.
    #[default]
    Few,
    /// Every value, with its course over the next day.
    All,
}

impl Details {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Few => "Few",
            Self::All => "All",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimeSettings {
    pub units: Units,
    pub theme: ThemeArg,
    pub motion_mode: MotionMode,
    pub no_flash: bool,
    pub icon_mode: IconMode,
    pub hourly_view: HourlyViewMode,
    #[serde(default = "default_inline_hints")]
    pub inline_hints: bool,
    #[serde(default = "default_command_bar_enabled")]
    pub command_bar_enabled: bool,
    #[serde(default, alias = "silhouette_source", alias = "silhouetteSource")]
    pub hero_visual: HeroVisualArg,
    pub details: Details,
    pub refresh_interval_secs: u64,
    pub sound: SoundMode,
    /// From 0 to 100.
    pub sound_volume: u8,
    #[serde(default)]
    pub last_update_check_unix: Option<i64>,
    #[serde(default)]
    pub last_seen_latest_version: Option<String>,
    pub recent_locations: Vec<RecentLocation>,
}

impl RuntimeSettings {
    #[must_use]
    pub fn from_cli_defaults(cli: &Cli) -> Self {
        let icon_mode = if cli.ascii_icons {
            IconMode::Ascii
        } else if cli.emoji_icons {
            IconMode::Emoji
        } else if cli.nerd_font {
            IconMode::NerdFont
        } else {
            IconMode::Unicode
        };

        Self {
            units: cli.units.map_or(Units::Celsius, Units::from),
            theme: cli.theme.unwrap_or(ThemeArg::Auto),
            motion_mode: cli.effective_motion_mode(),
            no_flash: cli.no_flash,
            icon_mode,
            hourly_view: HourlyViewMode::Chart,
            inline_hints: true,
            command_bar_enabled: true,
            hero_visual: cli.hero_visual.unwrap_or(HeroVisualArg::AtmosCanvas),
            details: Details::Few,
            refresh_interval_secs: cli.refresh_interval.unwrap_or(DEFAULT_REFRESH_SECS),
            sound: cli.sound.unwrap_or_default(),
            sound_volume: DEFAULT_VOLUME,
            last_update_check_unix: None,
            last_seen_latest_version: None,
            recent_locations: Vec::new(),
        }
    }
}

impl Default for RuntimeSettings {
    fn default() -> Self {
        Self {
            units: Units::Celsius,
            theme: ThemeArg::Auto,
            motion_mode: MotionMode::Cinematic,
            no_flash: false,
            icon_mode: IconMode::Unicode,
            hourly_view: HourlyViewMode::Chart,
            inline_hints: true,
            command_bar_enabled: true,
            hero_visual: HeroVisualArg::AtmosCanvas,
            details: Details::Few,
            refresh_interval_secs: DEFAULT_REFRESH_SECS,
            sound: SoundMode::Off,
            sound_volume: DEFAULT_VOLUME,
            last_update_check_unix: None,
            last_seen_latest_version: None,
            recent_locations: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentLocation {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub country: Option<String>,
    pub admin1: Option<String>,
    pub timezone: Option<String>,
}

impl RecentLocation {
    #[must_use]
    pub fn from_location(location: &Location) -> Self {
        Self {
            name: location.name.clone(),
            latitude: location.latitude,
            longitude: location.longitude,
            country: location.country.clone(),
            admin1: location.admin1.clone(),
            timezone: location.timezone.clone(),
        }
    }

    #[must_use]
    pub fn to_location(&self) -> Location {
        Location {
            name: self.name.clone(),
            latitude: self.latitude,
            longitude: self.longitude,
            country: self.country.clone(),
            admin1: self.admin1.clone(),
            timezone: self.timezone.clone(),
            population: None,
        }
    }

    #[must_use]
    pub fn display_name(&self) -> String {
        place_name(&self.name, self.admin1.as_deref(), self.country.as_deref())
    }

    #[must_use]
    pub fn same_place(&self, other: &Self) -> bool {
        let same_name = unicode_case_eq(&self.name, &other.name);
        let same_country = self
            .country
            .as_deref()
            .unwrap_or("")
            .eq_ignore_ascii_case(other.country.as_deref().unwrap_or(""));
        let close_lat = (self.latitude - other.latitude).abs() < 0.05;
        let close_lon = (self.longitude - other.longitude).abs() < 0.05;
        same_name && same_country && close_lat && close_lon
    }
}

fn unicode_case_eq(a: &str, b: &str) -> bool {
    fold_lower(a) == fold_lower(b)
}

fn fold_lower(value: &str) -> String {
    value.chars().flat_map(char::to_lowercase).collect()
}

#[must_use]
pub fn load_runtime_settings(cli: &Cli, enable_disk: bool) -> (RuntimeSettings, Option<PathBuf>) {
    let mut settings = RuntimeSettings::from_cli_defaults(cli);
    if !enable_disk {
        return (settings, None);
    }

    let Some(path) = settings_path() else {
        return (settings, None);
    };

    if let Ok(content) = private_file::read_capped(&path, SETTINGS_BODY_LIMIT_BYTES)
        && let Some(mut saved) = parse_settings(&content, &path)
    {
        sanitize_recent_locations(&mut saved.recent_locations);
        settings = saved;
    }
    apply_cli_overrides(&mut settings, cli);

    // Prevent DoS panics from maliciously large refresh intervals (e.g. u64::MAX)
    settings.refresh_interval_secs = settings.refresh_interval_secs.clamp(10, 86400);
    settings.sound_volume = settings.sound_volume.min(100);

    (settings, Some(path))
}

/// Reads settings that somebody may have edited. A value that makes no sense
/// costs only itself, and the file as it was stays next to the settings, because
/// the next change of a setting replaces them.
fn parse_settings(content: &str, path: &Path) -> Option<RuntimeSettings> {
    if let Ok(saved) = serde_json::from_str(content) {
        return Some(saved);
    }
    // Without the copy there is still a way to start.
    let _ = private_file::write_atomic(&path.with_extension("json.bak"), content.as_bytes());

    let saved: serde_json::Map<String, Value> = serde_json::from_str(content).ok()?;
    let mut settings = RuntimeSettings::default();
    let mut good = serde_json::Map::new();
    for (name, value) in saved {
        good.insert(name.clone(), value);
        match serde_json::from_value(Value::Object(good.clone())) {
            Ok(parsed) => settings = parsed,
            Err(_) => _ = good.remove(&name),
        }
    }
    Some(settings)
}

/// The file can be edited or replaced outside the app, so saved places get the
/// same treatment as ones that arrive from the network.
fn sanitize_recent_locations(locations: &mut Vec<RecentLocation>) {
    let clean = |text: &mut Option<String>| *text = text.as_deref().map(sanitize_text);
    locations.retain_mut(|place| {
        place.name = sanitize_text(&place.name);
        clean(&mut place.country);
        clean(&mut place.admin1);
        clean(&mut place.timezone);
        !place.name.is_empty() && has_valid_coordinates(place.latitude, place.longitude)
    });
    locations.truncate(RECENT_LOCATIONS_MAX);
}

fn apply_cli_overrides(settings: &mut RuntimeSettings, cli: &Cli) {
    settings.units = cli.units.map_or(settings.units, Units::from);
    settings.theme = cli.theme.unwrap_or(settings.theme);
    settings.hero_visual = cli.hero_visual.unwrap_or(settings.hero_visual);
    settings.refresh_interval_secs = cli
        .refresh_interval
        .unwrap_or(settings.refresh_interval_secs);
    override_motion(settings, cli);
    override_flash(settings, cli);
    override_icon_mode(settings, cli);
    settings.sound = cli.sound.unwrap_or(settings.sound);
}

fn override_motion(settings: &mut RuntimeSettings, cli: &Cli) {
    let motion_mode = cli.effective_motion_mode();
    if cli.motion.is_some() || cli.no_animation || cli.reduced_motion {
        settings.motion_mode = motion_mode;
    }
}

fn override_flash(settings: &mut RuntimeSettings, cli: &Cli) {
    if cli.no_flash {
        settings.no_flash = true;
    }
}

fn override_icon_mode(settings: &mut RuntimeSettings, cli: &Cli) {
    if cli.ascii_icons {
        settings.icon_mode = IconMode::Ascii;
    } else if cli.emoji_icons {
        settings.icon_mode = IconMode::Emoji;
    } else if cli.nerd_font {
        settings.icon_mode = IconMode::NerdFont;
    }
}

const fn default_inline_hints() -> bool {
    true
}

const fn default_command_bar_enabled() -> bool {
    true
}

#[must_use]
pub fn hourly_view_from_cli(arg: HourlyViewArg) -> HourlyViewMode {
    match arg {
        HourlyViewArg::Table => HourlyViewMode::Table,
        HourlyViewArg::Hybrid => HourlyViewMode::Hybrid,
        HourlyViewArg::Chart => HourlyViewMode::Chart,
    }
}

pub fn save_runtime_settings(path: &Path, settings: &RuntimeSettings) -> anyhow::Result<()> {
    let payload =
        serde_json::to_string_pretty(&settings).context("serializing settings payload failed")?;
    private_file::write_atomic(path, payload.as_bytes())
}

#[must_use]
pub fn settings_path() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(path) = test_settings_path_override() {
        return Some(path);
    }

    settings_path_from(|name| std::env::var_os(name))
}

fn settings_path_from(read: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let folder = |name| read(name).map(PathBuf::from);
    let chosen = folder("TERMINAL_WEATHER_CONFIG_DIR").or_else(|| folder("ATMOS_TUI_CONFIG_DIR"));
    let at_home = || folder("HOME").map(|home| home.join(".config").join("terminal-weather"));
    // Windows has no HOME, except in shells such as Git Bash.
    let on_windows = || folder("APPDATA").map(|data| data.join("terminal-weather"));
    let folder = chosen.or_else(at_home).or_else(on_windows)?;
    Some(folder.join("settings.json"))
}

#[cfg(test)]
thread_local! {
    static TEST_SETTINGS_PATH_OVERRIDE: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn test_settings_path_override() -> Option<PathBuf> {
    TEST_SETTINGS_PATH_OVERRIDE.with(|slot| slot.borrow().clone())
}

#[cfg(test)]
pub(super) fn with_settings_path_override<R>(path: Option<PathBuf>, run: impl FnOnce() -> R) -> R {
    TEST_SETTINGS_PATH_OVERRIDE.with(|slot| {
        let previous = slot.replace(path);
        let result = run();
        slot.replace(previous);
        result
    })
}

#[cfg(test)]
mod tests;
