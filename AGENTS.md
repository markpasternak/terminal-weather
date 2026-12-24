# AGENTS.md

Agent instructions for `terminal-weather`, an animated Rust terminal weather app with both an interactive TUI and a `--one-shot` CLI mode.

---

## Project Overview

This is a single-binary Rust 2024 project built around:

- `ratatui` + `crossterm` for terminal rendering and input
- `tokio` for async tasks and timers
- `reqwest` + `serde` for Open-Meteo, geocoding, geo-IP, and update-check HTTP calls
- `clap` + `clap_complete` for CLI parsing and shell completions
- `anyhow` for error handling
- Test tooling: `insta`, `proptest`, `wiremock`
- Optional local analysis tooling: `jq`, `rust-code-analysis-cli` `0.0.25`, `cargo-dupes` `0.2.1`, `cargo-llvm-cov` `0.8.5`

Two runtime paths matter:

- Interactive TUI: launched normally, with async event loop, rendering, overlays, settings persistence, and background update checks
- One-shot mode: `--one-shot`, which resolves a location, fetches a forecast, prints a styled text snapshot or `--format json` to stdout, and exits without entering the TUI

---

## Commands

Run this before calling work complete:

```bash
./scripts/check.sh
```

Useful variants:

```bash
./scripts/check.sh --verbose
cargo check --all-targets --all-features
cargo test --all --all-features
cargo run -- Stockholm
cargo run -- --demo
cargo run -- --one-shot Stockholm
```

Install optional tooling once for full local coverage:

```bash
cargo install --locked rust-code-analysis-cli --version 0.0.25
cargo install --locked cargo-dupes --version 0.2.1
cargo install --locked cargo-llvm-cov --version 0.8.5
# install jq via brew/apt/etc.
```

`./scripts/check.sh` classifications:

| Step | Classification |
|------|---------------|
| `cargo fmt --all -- --check` | REQUIRED |
| `cargo clippy --all-targets --all-features -- -D warnings` | REQUIRED |
| `cargo clippy --all-targets --all-features -- -D warnings -D clippy::pedantic ...` | REQUIRED |
| `scripts/complexity-gate.sh` | REQUIRED |
| `cargo check --all-targets --all-features` | REQUIRED |
| `cargo test --all --all-features` | REQUIRED |
| `cargo build --release` | REQUIRED |
| `scripts/duplication-gate.sh` | RECOMMENDED |
| `scripts/complexity-audit.sh` | RECOMMENDED |
| `scripts/coverage.sh` | RECOMMENDED |
| `scripts/file-length-audit.sh` | RECOMMENDED |

Checks that require optional tooling auto-skip with install hints.

Current local thresholds:

- Complexity gate: cyclomatic `< 20`, cognitive `< 30`, MI `>= 30`
- Complexity audit: file NLOC medium `> 500`, critical `> 1000`; function NLOC medium `> 50`, critical `> 100`
- Duplication gate: advisory by default unless `TW_DUPES_ENFORCE=1`
- Coverage gate: line `>= 85%`, function `>= 85%`, branch `>= 75%`
- File-length audit: warns on Rust files over `500` lines

Update snapshots only when UI changes are intentional:

```bash
INSTA_UPDATE=always cargo test --all --all-features
```

---

## Source Map

Prefer these as anchors when exploring:

```text
src/
  main.rs                 # CLI entrypoint
  lib.rs                  # interactive runtime + mode dispatch
  one_shot.rs             # non-interactive --one-shot rendering (text + JSON)
  cli.rs                  # clap definitions and validation
  update.rs               # background Homebrew update-check logic
  terminal_check.rs       # --check: what the terminal can do, and what to change
  app/
    events.rs             # AppEvent enum, input and refresh tasks
    demo.rs               # the walkthrough of --demo, with made-up weather
    settings.rs           # persisted settings and config path resolution
    state.rs              # AppState/AppMode and shared state
    state/                # async, fetch, input, and UI state handlers
  data/
    forecast.rs           # Open-Meteo forecast + AQI client
    geocode.rs            # forward/reverse geocoding
    geoip.rs              # IP-based location lookup
  domain/
    weather.rs            # weather domain surface, re-exports
    weather/              # types, conversions, insights, tests
    alerts.rs             # alert domain types
  resilience/
    backoff.rs            # retry scheduling
    freshness.rs          # stale/offline freshness semantics
  sound/                  # synthesized weather sounds and the way to the loudspeaker
  ui/
    mod.rs                # render entrypoint and overlays
    blocks.rs             # shared block-ramp sparkline primitives
    animation.rs          # motion tiers and transitions
    layout.rs             # responsive layout rules
    particles.rs          # particle engine
    pixel/                # true-colour pixel canvas: 2x2 pixels per cell plus glyphs
    narrative.rs          # weather narrative text
    theme/                # palette/capability resolution
    widgets/              # hero, hourly, daily, alerts, help, settings, pickers, landmarks

assets/
  gallery/                # CC0 paintings for the Gallery view, and where each is from

tests/
  render_snapshots.rs
  flows.rs
  freshness_integration.rs
  geocode_ambiguity.rs
  property_range_bar.rs
  caching.rs

scripts/
  check.sh
  complexity-gate.sh
  complexity-audit.sh
  duplication-gate.sh
  coverage.sh
  file-length-audit.sh
  record-demo.sh          # records --demo for the README and the site, see record-demo/
  site-pictures.sh        # makes the picture for shared links and the phone icon, see site-pictures/
```

