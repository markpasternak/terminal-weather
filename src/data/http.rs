use std::{net::IpAddr, time::Duration};

use anyhow::Context;
use reqwest::{Client, Url};

use crate::domain::weather::sanitize_text;

/// Default body cap for the weather/geocoding API clients.
pub(crate) const API_BODY_LIMIT_BYTES: usize = 2 * 1024 * 1024;

/// Streams a response body while enforcing a total-size cap, so a misbehaving
/// endpoint cannot exhaust memory. `label` names the request in errors.
pub(crate) async fn read_capped_body(
    mut response: reqwest::Response,
    max_bytes: usize,
    label: &str,
) -> anyhow::Result<Vec<u8>> {
    let mut body_bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .with_context(|| format!("reading {label} chunk failed"))?
    {
        if body_bytes.len() + chunk.len() > max_bytes {
            anyhow::bail!("{label} response too large");
        }
        body_bytes.extend_from_slice(&chunk);
    }
    Ok(body_bytes)
}

/// Builds the HTTP client used for every outbound request.
///
/// Keeping the policy in one place means no endpoint can miss part of it:
/// each URL must pass [`ensure_trusted_url`], requests time out, redirects are
/// refused (they could point location data at another host), and plain HTTP is
/// rejected by the client itself unless an endpoint is a loopback address.
/// `label` names the client in errors.
pub(crate) fn build_http_client(
    label: &str,
    timeout: Duration,
    urls: &[&str],
) -> anyhow::Result<Client> {
    for url in urls {
        ensure_trusted_url(label, url)?;
    }
    let uses_loopback = urls.iter().copied().any(is_loopback_url);
    let mut builder = Client::builder()
        .user_agent(concat!("terminal-weather/", env!("CARGO_PKG_VERSION")))
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none())
        .https_only(!uses_loopback);
    if uses_loopback {
        builder = builder.no_proxy();
    }
    builder
        .build()
        .with_context(|| format!("failed to build {label} client"))
}

/// Rejects endpoints that would send requests in cleartext over a network.
pub(crate) fn ensure_trusted_url(label: &str, url: &str) -> anyhow::Result<()> {
    if is_trusted_override_url(url) {
        return Ok(());
    }
    anyhow::bail!(
        "{label} URL must use https:// (plain http:// is only allowed for localhost): {}",
        sanitize_text(url)
    )
}

fn is_loopback_url(url: &str) -> bool {
    Url::parse(url.trim()).is_ok_and(|parsed| has_loopback_host(&parsed))
}

fn has_loopback_host(url: &Url) -> bool {
    url.host_str().is_some_and(|host| {
        let host = host.trim_start_matches('[').trim_end_matches(']');
        host.eq_ignore_ascii_case("localhost")
            || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
    })
}

/// Accepts an endpoint override only when it is HTTPS, or plain HTTP to a
/// loopback host (for local testing). Parses the URL instead of prefix
/// matching so hosts like `127.0.0.1.attacker.example` are rejected.
pub(crate) fn is_trusted_override_url(url: &str) -> bool {
    Url::parse(url.trim()).is_ok_and(|parsed| match parsed.scheme() {
        "https" => true,
        "http" => has_loopback_host(&parsed),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

    use super::{build_http_client, ensure_trusted_url, is_trusted_override_url};

    const TIMEOUT: Duration = Duration::from_secs(5);

    #[test]
    fn build_http_client_rejects_cleartext_remote_endpoints() {
        let err = build_http_client(
            "forecast",
            TIMEOUT,
            &["https://example.com/ok", "http://example.com/forecast"],
        )
        .expect_err("cleartext remote endpoint must be refused");
        let message = err.to_string();
        assert!(message.contains("forecast URL must use https://"));
        assert!(message.contains("http://example.com/forecast"));
    }

    #[tokio::test]
    async fn build_http_client_refuses_cleartext_requests_outside_loopback_setups() {
        let client = build_http_client("forecast", TIMEOUT, &["https://example.com/ok"])
            .expect("https endpoint is trusted");
        let err = client
            .get("http://example.com/")
            .send()
            .await
            .expect_err("client must be https-only");
        assert!(err.is_builder(), "rejected before any network use: {err:?}");
    }

    #[tokio::test]
    async fn build_http_client_does_not_follow_redirects() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(
                ResponseTemplate::new(302).insert_header("location", "https://example.com/"),
            )
            .expect(1)
            .mount(&server)
            .await;

        let client = build_http_client("forecast", TIMEOUT, &[server.uri().as_str()])
            .expect("loopback endpoint is trusted");
        let response = client.get(server.uri()).send().await.expect("response");
        assert_eq!(response.status(), 302);
    }

    #[test]
    fn untrusted_url_error_strips_terminal_control_sequences() {
        let err = ensure_trusted_url("forecast", "http://evil.example/\u{1b}[2J")
            .expect_err("cleartext endpoint");
        assert!(!err.to_string().contains('\u{1b}'));
    }

    #[test]
    fn trusted_override_accepts_https_and_loopback_http() {
        assert!(is_trusted_override_url("https://example.com/formula.rb"));
        assert!(is_trusted_override_url("http://127.0.0.1:8080/f.rb"));
        assert!(is_trusted_override_url("http://localhost/f.rb"));
        assert!(is_trusted_override_url("http://[::1]:8080/f.rb"));
        assert!(is_trusted_override_url("  https://example.com  "));
    }

    #[test]
    fn trusted_override_rejects_lookalike_hosts_and_other_schemes() {
        assert!(!is_trusted_override_url(
            "http://127.0.0.1.attacker.example/f.rb"
        ));
        assert!(!is_trusted_override_url(
            "http://localhost.attacker.example/f.rb"
        ));
        assert!(!is_trusted_override_url("http://example.com/f.rb"));
        assert!(!is_trusted_override_url("ftp://example.com/f.rb"));
        assert!(!is_trusted_override_url("not a url"));
    }
}
