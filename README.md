# terminal weather

[![CI](https://github.com/markpasternak/terminal-weather/actions/workflows/ci.yml/badge.svg)](https://github.com/markpasternak/terminal-weather/actions/workflows/ci.yml)
[![Codacy Badge](https://app.codacy.com/project/badge/Grade/b1cd0d1c4dbb4fc2aaed5852536d50b0)](https://app.codacy.com/gh/markpasternak/terminal-weather/dashboard?utm_source=gh&utm_medium=referral&utm_content=&utm_campaign=Badge_grade)
[![Release](https://img.shields.io/github/v/release/markpasternak/terminal-weather?sort=semver)](https://github.com/markpasternak/terminal-weather/releases)
[![Homebrew](https://img.shields.io/badge/homebrew-tap-FBB040?logo=homebrew&logoColor=white)](https://github.com/markpasternak/homebrew-tap)
[![License](https://img.shields.io/badge/license-GPL--3.0--only-blue)](LICENSE)

Your terminal, as a window on the weather. The forecast for any place on earth, painted with letters and blocks.

![A walkthrough: the panels, cities, themes, and the lake in full screen through a day of weather](assets/screenshots/demo.webp)

```bash
brew install markpasternak/tap/terminal-weather
```

Then type `terminal-weather`, or name a place: `terminal-weather Reykjavik`. You need no account and no key.

**[Read the guide](docs/guide.md)** for every key, command and option.

## What you get

**Scenes that show the forecast.** The sun stands where it stands at the place you look at, clouds are as thick as the forecast says, and rain, snow, fog and lightning come when they come there. Press <kbd>Z</kbd> for full screen, and <kbd>Space</kbd> to play the days ahead as a time-lapse.

![The next hours, with the sky of every hour behind the temperature](docs/media/hours.webp)

![The week, as one landscape under seven skies](docs/media/week.webp)

**Four pictures for now.** <kbd>H</kbd> goes from the landscape to a painting of weather like yours, to eight instruments, and on to a day of sun and moon. There are [100 paintings](assets/gallery/README.md), from Hokusai to Van Gogh, and every day brings another one.

![Rain in front of Paris Street; Rainy Day by Gustave Caillebotte](docs/media/painting-rain.webp)

![A clear day in front of South Wind, Clear Sky by Hokusai](docs/media/painting-clear.webp)

![Eight instruments: temperature, wind, rain, humidity, pressure, UV, sight and air](docs/media/instruments.webp)

![The path of the sun over a day, and the moon in its phase](docs/media/sun-and-moon.webp)

**Few words, or all of them.** The corner says what it is like now and what comes next. <kbd>D</kbd> adds the rest: pressure, humidity, sight, air and charts.

**Colours that follow the sky.** The `auto` theme takes its colours from the weather and the hour. There are 20 other themes if you would rather keep one look.

| A clear morning | A thunderstorm in the evening |
|---|---|
| ![The app on a clear morning, in blue and green](docs/media/clear.webp) | ![The app during a thunderstorm, in dark violet](docs/media/storm.webp) |

**The sound of it.** Press <kbd>M</kbd> for rain, wind, thunder, birds at dawn and crickets at night. The app makes the sounds up while it plays, and they follow the forecast. Sound is off until you ask for it.

**A start without waiting.** The last forecast is on screen at once, also without a network, while a new one is on its way.

**One line for scripts.** `--one-shot` prints the forecast and exits, and `--format json` gives you a stable format for status bars and `jq`:

```bash
terminal-weather --one-shot --format json Stockholm | jq .current.temperature
```

## Which terminals

It runs in any terminal with UTF-8 and with any shell, and draws with the colours that the terminal has:

| Your terminal has | You see | For example |
|---|---|---|
| True colour | Everything, as in the pictures here | Ghostty, iTerm2, kitty, WezTerm, Alacritty, Warp, Windows Terminal, GNOME Terminal, Apple's Terminal from macOS 26 on. VS Code, in fewer shades |
| 256 colours | The same scenes, mixed from the colours there are | Apple's Terminal before macOS 26, tmux without setup |
| 16 colours | Charts, tables and simple drawings | The Linux console |

You need no plugin and no special font. For the pictures, make the window at least 100 columns wide and 40 rows high. `terminal-weather --check` shows what yours can do. The guide has [more on terminals](docs/guide.md#what-your-terminal-needs), including tmux and SSH, and a prompt for your coding agent.

## Install

**macOS and Linux**, with Homebrew:

```bash
brew install markpasternak/tap/terminal-weather
```

**Windows**, or without Homebrew: take the program for your system from the [latest release](https://github.com/markpasternak/terminal-weather/releases/latest).

**From source**, with Rust:

```bash
cargo install --locked --git https://github.com/markpasternak/terminal-weather
```

To see all of it with made-up weather, run `terminal-weather --demo`. It leaves your settings alone.

## Privacy

Places go to [Open-Meteo](https://open-meteo.com/) for the forecast. Without a place, the app asks [ipapi.co](https://ipapi.co/) where you are, and a place given by its coordinates gets its name from [Nominatim](https://nominatim.openstreetmap.org/). Once a day it asks GitHub for a new version. Everything else stays on your machine. The guide says [what is sent when](docs/guide.md#privacy), and how to turn it off.

## Contributing

Bug reports and pull requests are welcome. For a larger change, [open an issue](https://github.com/markpasternak/terminal-weather/issues) first.

1. Fork the repository and make a branch from `main`
2. Make your change, with a test
3. Run `./scripts/check.sh`, or with `--verbose` to see all output
4. Open a pull request against `main`

The script checks format, lints, complexity, duplication, tests and the release build. It skips what it has no tools for, and says how to install them:

```bash
cargo install --locked rust-code-analysis-cli --version 0.0.25
```

```bash
cargo install --locked cargo-dupes --version 0.2.1
```

```bash
cargo install --locked cargo-llvm-cov --version 0.8.5
```

[AGENTS.md](AGENTS.md) describes how the code is built up. What changed in each version is in the [changelog](CHANGELOG.md). How a new one goes out is in [RELEASING.md](RELEASING.md).

## Data and license

Weather and place search by [Open-Meteo](https://open-meteo.com/). Names of coordinates by [Nominatim](https://nominatim.openstreetmap.org/), with [data © OpenStreetMap contributors](https://www.openstreetmap.org/copyright) (ODbL 1.0).

Licensed under [GPL-3.0-only](LICENSE).