Do not mirror this tree mechanically in new docs or comments. It changes often.

The documentation site is `docs/`, as GitHub Pages builds it from there (Jekyll, no other build step):

- `guide.md` is the reference for keys, commands, options and terminals. Change it together with the app, and keep the README short
- `media/sky/` has one capture of full screen per hour of a day, `assets/site.js` says what the weather is in each
- Every page sets its own `title` and `description`, for search engines and for previews in chats. The picture in the previews is `media/share.jpg`, 1200 by 630

---

## Architecture Contracts

State machine:

- `Loading` -> `SelectingLocation` -> `Ready` -> `Error` -> `Quit`

Core event model:

- `Bootstrap`
- `TickFrame`
- `TickRefresh`
- `ForceRedraw`
- `Input`
- `FetchStarted`
- `GeocodeResolved`
- `AutoLocateFailed`
- `FetchSucceeded`
- `FetchFailed`
- `UpdateCheckFinished`
- `Caption`
- `Quit`

Important boundaries:

- `src/data/` owns HTTP DTO parsing and external API interactions
- `src/domain/` owns app-facing weather and alert types
- `src/ui/` should consume domain/app state, not raw API DTOs
- `src/update.rs` is separate from forecast fetching; do not couple update-check behavior into weather clients
- `src/lib.rs` is the split point between interactive mode and `--one-shot`

Rendering model:

- The loop in `src/lib.rs` owns frame timing; `AppState::frame_interval` picks the rate from what is on screen
- Time animations with `animation_clock.elapsed_seconds`, never by counting frames, because the frame rate varies
- `ui::render` composes the main panels, status badge, footer/command bar, and modal overlays
- All panels take their colours from `resolved_theme`; the auto theme derives them from the sky at the place and keeps panels dark. On 16 colours every theme draws on black, or on white in a light theme (`theme/basic16.rs`)
- Hero rendering owns its background gradient and particle paint path. `hero/scene_panel.rs` fills the whole hero with a picture: its text columns are the `Stage` margin, where the scene is only a hint
- While there is no forecast, `widgets/waiting.rs` fills the terminal: a sunrise while loading, a foggy evening after an error. It also draws terminals below 20x10, and centers plain text on 16 colours. The panels themselves always get a `ForecastBundle`
- `widgets/scene.rs` takes colour out of every scene when the forecast is stale or offline
- The four hero visuals are the landscape (`vista/`), paintings (`vista/gallery.rs`), round instruments in front of the landscape (`hero/dials.rs`) and one day of sun and moon (`vista/dome.rs`). On 16 colours they use the character scenes in `widgets/landmark/`, and paintings become the landscape
- Paintings are listed in `vista/gallery/collection.rs` with their weather and skyline. Ship only works that a museum shares as CC0 and whose painter died more than 70 years ago, and add each to `assets/gallery/README.md`. Whatever cannot be shown as a painting falls back to the landscape
- The text of the hero is `hero/calm.rs` by default and `hero/tidy.rs` with `Details::All` (key D). Warnings belong to the alert strip below the hero, not in the text
- Use `shared::panel_block` for panel and dialog frames
- The Atmos canvas is a pixel scene (`widgets/landmark/vista/`) on true-colour and 256-colour terminals, and falls back to the character scene (`widgets/landmark/atmos/`) on 16 colours
- Terminals made with xterm.js (VS Code) cache every symbol in every pair of colours. `SteppedTrueColor` gives them few colours, so never send blends to a terminal without `Rgb::to_color`
- On 256 colours `pixel/canvas/palette.rs` mixes missing colours from two that exist, in a fixed pattern, so that skies show no bands
- Backdrop layers in a scene use the slow clock so `VistaCache` can reuse them; only falling rain, snow and hail run every frame
- The hourly panel draws one scene per hour (`hourly/sky.rs`), Hybrid adds a card per part of the day (`hourly/parts.rs`), and Table has the same sky dimmed behind it. On 16 colours all three use their character versions
- The 7-day panel is a panorama: one scene per day over one skyline, drawn through `PanoramaCache`. `daily/week.rs` falls back to the table in small panels and on 16 colours
- Full screen (`widgets/full_screen.rs`, state in `app/state/full_screen.rs`) draws the same hero pictures over the whole terminal. Trips through the forecast go through `ForecastBundle::ahead`, so everything that draws from `AppState::weather_on_screen` follows them
- Dialogs (selector, settings, city picker, help) open through `widgets/dialog.rs`: frosted glass over the dimmed scene, or a filled box on 16 colours. `widgets/places.rs` draws cities as cards with a small window on their sky

