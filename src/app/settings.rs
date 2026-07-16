#![allow(clippy::missing_errors_doc)]

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::Context;
use serde::{Deserialize, Serialize};

use crate::{
    cli::{Cli, HeroVisualArg, HourlyViewArg, IconMode, ThemeArg, UnitsArg},
    domain::weather::{HourlyViewMode, Location, Units},
    ui::animation::MotionMode,
};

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
    pub refresh_interval_secs: u64,
    #[serde(default)]
    pub last_update_check_unix: Option<i64>,
    #[serde(default)]
    pub last_seen_latest_version: Option<String>,
    pub recent_locations: Vec<RecentLocation>,
}

impl RuntimeSettings {
    #[must_use]
    pub fn from_cli_defaults(cli: &Cli) -> Self {
        let units = match cli.units {
            UnitsArg::Celsius => Units::Celsius,
            UnitsArg::Fahrenheit => Units::Fahrenheit,
        };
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
            units,
            theme: cli.theme,
            motion_mode: cli.effective_motion_mode(),
            no_flash: cli.no_flash,
            icon_mode,
            hourly_view: HourlyViewMode::Table,
            inline_hints: true,
            command_bar_enabled: true,
            hero_visual: cli.hero_visual,
            refresh_interval_secs: cli.refresh_interval,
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
            hourly_view: HourlyViewMode::Table,
            inline_hints: true,
            command_bar_enabled: true,
            hero_visual: HeroVisualArg::AtmosCanvas,
            refresh_interval_secs: 600,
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
        match (&self.admin1, &self.country) {
            (Some(admin), Some(country)) => format!("{}, {}, {}", self.name, admin, country),
            (None, Some(country)) => format!("{}, {}", self.name, country),
            _ => self.name.clone(),
        }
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

    if let Ok(file) = std::fs::File::open(&path) {
        use std::io::Read;
        let mut content = String::new();
        if file.take(64 * 1024).read_to_string(&mut content).is_ok()
            && let Ok(saved) = serde_json::from_str::<RuntimeSettings>(&content)
        {
            settings = saved;
        }
    }
    apply_cli_overrides(&mut settings, cli);

    // Prevent DoS panics from maliciously large refresh intervals (e.g. u64::MAX)
    settings.refresh_interval_secs = settings.refresh_interval_secs.clamp(10, 86400);

    (settings, Some(path))
}

fn apply_cli_overrides(settings: &mut RuntimeSettings, cli: &Cli) {
    override_units(settings, cli);
    override_theme(settings, cli);
    override_motion(settings, cli);
    override_flash(settings, cli);
    override_icon_mode(settings, cli);
    override_hero_visual(settings, cli);
    override_refresh_interval(settings, cli);
}

fn override_units(settings: &mut RuntimeSettings, cli: &Cli) {
    if cli.units != UnitsArg::Celsius {
        settings.units = Units::Fahrenheit;
    }
}

fn override_theme(settings: &mut RuntimeSettings, cli: &Cli) {
    if cli.theme != ThemeArg::Auto {
        settings.theme = cli.theme;
    }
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

fn override_hero_visual(settings: &mut RuntimeSettings, cli: &Cli) {
    if cli.hero_visual != HeroVisualArg::AtmosCanvas {
        settings.hero_visual = cli.hero_visual;
    }
}

fn override_refresh_interval(settings: &mut RuntimeSettings, cli: &Cli) {
    if cli.refresh_interval != 600 {
        settings.refresh_interval_secs = cli.refresh_interval;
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
    if let Some(parent) = path.parent() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(parent)
                .context("creating settings directory failed")?;
        }
        #[cfg(not(unix))]
        {
            fs::create_dir_all(parent).context("creating settings directory failed")?;
        }
    }
    let payload =
        serde_json::to_string_pretty(&settings).context("serializing settings payload failed")?;

    // Write to a sibling temp file, then rename over the target so a crash
    // mid-write can never leave a truncated settings.json behind.
    let temp_path = temp_settings_path(path);

    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;

        fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp_path)
            .context("opening settings file with strict permissions failed")?
            .write_all(payload.as_bytes())
            .context("writing settings file failed")?;
    }

    #[cfg(not(unix))]
    {
        fs::write(&temp_path, payload).context("writing settings file failed")?;
    }

    fs::rename(&temp_path, path)
        .inspect_err(|_| {
            let _ = fs::remove_file(&temp_path);
        })
        .context("replacing settings file failed")
}

fn temp_settings_path(path: &Path) -> PathBuf {
    let mut file_name = path.file_name().map_or_else(
        || std::ffi::OsString::from("settings.json"),
        std::ffi::OsStr::to_os_string,
    );
    file_name.push(".tmp");
    path.with_file_name(file_name)
}

pub fn clear_runtime_settings(path: &Path) -> anyhow::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err).context("clearing settings file failed"),
    }
}

#[must_use]
pub fn settings_path() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(path) = test_settings_path_override() {
        return Some(path);
    }

    if let Some(base) = std::env::var_os("TERMINAL_WEATHER_CONFIG_DIR") {
        return Some(PathBuf::from(base).join("settings.json"));
    }
    if let Some(base) = std::env::var_os("ATMOS_TUI_CONFIG_DIR") {
        return Some(PathBuf::from(base).join("settings.json"));
    }

    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("terminal-weather")
            .join("settings.json"),
    )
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
