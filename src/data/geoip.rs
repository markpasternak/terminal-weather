use std::time::Duration;

use crate::data::http::{build_http_client, is_trusted_override_url, read_capped_body};
use crate::domain::weather::{Location, has_valid_coordinates, sanitize_text};
use reqwest::Client;
use serde::Deserialize;

const MAX_CITY_LEN: usize = 100;
const MAX_COUNTRY_LEN: usize = 100;
const MAX_REGION_LEN: usize = 100;
const MAX_TIMEZONE_LEN: usize = 50;

#[derive(Debug, Deserialize)]
struct IpApiResponse {
    city: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    country_name: Option<String>,
    region: Option<String>,
    timezone: Option<String>,
}

pub const GEOIP_URL_ENV: &str = "TERMINAL_WEATHER_GEOIP_URL";
const DEFAULT_GEOIP_URL: &str = "https://ipapi.co/json/";

pub async fn detect_location() -> Option<Location> {
    let url = std::env::var(GEOIP_URL_ENV)
        .ok()
        .filter(|url| is_trusted_override_url(url))
        .unwrap_or_else(|| DEFAULT_GEOIP_URL.to_string());
    detect_location_with_url(&url).await
}

async fn detect_location_with_url(url: &str) -> Option<Location> {
    let client = build_http_client("geoip", Duration::from_secs(5), &[url]).ok()?;
    let response = fetch_response(&client, url).await?;
    response_to_location(response)
}

const GEOIP_BODY_LIMIT_BYTES: usize = 1024 * 1024;

async fn fetch_response(client: &Client, url: &str) -> Option<IpApiResponse> {
    let response = client.get(url).send().await.ok()?.error_for_status().ok()?;
    let body_bytes = read_capped_body(response, GEOIP_BODY_LIMIT_BYTES, "geoip")
        .await
        .ok()?;
    serde_json::from_slice(&body_bytes).ok()
}

fn response_to_location(response: IpApiResponse) -> Option<Location> {
    let name = valid_city(response.city)?;
    let (latitude, longitude) = valid_coordinates(response.latitude?, response.longitude?)?;
    Some(Location {
        name: sanitize_text(&name),
        latitude,
        longitude,
        country: sanitized_optional_field(response.country_name, MAX_COUNTRY_LEN),
        admin1: sanitized_optional_field(response.region, MAX_REGION_LEN),
        timezone: sanitized_optional_field(response.timezone, MAX_TIMEZONE_LEN),
        population: None,
    })
}

fn valid_city(city: Option<String>) -> Option<String> {
    city.filter(|value| {
        let chars = value.chars().count();
        chars > 0 && chars <= MAX_CITY_LEN
    })
}

fn valid_coordinates(latitude: f64, longitude: f64) -> Option<(f64, f64)> {
    has_valid_coordinates(latitude, longitude).then_some((latitude, longitude))
}

fn sanitized_optional_field(value: Option<String>, max_len: usize) -> Option<String> {
    value
        .filter(|entry| entry.chars().count() <= max_len)
        .map(|entry| sanitize_text(&entry))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path},
    };

    /// What the app makes of an answer that differs from a good one in `changes`.
    async fn locate(changes: serde_json::Value) -> Option<Location> {
        let mut answer = serde_json::json!({
            "city": "Stockholm",
            "latitude": 59.3293,
            "longitude": 18.0686,
            "country_name": "Sweden",
            "region": "Stockholm",
            "timezone": "Europe/Stockholm"
        });
        for (key, value) in changes.as_object().expect("object") {
            answer[key] = value.clone();
        }
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/json/"))
            .respond_with(ResponseTemplate::new(200).set_body_json(answer))
            .mount(&server)
            .await;
        detect_location_with_url(&format!("{}/json/", server.uri())).await
    }

    #[tokio::test]
    async fn detect_location_accepts_valid_city() {
        let location = locate(serde_json::json!({})).await.expect("location");
        assert_eq!(location.name, "Stockholm");
        assert_eq!(location.country.as_deref(), Some("Sweden"));
    }

    #[tokio::test]
    async fn detect_location_rejects_invalid_coordinates() {
        let nowhere = serde_json::json!({ "latitude": 91.0, "longitude": 181.0 });
        assert!(locate(nowhere).await.is_none());
    }

    #[tokio::test]
    async fn detect_location_rejects_long_city() {
        let long = serde_json::json!({ "city": "A".repeat(MAX_CITY_LEN + 1) });
        assert!(locate(long).await.is_none());
    }

    #[tokio::test]
    async fn detect_location_filters_long_fields() {
        let long = serde_json::json!({
            "country_name": "A".repeat(MAX_COUNTRY_LEN + 1),
            "region": "B".repeat(MAX_REGION_LEN + 1),
            "timezone": "C".repeat(MAX_TIMEZONE_LEN + 1)
        });
        let location = locate(long).await.expect("the city is valid");
        assert_eq!(location.name, "Stockholm");
        assert!(location.country.is_none());
        assert!(location.admin1.is_none());
        assert!(location.timezone.is_none());
    }
}