Command bar:

- `app/state/commands.rs` has one table with every command, its help and its values. The list above the bar, completion and error messages all come from it
- `app/state/command_line.rs` holds the typed line and earlier commands. `AppState::theme_on_screen` returns the theme that Tab is previewing, so draw with it and not with `settings.theme`

Sound (`src/sound/`):

- Nothing is recorded: `synth.rs` mixes the voices in `voices/` sample by sample, on the audio thread, so it must not allocate, lock or block there
- `ambience.rs` turns a `ForecastBundle` into loudness per voice. The app sends that and lightning strikes as `Cue`s over a channel, see `app/state/sound.rs`
- `speaker/native.rs` plays through `cpal` on macOS and Windows. `speaker/player.rs` pipes samples into `pacat`, `pw-cat`, `aplay` or `play` everywhere else, so Linux builds need no ALSA headers
- Sound is off by default. Tests must never open a real output

Persistence/config:

- Runtime settings live in `settings.json`, the last forecasts of the recent places in `forecasts.json` next to it (`app/forecast_store.rs`)
- `forecast_cache` holds forecasts as they were fetched. `AppState::weather` may be moved on to the current hour (`app/state/saved_forecasts.rs`), so never put it into the cache
- Config path precedence is `TERMINAL_WEATHER_CONFIG_DIR` -> legacy `ATMOS_TUI_CONFIG_DIR` -> `~/.config/terminal-weather/settings.json`, and on Windows `%APPDATA%\terminal-weather\settings.json`

---

## Code Style

Match the surrounding file before introducing new patterns.

Prefer:

- typed enums over stringly flags
- `anyhow` with descriptive `.context(...)` for error propagation
- small, direct helpers over speculative abstractions
- borrowing over unnecessary cloning
- descriptive names over short names

Avoid:

- `unwrap()` / `expect()` outside tests
- dead code
- dependency additions for trivial needs
- manual snapshot editing
- mixing unrelated refactors into a focused fix

Naming:

- types: `PascalCase`
- files/modules: `snake_case`
- keep naming aligned with adjacent modules

---

## Testing

- Every non-trivial behavior change needs a test, or an intentional snapshot update
- Prefer local unit tests in the same file unless the module is already split into a dedicated `tests.rs`
- Integration flows belong in `tests/`
- Snapshot coverage lives in `tests/render_snapshots.rs`
- Do not delete tests to get green; fix the behavior or the expectation

When a UI change is intentional, update snapshots with `INSTA_UPDATE=always cargo test --all --all-features` and review the diff.

---

## Git Workflow

- Work on `main`
- Keep commits atomic
- Use commit subjects like `feat: ...`, `fix: ...`, `refactor: ...`, `chore: ...`, `docs: ...`, `test: ...`
- A merge that changes the version in `Cargo.toml` publishes it: `tag-release.yml` tags it and starts the release, up to Homebrew. Change the version only to release, together with `Cargo.lock` and the heading in `CHANGELOG.md`
- Never force-push unless explicitly told
- Never commit secrets, `.env`, `target/`, `.claude/`, or `.agent/`
- Run the full quality gate before committing

---

## Boundaries

Do not change these without explicit instruction:

- `Cargo.lock` version pins
- release profile tuning in `Cargo.toml`
- committed snapshots in `tests/snapshots/` unless produced and reviewed through the test flow
- real user config under `~/.config/terminal-weather/`

---

## Working Rules

For multi-step work:

- make a short plan before editing
- verify facts against the repo before changing docs or architecture-sensitive code
- prefer the smallest change that solves the real problem
- use subagents selectively for focused exploration or parallel analysis
- state assumptions and proceed unless the missing information is risky or product-significant
- fix root causes, not symptoms

Before calling work done:

- run `./scripts/check.sh`
- mention any skipped checks or missing optional tooling
- summarize behavior changes and verification clearly

If something in these instructions conflicts with the repository as checked into source, trust the source and update this file.
