use std::net::IpAddr;

use anyhow::Context;
use reqwest::Url;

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

pub(crate) fn apply_loopback_proxy_policy(
    builder: reqwest::ClientBuilder,
    urls: &[&str],
) -> reqwest::ClientBuilder {
    if urls.iter().copied().any(should_bypass_proxy) {
        builder.no_proxy()
    } else {
        builder
    }
}

fn should_bypass_proxy(url: &str) -> bool {
    Url::parse(url).ok().is_some_and(|parsed| {
        parsed.host_str().is_some_and(|host| {
            host.eq_ignore_ascii_case("localhost")
                || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
        })
    })
}

/// Accepts an endpoint override only when it is HTTPS, or plain HTTP to a
/// loopback host (for local testing). Parses the URL instead of prefix
/// matching so hosts like `127.0.0.1.attacker.example` are rejected.
pub(crate) fn is_trusted_override_url(url: &str) -> bool {
    Url::parse(url.trim()).is_ok_and(|parsed| match parsed.scheme() {
        "https" => true,
        "http" => parsed.host_str().is_some_and(|host| {
            host.eq_ignore_ascii_case("localhost")
                || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
        }),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::is_trusted_override_url;

    #[test]
    fn trusted_override_accepts_https_and_loopback_http() {
        assert!(is_trusted_override_url("https://example.com/formula.rb"));
        assert!(is_trusted_override_url("http://127.0.0.1:8080/f.rb"));
        assert!(is_trusted_override_url("http://localhost/f.rb"));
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
