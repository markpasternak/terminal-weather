# Changelog

## [0.11.0] - 2026-12-24

The weather now has less to read and more to look at: a few words where the charts used to be, and 100 paintings.

### New

- **Paintings:** press `H` and a painting of weather like yours takes the place of the landscape, from Hokusai's Red Fuji on a clear day to Caillebotte's umbrellas in the rain. Clouds drift, water moves, and rain and snow fall in front of it. There are 100, all in the public domain, and every day brings another one. `:hero gallery` and `--hero-visual gallery` choose them, too. They need 256 colours or more.
- **All details:** `D` or `:details all` shows pressure, humidity, sight, air and the charts, in columns. Your choice stays.

### Changed

- The corner with the weather now says it in a few words: what it is like, what comes next, and when it rains. Everything else is one `D` away.
- `H` goes from the landscape to a painting first, then to the instruments, and to sun and moon.
- The walkthrough of `--demo` stops at a painting.

### Fixed

- The app no longer announces a change to the weather that is already there.
- `--one-shot --demo` prints the made-up weather of the walkthrough, without a network. It used to ignore `--demo` and fetch a real forecast.

## [0.10.0] - 2026-12-23

The app becomes a window on the weather. Every panel is now a scene that shows what the forecast says, down to the height of the sun and the thickness of the clouds, and there is a full screen and sound to go with it. It starts at once with the last forecast, needs less of your machine, and works in every terminal that the last version worked in.

### Scenes

- The current weather stands in front of a landscape of mountains, a lake and a cabin, drawn in four pixels per character. Sun, moon and stars stand where they stand at the place, and clouds, rain, snow, fog, wind and lightning follow the forecast.
- `H` shows eight instruments, and then one day of sun and moon with its hours of light. The phase of the moon is right now. It was off before.
- The hourly chart has the sky of every hour behind it. *Hybrid* has a card for each part of the day, and the table lies on the same sky, dimmed.
- The 7-day panel is one landscape under seven skies, with the highs and lows as a curve.
- Loading and errors fill the screen with a scene as well, and dialogs open as frosted glass over it. A forecast that is too old loses its colour.
- The `auto` theme takes its colours from the sky at the place and the hour, and keeps the panels dark enough to read.

### New

- **Full screen:** `Z`, `:full` or `--full-screen`. The arrow keys go through the forecast hour by hour, and `Space` plays it as a time-lapse.
- **Sound:** `M` or `--sound` for rain, wind, thunder, water, birds, crickets and an owl, made while they play and in step with the forecast. `-` and `+` change the volume. Sound is off by default. On Linux it plays through `pacat`, `pw-cat`, `aplay` or `play`.
- **Command bar:** it lists what fits while you type, completes with `Tab`, shows themes before you choose them, and remembers earlier commands.
- **City picker:** recent places are cards with a window on their sky. Typing filters them, and `Ctrl+Z` brings back a removed one.
- **Instant start:** the last forecast is on screen at once, also without a network, while the app fetches a new one.
- **Walkthrough:** `--demo` shows the whole app in a minute, with made-up weather and without a network.
- **Scripts:** `--one-shot` has colours, alerts, the next 24 hours and the days ahead, and finds your place if you name none. `--format json` has the same in a stable format, and `--days`, `--completions` and `--config-path` are new.
- **Terminal check:** `--check` shows how many colours your terminal has, and what to change for all of them.
- **Documentation:** a [guide](docs/guide.md) with every key, command and option, and a site around it.

### Changed

- The hourly panel starts as a chart. Your saved choice stays.
- `Delete` in the city picker removes the picked place. It used to remove all of them, which now has its own line in the list.
- Alerts take turns, four seconds each.
- Lightning lights up the sky instead of the whole panel.
- `Home` and `End` go to now and to the last hour, and the footer shows only the keys that fit.
- Errors say what to do next, and the app tells you if it could not find out where you are.

### Fixed

- Options win over saved settings, also when they name a default. `--units celsius` did nothing with Fahrenheit saved.
- Temperature colours and the change over the next 6 hours were wrong in Fahrenheit.
- Windows gets true colour in Windows Terminal and in its console, and keeps its settings, in `%APPDATA%\terminal-weather`.
- `--demo` leaves your saved settings alone. It used to delete them.
- Settings that the app cannot read cost only the values that are wrong, and the file as it was stays as `settings.json.bak`.
- Hero metrics and the hybrid hourly view no longer overlap in small windows.
- A search or a slow network no longer stops the screen, and an old answer no longer replaces a newer one.

### Lighter

- The app draws as often as the scene needs: 20 times a second in the rain, and far less under a clear sky.
- In VS Code and other terminals made with xterm.js, scenes use fewer shades, so that the memory of the terminal stays small.
- 256 colours show the same scenes without bands in the sky, and 16 colours get plain panels on black or white.

### Security

- Dependencies with 20 published advisories (TLS, HTTP/2, JSON and URL parsing among them) are updated, and a scheduled workflow audits them every week.
- `--forecast-url`, `--air-quality-url` and their environment variables must be HTTPS or loopback again. The check was dropped by accident, so location coordinates could be sent in cleartext.
- All HTTP clients share one hardened configuration: HTTPS only, no redirects, bounded time and response size. The addresses for the update check and for GeoIP are parsed and checked in the same way.
- Settings are written to an exclusively created temporary file and then moved, so that neither a crash nor a planted symlink can damage them. Saved places are validated on load, and only you can read the files.
- Names from the network lose Unicode bidi controls and zero-width characters, which could be used to disguise text.
- CI exposes the Codacy tokens only to the upload step instead of to every build script and test.

### For contributors

- Tests also run on macOS and Windows for every pull request.
- `scripts/record-demo.sh` records the walkthrough for the README and the site.
- `cpal` is new for sound on macOS and Windows, and `thiserror` is gone.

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
