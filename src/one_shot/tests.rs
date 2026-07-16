use chrono::NaiveDate;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

use super::text::{RANGE_BAR_WIDTH, hour_axis, range_bar};
use super::*;
use crate::cli::IconMode;
use crate::domain::weather::{DailyForecast, ForecastBundle, HourlyForecast, Units};

fn one_shot_cli() -> Cli {
    let mut cli = crate::test_support::settings_default_test_cli();
    cli.one_shot = true;
    cli
}

fn plain_options() -> RenderOptions {
    RenderOptions {
        units: Units::Celsius,
        icon_mode: IconMode::Unicode,
        days: 7,
        paint: Paint { enabled: false },
    }
}

fn colored_options() -> RenderOptions {
    RenderOptions {
        paint: Paint { enabled: true },
        ..plain_options()
    }
}

fn hour_at(offset: i64, temp: f32, precip_probability: f32) -> HourlyForecast {
    let mut hour = crate::test_support::sample_hourly();
    hour.time += chrono::Duration::hours(offset);
    hour.temperature_2m_c = Some(temp);
    hour.precipitation_probability = Some(precip_probability);
    hour
}

fn rich_bundle() -> ForecastBundle {
    let mut bundle = crate::test_support::sample_bundle();
    bundle.hourly = (0..24)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            hour_at(i, 5.0 + i as f32, if i == 6 { 80.0 } else { 10.0 })
        })
        .collect();
    let mut day = crate::test_support::sample_daily();
    day.sunrise = NaiveDate::from_ymd_opt(2026, 2, 12)
        .expect("valid date")
        .and_hms_opt(7, 32, 0);
    day.sunset = NaiveDate::from_ymd_opt(2026, 2, 12)
        .expect("valid date")
        .and_hms_opt(16, 48, 0);
    bundle.daily = vec![day.clone(), day];
    bundle
}

#[test]
fn icon_mode_from_cli_has_expected_precedence() {
    let mut cli = one_shot_cli();
    assert_eq!(icon_mode_from_cli(&cli), IconMode::Unicode);

    cli.nerd_font = true;
    assert_eq!(icon_mode_from_cli(&cli), IconMode::NerdFont);

    cli.emoji_icons = true;
    assert_eq!(icon_mode_from_cli(&cli), IconMode::Emoji);

    cli.ascii_icons = true;
    assert_eq!(icon_mode_from_cli(&cli), IconMode::Ascii);
}

#[test]
fn auto_color_requires_tty_and_no_color_unset() {
    assert!(auto_color_allowed(true, None, Some("xterm-256color")));
    assert!(auto_color_allowed(true, Some(""), None));
    assert!(!auto_color_allowed(false, None, None));
    assert!(!auto_color_allowed(true, Some("1"), None));
    assert!(!auto_color_allowed(true, None, Some("dumb")));
}

#[test]
fn paint_disabled_passes_text_through() {
    let paint = Paint { enabled: false };
    assert_eq!(paint.bold("hi"), "hi");
    assert_eq!(paint.fg(31, "hi"), "hi");
}

#[test]
fn paint_enabled_wraps_with_sgr_and_reset() {
    let paint = Paint { enabled: true };
    assert_eq!(paint.bold("hi"), "\x1b[1mhi\x1b[0m");
    assert_eq!(paint.fg(31, "hi"), "\x1b[31mhi\x1b[0m");
    assert_eq!(paint.bold_fg(33, "hi"), "\x1b[1;33mhi\x1b[0m");
    assert_eq!(paint.dim("hi"), "\x1b[2mhi\x1b[0m");
}

#[test]
fn temp_color_ramp_is_monotonic_by_band() {
    assert_eq!(temp_color_c(-20.0), 94);
    assert_eq!(temp_color_c(-5.0), 96);
    assert_eq!(temp_color_c(5.0), 36);
    assert_eq!(temp_color_c(15.0), 32);
    assert_eq!(temp_color_c(22.0), 33);
    assert_eq!(temp_color_c(30.0), 91);
    assert_eq!(temp_color_c(40.0), 31);
}

#[test]
fn compass_label_maps_cardinal_directions() {
    assert_eq!(compass_label(0.0), "N");
    assert_eq!(compass_label(45.0), "NE");
    assert_eq!(compass_label(90.0), "E");
    assert_eq!(compass_label(180.0), "S");
    assert_eq!(compass_label(270.0), "W");
    assert_eq!(compass_label(359.0), "N");
    assert_eq!(compass_label(-90.0), "W");
}

