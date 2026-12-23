use std::process::{Command, Output};

/// Runs `--one-shot --demo`. The server for the weather is one that nobody
/// answers at, so that a request would end in an error.
fn one_shot_demo(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_terminal-weather"))
        .args([
            "--one-shot",
            "--demo",
            "--forecast-url",
            "http://127.0.0.1:9",
        ])
        .args(args)
        .output()
        .expect("the app starts")
}

fn json(args: &[&str]) -> serde_json::Value {
    let output = one_shot_demo(&[&["--format", "json"], args].concat());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{message}");
    serde_json::from_slice(&output.stdout).expect("JSON")
}

#[test]
fn it_prints_the_made_up_weather_of_the_walkthrough() {
    let forecast = json(&["--days", "3"]);
    assert_eq!(forecast["location"]["name"], "Stockholm");
    assert_eq!(forecast["current"]["weather_code"], 1);
    assert_eq!(forecast["daily"].as_array().map(Vec::len), Some(3));
}

#[test]
fn it_does_not_name_a_service_as_the_source() {
    let output = one_shot_demo(&[]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("data: made up"), "{text}");
    assert!(!text.contains("Open-Meteo"), "{text}");
}

#[test]
fn a_named_place_brings_its_own_weather() {
    let forecast = json(&["sapporo"]);
    assert_eq!(forecast["location"]["name"], "Sapporo");
    assert_eq!(forecast["current"]["weather_code"], 73);
}

#[test]
fn a_place_without_made_up_weather_is_an_error_that_names_the_others() {
    let output = one_shot_demo(&["Tokyo"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(
        message.contains("Stockholm, Reykjavik, Sapporo, Singapore"),
        "{message}"
    );
}
