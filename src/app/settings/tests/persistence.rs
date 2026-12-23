use clap::Parser;

use super::*;

/// What the app loads from a settings folder that `prepare` has filled.
fn load_from(prepare: impl FnOnce(&std::path::Path)) -> RuntimeSettings {
    let folder = tempfile::tempdir().expect("create temp dir");
    prepare(&folder.path().join("settings.json"));
    let (settings, path) = with_test_config_dir(folder.path(), || {
        load_runtime_settings(&default_cli(), true)
    });
    assert_settings_json_path(path);
    settings
}

#[test]
fn missing_and_invalid_files_load_defaults() {
    let missing = load_from(|path| assert!(!path.exists()));
    let invalid = load_from(|path| std::fs::write(path, "invalid json content").expect("write"));
    for settings in [missing, invalid] {
        assert_eq!(settings.units, crate::domain::weather::Units::Celsius);
        assert_eq!(settings.hourly_view, HourlyViewMode::Chart);
    }
}

#[test]
fn runtime_settings_roundtrip_preserves_hourly_view() {
    let settings = RuntimeSettings {
        hourly_view: HourlyViewMode::Chart,
        ..RuntimeSettings::default()
    };

    let file = NamedTempFile::new().expect("create temp settings file");
    let path = file.path();
    save_runtime_settings(path, &settings).expect("save settings");
    let content = std::fs::read_to_string(path).expect("read settings");
    let restored: RuntimeSettings = serde_json::from_str(&content).expect("parse settings");

    assert_eq!(restored.hourly_view, HourlyViewMode::Chart);
}

#[test]
fn hourly_view_from_cli_maps_all_variants() {
    assert_eq!(
        hourly_view_from_cli(HourlyViewArg::Table),
        HourlyViewMode::Table
    );
    assert_eq!(
        hourly_view_from_cli(HourlyViewArg::Hybrid),
        HourlyViewMode::Hybrid
    );
    assert_eq!(
        hourly_view_from_cli(HourlyViewArg::Chart),
        HourlyViewMode::Chart
    );
}

#[test]
fn load_runtime_settings_without_disk_returns_cli_defaults() {
    let (settings, path) = load_runtime_settings(&default_cli(), false);
    assert!(path.is_none());
    assert_eq!(settings.units, crate::domain::weather::Units::Celsius);
    assert_eq!(settings.theme, ThemeArg::Auto);
}

#[test]
fn load_runtime_settings_with_explicit_override_path_reads_saved() {
    let saved = RuntimeSettings {
        units: crate::domain::weather::Units::Fahrenheit,
        hourly_view: HourlyViewMode::Chart,
        ..RuntimeSettings::default()
    };
    let loaded = load_from(|path| save_runtime_settings(path, &saved).expect("save settings"));
    assert_eq!(loaded.units, crate::domain::weather::Units::Fahrenheit);
    assert_eq!(loaded.hourly_view, HourlyViewMode::Chart);
}

#[test]
fn options_win_over_saved_settings_also_with_the_value_of_a_new_start() {
    let new = RuntimeSettings::default();
    let saved = RuntimeSettings {
        units: crate::domain::weather::Units::Fahrenheit,
        theme: ThemeArg::Nord,
        hero_visual: HeroVisualArg::GaugeCluster,
        refresh_interval_secs: 300,
        ..new.clone()
    };
    let folder = tempfile::tempdir().expect("create temp dir");
    save_runtime_settings(&folder.path().join("settings.json"), &saved).expect("save settings");
    let start = |options: &[&str]| {
        let cli = crate::cli::Cli::parse_from([&["terminal-weather"], options].concat());
        with_test_config_dir(folder.path(), || load_runtime_settings(&cli, true)).0
    };

    let options = [
        "--units=celsius",
        "--theme=auto",
        "--hero-visual=atmos-canvas",
        "--refresh-interval=600",
    ];
    assert_eq!(as_json(&start(&[])), as_json(&saved));
    assert_eq!(as_json(&start(&options)), as_json(&new));
}

fn as_json(settings: &RuntimeSettings) -> serde_json::Value {
    serde_json::to_value(settings).expect("serialize settings")
}

#[test]
fn deserialize_settings_without_update_fields_defaults_to_none() {
    let mut raw = serde_json::to_value(RuntimeSettings::default()).expect("serialize defaults");
    let object = raw.as_object_mut().expect("settings object");
    object.remove("last_update_check_unix");
    object.remove("last_seen_latest_version");
    let restored: RuntimeSettings =
        serde_json::from_value(raw).expect("parse legacy settings payload");
    assert!(restored.last_update_check_unix.is_none());
    assert!(restored.last_seen_latest_version.is_none());
}

#[test]
fn save_runtime_settings_succeeds_with_valid_path() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let valid_path = temp_dir.path().join("settings.json");

    let result = save_runtime_settings(&valid_path, &RuntimeSettings::default());

    assert!(result.is_ok());
    assert!(valid_path.exists());
}