#[test]
fn render_text_plain_contains_all_sections() {
    let bundle = rich_bundle();
    let out = render_text(&bundle, &plain_options());

    assert!(out.contains("Stockholm, Stockholm, Sweden"), "got: {out}");
    assert!(out.contains("feels"), "got: {out}");
    assert!(out.contains("Humidity 72%"), "got: {out}");
    assert!(out.contains("Wind 3-4 m/s S"), "got: {out}");
    assert!(out.contains("Sunrise 07:32"), "got: {out}");
    assert!(out.contains("Sunset 16:48"), "got: {out}");
    assert!(out.contains("Next 24 hours"), "got: {out}");
    assert!(out.contains("now"), "got: {out}");
    assert!(out.contains("Rain chance"), "got: {out}");
    assert!(out.contains("peak 80%"), "got: {out}");
    assert!(out.contains("2-day forecast"), "got: {out}");
    assert!(out.contains("data: Open-Meteo"), "got: {out}");
    assert!(
        !out.contains('\x1b'),
        "plain output must have no ANSI: {out}"
    );
}

#[test]
fn render_text_colored_emits_ansi_and_resets() {
    let bundle = rich_bundle();
    let out = render_text(&bundle, &colored_options());
    assert!(out.contains('\x1b'), "expected ANSI sequences");
    let opens = out.matches("\x1b[").count();
    let resets = out.matches("\x1b[0m").count();
    assert_eq!(
        opens,
        resets * 2,
        "every style must reset: {opens} opens vs {resets} resets"
    );
}

#[test]
fn render_text_respects_days_limit() {
    let bundle = rich_bundle();
    let options = RenderOptions {
        days: 1,
        ..plain_options()
    };
    let out = render_text(&bundle, &options);
    assert!(out.contains("1-day forecast"), "got: {out}");
}

#[test]
fn render_text_skips_rain_chance_when_dry() {
    let mut bundle = rich_bundle();
    for hour in &mut bundle.hourly {
        hour.precipitation_probability = Some(5.0);
    }
    let out = render_text(&bundle, &plain_options());
    assert!(!out.contains("Rain chance"), "got: {out}");
}

#[test]
fn render_text_survives_minimal_bundle() {
    let mut bundle = crate::test_support::sample_bundle();
    bundle.hourly.clear();
    bundle.daily = vec![DailyForecast {
        date: NaiveDate::from_ymd_opt(2026, 2, 12).expect("valid date"),
        weather_code: None,
        temperature_max_c: None,
        temperature_min_c: None,
        sunrise: None,
        sunset: None,
        uv_index_max: None,
        precipitation_probability_max: None,
        precipitation_sum_mm: None,
        rain_sum_mm: None,
        snowfall_sum_cm: None,
        precipitation_hours: None,
        wind_gusts_10m_max: None,
        daylight_duration_s: None,
        sunshine_duration_s: None,
    }];
    let out = render_text(&bundle, &plain_options());
    assert!(
        out.contains("--"),
        "missing values render placeholders: {out}"
    );
    assert!(
        !out.contains("Next"),
        "hourly strip should be skipped: {out}"
    );
}

#[test]
fn render_text_fahrenheit_converts_temperatures() {
    let bundle = rich_bundle();
    let options = RenderOptions {
        units: Units::Fahrenheit,
        ..plain_options()
    };
    let out = render_text(&bundle, &options);
    assert!(out.contains("°F"), "got: {out}");
}

#[test]
fn hour_axis_places_clock_labels() {
    let bundle = rich_bundle();
    let axis = hour_axis(&bundle.hourly);
    assert!(axis.starts_with("now"), "got: {axis}");
    // Fixture starts at 10:00, so index 6 is 16:00.
    assert!(axis.contains("16"), "got: {axis}");
}

#[test]
fn range_bar_spans_week_bounds() {
    let paint = Paint { enabled: false };
    let full = range_bar(Some(0.0), Some(10.0), 0.0, 10.0, paint);
    assert_eq!(full, "█".repeat(RANGE_BAR_WIDTH));

    let missing = range_bar(None, None, 0.0, 10.0, paint);
    assert_eq!(missing, "·".repeat(RANGE_BAR_WIDTH));

    let low_half = range_bar(Some(0.0), Some(5.0), 0.0, 10.0, paint);
    assert!(low_half.starts_with('█'), "got: {low_half}");
    assert!(low_half.ends_with('·'), "got: {low_half}");
}

#[test]
fn render_json_exposes_stable_schema() {
    let bundle = rich_bundle();
    let out = render_json(&bundle, &plain_options()).expect("json renders");
    let value: serde_json::Value = serde_json::from_str(&out).expect("valid json");

    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["location"]["name"], "Stockholm");
    assert_eq!(value["units"]["temperature"], "celsius");
    assert_eq!(value["units"]["wind_speed"], "m/s");
    assert_eq!(value["current"]["condition"], "Overcast");
    assert_eq!(value["current"]["wind_direction"], "S");
    assert_eq!(value["hourly"].as_array().map(Vec::len), Some(24));
    assert_eq!(value["daily"].as_array().map(Vec::len), Some(2));
    assert!(value["daily"][0]["sunrise"].as_str().is_some());
    assert!(value["alerts"].is_array());
    assert!(value["air_quality"].is_null());
}

