//! The last forecasts, kept in a file next to the settings, so that the app has
//! something to show before the network answers, or without any network.

use std::path::{Path, PathBuf};

use anyhow::Context;

use super::private_file;
use crate::domain::weather::{ForecastBundle, has_valid_coordinates, sanitize_text};

/// Room for a dozen places. One takes about 60 kB.
const LARGEST_BYTES: u64 = 8 * 1024 * 1024;

/// Where the forecasts stand, for settings at `settings_path`.
fn path_next_to(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name("forecasts.json")
}

/// The saved forecasts, the last used one first. A file that cannot be read, for
/// example from another version, counts as empty.
pub(crate) fn load(settings_path: &Path) -> Vec<ForecastBundle> {
    let path = path_next_to(settings_path);
    let mut saved: Vec<ForecastBundle> = private_file::read_capped(&path, LARGEST_BYTES)
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_default();
    saved.retain_mut(is_usable);
    saved
}

pub(crate) fn save(settings_path: &Path, forecasts: &[&ForecastBundle]) -> anyhow::Result<()> {
    let payload = serde_json::to_vec(forecasts).context("serializing forecasts failed")?;
    private_file::write_atomic(&path_next_to(settings_path), &payload)
}

/// Checks and cleans what somebody else may have written into the file.
fn is_usable(bundle: &mut ForecastBundle) -> bool {
    let clean = |text: &mut Option<String>| *text = text.as_deref().map(sanitize_text);
    let location = &mut bundle.location;
    location.name = sanitize_text(&location.name);
    clean(&mut location.country);
    clean(&mut location.admin1);
    clean(&mut location.timezone);
    !location.name.is_empty()
        && has_valid_coordinates(location.latitude, location.longitude)
        && !bundle.hourly.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::sample_bundle;

    #[test]
    fn forecasts_come_back_as_they_were() {
        let dir = tempfile::tempdir().expect("dir");
        let settings = dir.path().join("settings.json");
        assert!(load(&settings).is_empty());
        let (first, mut second) = (sample_bundle(), sample_bundle());
        second.location.name = "Oslo".to_string();
        save(&settings, &[&first, &second]).expect("save");
        let saved = load(&settings);
        assert_eq!(saved.len(), 2);
        assert_eq!(format!("{:?}", saved[0]), format!("{first:?}"));
        assert_eq!(saved[1].location.name, "Oslo");
    }

    #[test]
    fn broken_files_and_places_are_left_out() {
        let dir = tempfile::tempdir().expect("dir");
        let settings = dir.path().join("settings.json");
        let mut tampered = sample_bundle();
        tampered.location.name = "Os\u{1b}[31mlo".to_string();
        let mut nowhere = sample_bundle();
        nowhere.location.latitude = 900.0;
        let mut empty = sample_bundle();
        empty.hourly.clear();
        save(&settings, &[&nowhere, &tampered, &empty]).expect("save");
        let saved = load(&settings);
        assert_eq!(saved.len(), 1);
        assert!(!saved[0].location.name.contains('\u{1b}'));

        std::fs::write(path_next_to(&settings), "[{}]").expect("write");
        assert!(load(&settings).is_empty());
    }
}
