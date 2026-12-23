# Changelog

## [Unreleased]

`terminal-weather` unreleased work focuses on the scriptable surface and defense-in-depth. One-shot output grows from a plain snapshot into a colored dashboard with a machine-readable twin, and the network/config paths pick up several hardening fixes.

### Highlights

- `--one-shot` output is now styled and much richer: colored temperatures, wind direction, sunrise/sunset, UV, air quality, derived weather alerts, a next-change insight line, a colored 24-hour temperature strip with rain-chance band, and per-day min/max range bars scaled to the week.
- New `--format json` emits a stable versioned schema (location, current, 24 hourly entries, daily, air quality, alerts) for `jq`, status bars, and automation.
- One-shot now auto-detects your location via GeoIP when the city is omitted, matching interactive behavior, and honors `--forecast-url`/`--air-quality-url` overrides.
- New `--days <1-7>`, `--completions <shell>` (bash/zsh/fish/etc. via clap_complete), and `--config-path` flags.

### UX and quality improvements

- One-shot color respects `--color`, `NO_COLOR`, `TERM=dumb`, and TTY detection, so piped output stays clean.
- Fetch errors now lead with an actionable hint ("Can't reach the weather service - check your connection") while preserving the technical detail; unknown-city errors suggest the next step.
- When GeoIP auto-detection fails, the footer now says so instead of silently showing Stockholm.
- `Home`/`End` jump the hourly cursor to now / the last hour, and the wide footer advertises the `F/C` unit toggle.

### Security

- Text sanitization now also strips Unicode bidi controls and zero-width characters from network-sourced names, closing a Trojan-Source-style spoofing vector.
- The update-check URL override is validated by parsing the URL (scheme and exact loopback host) instead of prefix matching; the GeoIP endpoint override (`TERMINAL_WEATHER_GEOIP_URL`) uses the same rule.
- Settings are written atomically (temp file + rename), so a crash can no longer truncate `settings.json`.
- Forecast, geocoding, and GeoIP clients no longer follow HTTP redirects.
- `--forecast-url`, `--air-quality-url`, and their environment variables must be HTTPS or loopback again. The check was dropped by accident, so location coordinates could be sent in cleartext. Untrusted endpoints now fail with a clear error.
- All HTTP clients, including the update check, share one hardened configuration: HTTPS only, no redirects, bounded time and response size.
- Dependencies with 20 published advisories (TLS, HTTP/2, JSON, and URL parsing among them) are updated to patched releases, and a scheduled workflow now audits them.
- Settings are written through an unpredictable, exclusively created temp file, so a planted symlink cannot redirect the write. Saved places are validated and cleaned on load.
- CI exposes the Codacy tokens only to the upload step instead of to every build script and test.

### Maintenance

- One-shot rendering moved to a dedicated `src/one_shot.rs` module; sparkline/block-ramp math and the capped HTTP body reader are now shared helpers instead of five copies.
- Removed the unused `thiserror` dependency, dead theme-spec fields, and production `expect()` calls in the auto palette.

## [0.9.0] - 2026-03-07

`terminal-weather` 0.9.0 is a release about atmosphere and clarity. It makes the app's palette more responsive to live weather, adds a few stronger manual theme choices, and gives the sky observatory a denser, more readable dashboard of its own.

### Highlights

- Auto theme is now weather-aware in a more literal way: it reacts to time of day, cloud cover, rain and snow pressure, fog, and short-horizon forecast signals instead of relying on the older coarse mapping.
- Three new preset themes have been added: Tokyo Night Storm, Rose Pine Moon, and Everforest Dark.
- The sky-observatory hero has been rebuilt with clearer celestial positioning, a structured observatory band, richer sunrise and daylight summaries, and stronger weather and precipitation lanes.

### UX and quality improvements

- Hourly and daily panels now resolve their theme through the live forecast path more consistently, so auto theming behaves the same way across the dashboard.
- Theme metadata has been reorganized so labels, mood notes, and palette specs stay aligned as the preset catalog grows.
- The CLI help and docs now reflect the expanded theme list, while `--one-shot` and the rest of the command surface remain unchanged.

### Maintenance

- Release tooling and local analysis scripts have been cleaned up so the quality gate runs without the recent warning noise.
- Internal `.jules` path casing has been normalized for consistency in local tooling and workspace references.

## [0.8.0] - 2026-03-06

`terminal-weather` 0.8.0 is a release about feel and trust. It makes the dashboard more alive on screen, more readable in the hourly pane, easier to recover when a fetch or search goes sideways, and stricter about the network data it accepts.

### Highlights

- Cinematic motion now drives the hero, loading states, landmark scenes, and panel transitions with weather-aware choreography instead of isolated effects.
- The hourly chart has been expanded and rebalanced so temperature trends, precipitation, and scale placement read more clearly at common terminal sizes.
- Loading and scene transitions are more deliberate across the dashboard, which makes the UI feel more cohesive during refreshes and startup.
- The demo recording workflow has been restored so release visuals can stay current with the shipped experience.

### UX and quality improvements

- Error states now show actionable keyboard shortcuts so it is clear how to retry, change settings, or exit.
- The city picker is easier to work with: searches keep the picker open, recent-location navigation wraps around, quick-switching is faster, and the input shows a character counter.
- Coordinate validation is stricter for `--lat` and `--lon`, which gives faster feedback on invalid input.
- Shortcut labels and settings navigation are more consistent with what the UI already shows on screen.
- `--one-shot` and other CLI paths continue to benefit from smaller parsing and allocation improvements without changing their output format.

### Hardening and reliability

- API clients now enforce tighter request timeouts and response size limits, which reduces the chance that a slow or oversized upstream response can hang or flood the app.
- HTTP client configuration is locked down more consistently, including versioned user-agent behavior and stronger failure handling during client setup.
- Update checks against the Homebrew formula now use tighter timeouts and payload limits, and stay quiet when they fail or find no update.
- GeoIP and geocoding text is sanitized before display, including control-character filtering and stricter field-length handling for remote data.
- Config-directory handling is more defensive, which reduces the risk of creating or using unsafe local paths.