#[test]
fn render_json_respects_units_and_days() {
    let bundle = rich_bundle();
    let options = RenderOptions {
        units: Units::Fahrenheit,
        days: 1,
        ..plain_options()
    };
    let out = render_json(&bundle, &options).expect("json renders");
    let value: serde_json::Value = serde_json::from_str(&out).expect("valid json");

    assert_eq!(value["units"]["temperature"], "fahrenheit");
    assert_eq!(value["daily"].as_array().map(Vec::len), Some(1));
    // 7.0 C == 44.6 F for the fixture current temperature.
    let current = value["current"]["temperature"].as_f64().expect("temp");
    assert!((current - 44.6).abs() < 0.01, "got {current}");
}

#[tokio::test]
async fn resolve_location_uses_reverse_geocode_for_coordinates() {
    let mut cli = one_shot_cli();
    cli.lat = Some(59.3293);
    cli.lon = Some(18.0686);
    let server = MockServer::start().await;
    let payload = serde_json::json!({
        "address": {
            "city": "Stockholm",
            "state": "Stockholm County",
            "country": "Sweden"
        }
    });
    Mock::given(method("GET"))
        .and(path("/v1/reverse"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;
    let geocoder =
        GeocodeClient::with_base_url(format!("{}/v1/search", server.uri())).expect("test");
    let location = resolve_location(&cli, &geocoder)
        .await
        .expect("coords resolve");
    assert_eq!(location.name, "Stockholm");
}

#[tokio::test]
async fn resolve_location_falls_back_to_raw_coordinates_on_reverse_failure() {
    let mut cli = one_shot_cli();
    cli.lat = Some(59.3293);
    cli.lon = Some(18.0686);
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/reverse"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let geocoder =
        GeocodeClient::with_base_url(format!("{}/v1/search", server.uri())).expect("test");
    let location = resolve_location(&cli, &geocoder)
        .await
        .expect("coords fallback resolve");
    assert_eq!(location.name, "59.3293, 18.0686");
}

#[tokio::test]
async fn resolve_location_uses_geocoder_selection() {
    let server = MockServer::start().await;
    let payload = serde_json::json!({
        "results": [{
            "name": "Stockholm",
            "latitude": 59.3293,
            "longitude": 18.0686,
            "country": "Sweden",
            "country_code": "SE",
            "admin1": "Stockholm",
            "timezone": "Europe/Stockholm",
            "population": 975_000
        }]
    });
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;

    let mut cli = one_shot_cli();
    cli.city = Some("Stockholm".to_string());
    let geocoder = GeocodeClient::with_base_url(server.uri()).expect("test");
    let location = resolve_location(&cli, &geocoder)
        .await
        .expect("selection resolve");
    assert_eq!(location.name, "Stockholm");
}

#[tokio::test]
async fn resolve_location_errors_on_not_found_with_guidance() {
    let server = MockServer::start().await;
    let payload = serde_json::json!({ "results": [] });
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;

    let mut cli = one_shot_cli();
    cli.city = Some("Missing".to_string());
    let geocoder = GeocodeClient::with_base_url(server.uri()).expect("test");
    let err = resolve_location(&cli, &geocoder)
        .await
        .expect_err("not found should error");
    let rendered = format!("{err}");
    assert!(rendered.contains("City not found"), "got: {rendered}");
    assert!(rendered.contains("--country-code"), "got: {rendered}");
}

#[tokio::test]
async fn resolve_location_disambiguation_picks_first() {
    let server = MockServer::start().await;
    let payload = serde_json::json!({
        "results": [
            {
                "name": "Springfield",
                "latitude": 39.78,
                "longitude": -89.65,
                "country": "United States",
                "country_code": "US",
                "admin1": "Illinois",
                "timezone": "America/Chicago",
                "population": 100_000
            },
            {
                "name": "Springfield",
                "latitude": 37.21,
                "longitude": -93.29,
                "country": "United States",
                "country_code": "US",
                "admin1": "Missouri",
                "timezone": "America/Chicago",
                "population": 105_000
            }
        ]
    });
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;

    let mut cli = one_shot_cli();
    cli.city = Some("Springfield".to_string());
    let geocoder = GeocodeClient::with_base_url(server.uri()).expect("test");
    let location = resolve_location(&cli, &geocoder)
        .await
        .expect("disambiguation should pick first");
    assert_eq!(location.name, "Springfield");
    assert!((location.latitude - 37.21).abs() < 0.01);
}