#[test]
fn save_runtime_settings_fails_when_parent_is_file() {
    let file = NamedTempFile::new().expect("create temp file");
    let path_is_file = file.path().join("settings.json");

    let result = save_runtime_settings(&path_is_file, &RuntimeSettings::default());

    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(err_msg.contains("creating settings directory failed"));
}

#[test]
fn save_runtime_settings_fails_when_path_is_directory() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let path_is_dir = temp_dir.path();

    let result = save_runtime_settings(path_is_dir, &RuntimeSettings::default());

    assert!(result.is_err());
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("opening settings file with strict permissions failed")
            || err_msg.contains("writing settings file failed")
            || err_msg.contains("replacing settings file failed")
            || err_msg.contains("Is a directory")
            || err_msg.contains("Access is denied")
    );
}

#[test]
fn save_runtime_settings_replaces_file_atomically_and_cleans_temp() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let path = temp_dir.path().join("settings.json");

    save_runtime_settings(&path, &RuntimeSettings::default()).expect("save succeeds");
    assert!(path.exists());
    let leftovers: Vec<_> = std::fs::read_dir(temp_dir.path())
        .expect("read dir")
        .filter_map(Result::ok)
        .filter(|entry| entry.path() != path)
        .collect();
    assert!(
        leftovers.is_empty(),
        "no temp files should remain: {leftovers:?}"
    );

    // Overwriting an existing file also succeeds (rename replaces).
    save_runtime_settings(&path, &RuntimeSettings::default()).expect("second save succeeds");
}

#[test]
fn load_runtime_settings_cleans_tampered_recent_locations() {
    let place = |name: &str, latitude: f64| {
        serde_json::json!({
            "name": name, "latitude": latitude, "longitude": 18.0,
            "country": "Swe\u{202e}den", "admin1": null, "timezone": null
        })
    };
    let mut places = vec![
        place("Stock\u{1b}[31mholm", 59.3),
        place("Nowhere", 9_000.0),
        place("\u{200b}", 10.0),
    ];
    places.extend((0..20).map(|idx| place(&format!("City {idx}"), 1.0)));
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    let content = serde_json::json!({ "recent_locations": places }).to_string();
    std::fs::write(&path, content).expect("write settings");

    let cli = default_cli();
    let (settings, _) =
        with_settings_path_override(Some(path), || load_runtime_settings(&cli, true));

    let recents = &settings.recent_locations;
    assert_eq!(recents.len(), RECENT_LOCATIONS_MAX);
    assert_eq!(recents[0].name, "Stock[31mholm");
    assert_eq!(recents[0].country.as_deref(), Some("Sweden"));
    assert_eq!(recents[1].name, "City 0");
}

#[test]
fn a_wrong_value_costs_only_itself_and_the_file_is_kept() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let path = temp_dir.path().join("settings.json");
    let content = r#"{
        "units": "Fahrenheit",
        "theme": "no such theme",
        "sound_volume": 80,
        "recent_locations": [{ "name": "Oslo", "latitude": 59.9, "longitude": 10.7 }]
    }"#;
    std::fs::write(&path, content).expect("write settings");
    let (settings, _) = with_test_config_dir(temp_dir.path(), || {
        load_runtime_settings(&default_cli(), true)
    });

    assert_eq!(settings.units, crate::domain::weather::Units::Fahrenheit);
    assert_eq!(
        (settings.theme, settings.sound_volume),
        (ThemeArg::Auto, 80)
    );
    assert_eq!(settings.recent_locations[0].name, "Oslo");
    let copy = std::fs::read_to_string(temp_dir.path().join("settings.json.bak"));
    assert_eq!(copy.expect("a copy"), content);
}

#[test]
fn settings_live_in_the_folder_that_the_system_has_for_them() {
    let path = |variables: &[(&str, &str)]| {
        settings_path_from(|name| {
            let mut found = variables.iter().filter(|(known, _)| *known == name);
            found.next().map(|(_, value)| value.into())
        })
    };
    let unix = Path::new("/home/me/.config/terminal-weather/settings.json");
    assert_eq!(path(&[("HOME", "/home/me")]).as_deref(), Some(unix));
    // Windows has no HOME, and where a shell adds one, that wins.
    let windows = [("APPDATA", "/roaming")];
    let expected = Path::new("/roaming/terminal-weather/settings.json");
    assert_eq!(path(&windows).as_deref(), Some(expected));
    let git_bash = [("APPDATA", "/roaming"), ("HOME", "/home/me")];
    assert_eq!(path(&git_bash).as_deref(), Some(unix));
    let chosen = [
        ("TERMINAL_WEATHER_CONFIG_DIR", "/here"),
        ("HOME", "/home/me"),
    ];
    assert_eq!(
        path(&chosen).as_deref(),
        Some(Path::new("/here/settings.json"))
    );
    assert_eq!(path(&[]), None);
}
