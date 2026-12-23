# terminal weather

[![CI](https://github.com/markpasternak/terminal-weather/actions/workflows/ci.yml/badge.svg)](https://github.com/markpasternak/terminal-weather/actions/workflows/ci.yml)
[![Codacy Badge](https://app.codacy.com/project/badge/Grade/b1cd0d1c4dbb4fc2aaed5852536d50b0)](https://app.codacy.com/gh/markpasternak/terminal-weather/dashboard?utm_source=gh&utm_medium=referral&utm_content=&utm_campaign=Badge_grade)
[![Release](https://img.shields.io/github/v/release/markpasternak/terminal-weather?sort=semver)](https://github.com/markpasternak/terminal-weather/releases)
[![Homebrew](https://img.shields.io/badge/homebrew-tap-FBB040?logo=homebrew&logoColor=white)](https://github.com/markpasternak/homebrew-tap)
[![License](https://img.shields.io/badge/license-GPL--3.0--only-blue)](LICENSE)

Weather, in your terminal. Animated by default, scriptable when you need text, and packaged for a quick Homebrew install.

![terminal weather demo](assets/screenshots/demo.webp)

- **Weather-native motion**: cinematic, standard, reduced, and off presets with condition-aware hero, loading, and landmark scenes
- **Three forecast panels**: current conditions, hourly detail in table or chart form, and a seven-day outlook
- **Multiple hero visuals**: `atmos-canvas`, `gauge-cluster`, and `sky-observatory`
- **Script-friendly mode**: `--one-shot` prints a colored forecast snapshot (current conditions, alerts, 24-hour temperature strip, rain chance, multi-day outlook) or structured JSON via `--format json`
- **Location UX that fits the terminal**: auto-detect on interactive launch, city picker, recent locations, and command bar support
- **Terminal-aware themes**: 21 themes with TrueColor, 256-color, and 16-color fallback, including a forecast-driven `auto` palette
- **Quiet update awareness**: subtle in-app Homebrew upgrade hint when a newer release is available

---

## Install

**Homebrew (recommended):**
```bash
brew tap markpasternak/tap
brew install markpasternak/tap/terminal-weather
```

Upgrade later with:
```bash
brew upgrade markpasternak/tap/terminal-weather
```

**Build from source** (requires Rust stable):
```bash
git clone https://github.com/markpasternak/terminal-weather.git
cd terminal-weather
cargo build --release
# binary: target/release/terminal-weather
```

Requires a UTF-8 terminal. TrueColor gives the best result, but the app falls back cleanly on more limited terminals.

---

## Usage

### Interactive

```bash
terminal-weather
terminal-weather Stockholm
terminal-weather --units fahrenheit Tokyo
terminal-weather --lat 59.3293 --lon 18.0686
```

If you launch the full TUI without a city, the app first tries GeoIP auto-location and falls back to Stockholm if that lookup fails.

### Customization

```bash
terminal-weather --theme midnight-cyan --hero-visual gauge-cluster "San Diego"
terminal-weather --hero-visual sky-observatory --motion cinematic London
terminal-weather --motion reduced London
terminal-weather --ascii-icons --no-animation Reykjavik
terminal-weather --nerd-font Stockholm
terminal-weather --demo   # your settings stay as they are
```

### Scripts And Automation

```bash
terminal-weather --one-shot Tokyo
terminal-weather --one-shot "San Francisco"
terminal-weather --one-shot --days 3 Tokyo
terminal-weather --one-shot --format json Tokyo | jq '.current.temperature'
terminal-weather --one-shot --format json | jq -r '.daily[] | "\(.date) \(.condition)"'
```

`--one-shot` is non-interactive. Like the TUI, it auto-detects your location via GeoIP when you omit the city, falling back to Stockholm. Colored output is used when stdout is a terminal (`--color`/`NO_COLOR`/`TERM=dumb` are honored); piped output stays plain.

`--format json` emits a stable schema (`schema_version: 1`) with location, current conditions, 24 hourly entries, daily forecast, air quality, and derived alerts — ready for `jq`, status bars, and automation.

**Shell completions:**

```bash
terminal-weather --completions bash > /usr/local/etc/bash_completion.d/terminal-weather
terminal-weather --completions zsh > ~/.zfunc/_terminal-weather
terminal-weather --completions fish > ~/.config/fish/completions/terminal-weather.fish
```

`--config-path` prints where settings are stored and exits.

### CLI options

```text
terminal-weather [OPTIONS] [CITY]

Arguments:
  [CITY]  City name. Auto-detects via IP if omitted (both interactive and --one-shot), falling back to Stockholm.

Options:
  --units <celsius|fahrenheit>
  --fps <N>                             15..60 (default: 30)
  --motion <cinematic|standard|reduced|off>
  --no-animation                        Alias for --motion off
  --reduced-motion                      Alias for --motion reduced
  --no-flash                            Disable thunder flash
  --ascii-icons                         Force ASCII icons
  --emoji-icons                         Force emoji icons
  --nerd-font                           Use Nerd Font weather icons
  --color <auto|always|never>           Color policy (default: auto)
  --no-color                            Alias for --color never
  --hourly-view <table|hybrid|chart>    Hourly panel mode
  --theme <THEME>                       Theme (default: auto)
  --hero-visual <atmos-canvas|gauge-cluster|sky-observatory>
  --full-screen                         Start with the scene on the whole terminal
  --sound <off|weather|noise>           Play the sound of the weather (default: off)
  --country-code <ISO2>                 Geocode bias (e.g. SE, US)
  --lat <FLOAT>                         Direct latitude (requires --lon)
  --lon <FLOAT>                         Direct longitude (requires --lat)
  --forecast-url <URL>                  Override forecast API base URL
  --air-quality-url <URL>               Override air-quality API base URL
  --refresh-interval <secs>             Default: 600
  --one-shot                            Print snapshot to stdout and exit
  --format <text|json>                  One-shot output format (default: text)
  --days <1-7>                          Forecast days in one-shot output (default: 7)
  --completions <SHELL>                 Generate shell completions and exit
  --config-path                         Print the settings file path and exit
  --demo                                Run scripted showcase and exit
  --help
  --version
```

Available themes: `auto` `aurora` `midnight-cyan` `aubergine` `hoth` `monument` `nord` `catppuccin-mocha` `mono` `high-contrast` `dracula` `gruvbox-material-dark` `kanagawa-wave` `ayu-mirage` `ayu-light` `poimandres-storm` `selenized-dark` `no-clown-fiesta` `tokyo-night-storm` `rose-pine-moon` `everforest-dark`

### Keybindings

**Global**

| Key | Action |
|-----|--------|
| `q` / `Esc` | Quit |
| `Ctrl+C` | Immediate quit |
| `?` / `F1` | Help overlay |
| `Ctrl+L` | Force full redraw |
| `r` | Manual refresh |
| `v` | Cycle hourly view (Chart -> Table -> Hybrid) |
| `h` | Cycle hero visual (Atmos Canvas -> Gauge Cluster -> Sky Observatory) |
| `z` | Full screen: the scene on the whole terminal |
| `m` | Sound: weather, weather over soft noise, off |
| `-` / `+` | Volume |
| `s` | Settings panel |
| `l` | City switcher |
| `f` / `c` | Switch to Fahrenheit / Celsius |
| `←` / `→` | Move hourly cursor |
| `Home` / `End` | Jump hourly cursor to now / last hour |
| `Tab` / `Shift+Tab` | Cycle panel focus (Current / Hourly / 7-Day) |
| `:` | Open command bar (when enabled in Settings) |
| `1..5` | Select ambiguous location |

**Full screen:** `←`/`→` travel hour by hour through the forecast, `Space` plays it as a time-lapse, `Home`/`End` jump to now / the last hour, `h` changes the picture, `Esc` goes back to now and then to the panels. The clock and the weather fade out after a few seconds; any of these keys brings them back.

**Sound:** rain, wind, thunder, water, birds at dawn, crickets on warm nights and an owl now and then. The app makes all of it up while it plays, there are no recordings, and it follows the weather and the hour on screen, also during a time-lapse. It is off until you press `m`, and the app remembers your choice. macOS and Windows need nothing extra. On Linux it plays through `pacat`, `pw-cat`, `aplay` or `play`, whichever is installed.

**Settings panel:** `↑`/`↓` navigate in visual order, `←`/`→` or `Enter` change a value, `s` or `Esc` close

**City switcher:** type to filter your recent places or search for a new one, `Enter` go, `↑`/`↓` pick, `1..9` quick-switch, `Delete` remove the picked place, `Ctrl+Z` bring it back, `Esc` close

Recent-location navigation wraps around, and searches keep the picker open so you can refine input without reopening it.

**Command bar:** `:city <name>`, `:theme <name>`, `:hero atmos-canvas|gauge-cluster|sky-observatory`, `:view table|hybrid|chart`, `:full`, `:sound off|weather|noise`, `:volume 0-100`, `:units c|f`, `:refresh`, `:quit`. The bar lists what fits while you type. `Tab` and `Shift+Tab` go through it, with a live preview of themes, and `↑`/`↓` bring back earlier commands. The first letters are enough if they are unique, so `:q` quits.

If a fetch fails, the error state now shows direct keyboard actions so recovery does not require guesswork.

---

## Configuration

Settings persist to `~/.config/terminal-weather/settings.json`. The last forecasts of your recent places are kept next to it in `forecasts.json`, so the app starts at once with what the forecast says about the current hour, also without a network, and fetches a new one meanwhile. A value that the app cannot read falls back to its default, and the file as it was is kept as `settings.json.bak`. Override the directory with `TERMINAL_WEATHER_CONFIG_DIR`. The legacy `ATMOS_TUI_CONFIG_DIR` name still works for compatibility.

Persisted values include units, theme, motion mode, thunder flash, icon mode, inline hints, command bar enabled/disabled, hourly view, hero visual, sound and volume, refresh interval, recent locations, and update-check metadata (`last_update_check_unix`, `last_seen_latest_version`).

Color detection falls back from TrueColor to xterm-256 to 16-color based on `COLORTERM` and `TERM`. `NO_COLOR` is honored when color mode is `auto`.

API endpoint overrides:

- `TERMINAL_WEATHER_FORECAST_URL` sets the forecast endpoint
- `TERMINAL_WEATHER_AIR_QUALITY_URL` sets the air-quality endpoint
- `--forecast-url` and `--air-quality-url` override those environment variables for the current run

Update-check controls:

- `TERMINAL_WEATHER_DISABLE_UPDATE_CHECK=1` disables the background Homebrew update check
- `TERMINAL_WEATHER_UPDATE_FORMULA_URL=<url>` overrides the Homebrew formula source for testing

Precedence is: CLI flag -> environment variable -> built-in default URL.

Custom endpoints must stay Open-Meteo compatible with the same query parameters and response shape. They must use `https://`, because requests carry your coordinates; plain `http://` is accepted only for `localhost` and other loopback addresses. Anything else is reported as an error instead of being used.

---

## Privacy

When you launch the interactive app without a city, `terminal-weather` may send your IP address to [ipapi.co](https://ipapi.co/) to estimate your location. Pass a city name or `--lat` and `--lon` to skip that lookup entirely.

Forecast and forward-geocoding requests go to [Open-Meteo](https://open-meteo.com/). Reverse geocoding for coordinate-based locations goes to [Nominatim](https://nominatim.openstreetmap.org/). The app also may fetch the Homebrew formula from `raw.githubusercontent.com` to check whether a newer release exists. That update check is throttled to once every 24 hours, has a short timeout, ignores quiet failure cases, and can be disabled with `TERMINAL_WEATHER_DISABLE_UPDATE_CHECK=1`.

Remote text from GeoIP and geocoding responses is sanitized before it reaches the UI, and network requests use bounded timeouts and payload limits. No account or API key is required. The app keeps your settings, your recent places and their last forecasts in its config directory on your machine, readable only by you, and nothing else. Removing a place removes its forecast too.

---

## What's New in v0.9.0

- **A smarter auto theme**: `--theme auto` now responds to time-of-day, forecast signals, and incoming weather pressure instead of using a simpler condition/day split.
- **Three new manual palettes**: Tokyo Night Storm, Rose Pine Moon, and Everforest Dark expand the preset catalog without changing the CLI surface.
- **A refreshed sky observatory**: the landmark scene now shows clearer celestial guides, a structured horizon band, richer sunrise and daylight summaries, and denser weather lanes.
- **More consistent live theming**: hourly and daily panels now resolve from the same forecast-aware theme path as the rest of the dashboard.
- **Small release-engineering cleanup**: docs and local tooling were tightened up so the release path stays quieter and easier to verify.

For the full release narrative, see [CHANGELOG.md](CHANGELOG.md).

---

## Contributing

Bug reports and pull requests are welcome. [Open an issue](https://github.com/markpasternak/terminal-weather/issues) before sending a PR for a larger bug or feature change.

To contribute code:

1. Fork the repo and create a branch from `main`
2. Make your changes
3. Run `./scripts/check.sh`
4. Open a pull request against `main`

The maintainer reviews and merges all PRs. Direct pushes to `main` are restricted.

### Local Quality Gate

```bash
./scripts/check.sh             # structured summary (default)
./scripts/check.sh --verbose   # full tool output
```

The script checks formatting, linting, pedantic Clippy, complexity, duplication, tests, release build, and coverage, then prints a final report that labels each check as required or recommended.

Checks that depend on optional tooling are auto-skipped when the tool is missing. Install everything for full coverage:

```bash
cargo install --locked rust-code-analysis-cli --version 0.0.25
cargo install --locked cargo-dupes --version 0.2.1
cargo install --locked cargo-llvm-cov --version 0.8.5
# install jq via your package manager (brew install jq / apt install jq)
```

---

## Attribution & License

Weather and forward geocoding data: [Open-Meteo](https://open-meteo.com/)

Reverse geocoding: [Nominatim](https://nominatim.openstreetmap.org/) powered by OpenStreetMap data.  
OpenStreetMap data attribution: [Data © OpenStreetMap contributors](https://www.openstreetmap.org/copyright) (ODbL 1.0).

Licensed under [GPL-3.0-only](LICENSE).
