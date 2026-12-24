---
layout: guide
title: "terminal weather guide: keys, options and terminals"
description: Every key, command and option of terminal weather, which terminals show it in full colour, and how to set up tmux and SSH.
---

# Guide

## Install

With Homebrew, on macOS and Linux:

```bash
brew install markpasternak/tap/terminal-weather
```

Later, `brew upgrade terminal-weather` gets you the newest version. The app says so in its footer when there is one.

For Windows, or without Homebrew, download the program for your system from the [latest release](https://github.com/markpasternak/terminal-weather/releases/latest). With Rust you can build it yourself:

```bash
cargo install --locked --git https://github.com/markpasternak/terminal-weather
```

## Start

```bash
terminal-weather
terminal-weather Stockholm
terminal-weather --units fahrenheit "San Diego"
terminal-weather --lat 59.3293 --lon 18.0686
```

Without a place, the app guesses where you are from your internet address, and shows Stockholm if it cannot tell. If a name fits several places, it asks which one you mean.

From the second start on, the last forecast is on screen at once, also without a network, while the app fetches a new one. An old forecast has pale scenes and a badge at the top.

`terminal-weather --demo` shows a walkthrough with made-up weather. It leaves your settings alone.

## Keys

| Key | What it does |
|-----|--------------|
| <kbd>←</kbd> <kbd>→</kbd> | Go through the hours |
| <kbd>Home</kbd> <kbd>End</kbd> | Jump to now, or to the last hour |
| <kbd>H</kbd> | Next picture: landscape, painting, instruments, sun and moon |
| <kbd>D</kbd> | All details of the weather now, or only a few |
| <kbd>V</kbd> | Next hourly view: chart, table, parts of the day |
| <kbd>Z</kbd> | Full screen, and back |
| <kbd>L</kbd> | Places |
| <kbd>M</kbd> | Sound: weather, weather over soft noise, off |
| <kbd>-</kbd> <kbd>+</kbd> | Volume |
| <kbd>F</kbd> <kbd>C</kbd> | Fahrenheit, Celsius |
| <kbd>Tab</kbd> | Next panel, with <kbd>Shift</kbd> the one before |
| <kbd>:</kbd> | Command bar |
| <kbd>S</kbd> | Settings |
| <kbd>R</kbd> | Fetch the forecast now |
| <kbd>Ctrl</kbd> <kbd>L</kbd> | Draw the screen anew |
| <kbd>?</kbd> <kbd>F1</kbd> | Help |
| <kbd>Q</kbd> <kbd>Esc</kbd> | Quit |

## Full screen

<kbd>Z</kbd> opens the scene over the whole terminal, and `--full-screen` starts with it. The clock and the weather fade out after a few seconds, and any key below brings them back.

| Key | What it does |
|-----|--------------|
| <kbd>←</kbd> <kbd>→</kbd> | Go hour by hour through the forecast |
| <kbd>Space</kbd> | Play the forecast as a time-lapse, and stop it |
| <kbd>Home</kbd> <kbd>End</kbd> | Jump to now, or to the last hour |
| <kbd>H</kbd> | Next picture |
| <kbd>L</kbd> | Another place, without leaving full screen |
| <kbd>Esc</kbd> | Back to now, then back to the panels |

## Paintings

Press <kbd>H</kbd> once and the landscape becomes a painting of weather like yours: Hokusai's Red Fuji on a clear day, Hiroshige's travellers in the snow, a storm by George Inness. The clouds drift, the water moves, and rain and snow fall in front of it. The picture darkens as the night comes, unless it was painted dark.

There are 100 of them, from Monet and Van Gogh to Hokusai, Turner and the Norwegian Peder Balke. Every day brings another one, and the app says whose it is. All are in the public domain, and [the list](https://github.com/markpasternak/terminal-weather/blob/main/assets/gallery/README.md) links to the museums that shared them. They need 256 colours or more. With 16 colours, or in a small window, you see the landscape instead.

![The weather in front of Wheat Field with Cypresses by Vincent van Gogh](media/painting-clouds.webp)

## Places

<kbd>L</kbd> shows your recent places, each with a small window on its sky. Type to filter them or to search for a new one.

| Key | What it does |
|-----|--------------|
| <kbd>Enter</kbd> | Go to the picked place |
| <kbd>↑</kbd> <kbd>↓</kbd> | Pick another one |
| <kbd>1</kbd> to <kbd>9</kbd> | Go to a place by its number |
| <kbd>Delete</kbd> | Remove the picked place and its forecast |
| <kbd>Ctrl</kbd> <kbd>Z</kbd> | Bring it back |

## Command bar

Press <kbd>:</kbd> and type. The bar lists what fits, <kbd>Tab</kbd> goes through the list, and <kbd>↑</kbd> brings back earlier commands. While you go through the themes, the app already wears them. The first letters of a command are enough if no other command starts with them.

| Command | What it does |
|---------|--------------|
| `:city <name>` | The weather somewhere else |
| `:theme <name>` | Other colours |
| `:hero atmos-canvas`, `gallery`, `gauge-cluster` or `sky-observatory` | Landscape, painting, instruments, or sun and moon |
| `:details few` or `all` | How much there is to read about the weather now |
| `:view chart`, `table` or `hybrid` | How the hours look |
| `:full` | Full screen, and back |
| `:sound weather`, `noise` or `off` | What there is to hear |
| `:volume 0` to `100` | How loud it is |
| `:units c` or `f` | Celsius or Fahrenheit |
| `:refresh` | Fetch the forecast now |
| `:quit` | Leave |

You can turn the bar off in the settings.

## Sound

There is rain, wind, thunder, water, birds at dawn, crickets on warm nights, and an owl now and then. The app makes all of it up while it plays, and it follows the weather and the hour on screen, also during a time-lapse. Sound is off until you press <kbd>M</kbd>, and the app remembers your choice.

macOS and Windows need nothing extra. On Linux the app plays through `pacat`, `pw-cat`, `aplay` or `play`, whichever is installed.

## Themes

The `auto` theme follows the sky at the place you look at. The others keep their colours:

`aurora` `midnight-cyan` `aubergine` `hoth` `monument` `nord` `catppuccin-mocha` `mono` `high-contrast` `dracula` `gruvbox-material-dark` `kanagawa-wave` `ayu-mirage` `ayu-light` `poimandres-storm` `selenized-dark` `no-clown-fiesta` `tokyo-night-storm` `rose-pine-moon` `everforest-dark`

Try them with `:theme` and <kbd>Tab</kbd>, or start with one: `terminal-weather --theme nord`.

## What your terminal needs

Any terminal with UTF-8 will do. You need no plugin, no special font and no particular shell: bash, zsh, fish and PowerShell all work. These terminals show every scene in full colour, without any setup:

| On | In full colour |
|----|----------------|
| macOS | Ghostty, iTerm2, kitty, WezTerm, Alacritty, Warp, and Apple's Terminal from macOS 26 on |
| Windows | Windows Terminal, also with WSL |
| Linux | GNOME Terminal, Ptyxis, Konsole, Ghostty, kitty, foot, Alacritty, WezTerm, Warp |
| Editors | Zed, and in slightly fewer shades VS Code and Cursor |

Where there are fewer colours, the app finds out and draws for that:

| Colours | What you see | For example |
|---------|--------------|-------------|
| 256 | The same scenes, mixed from the colours there are | Apple's Terminal before macOS 26, tmux and `screen` as they come |
| 16 | Charts, tables and drawings on plain black, or on white with a light theme | Linux console, `TERM=xterm`, `NO_COLOR` |

![The app in 256 colours](media/colors-256.webp)

**Not sure what yours can do?** Ask the app:

```bash
terminal-weather --check
```

It shows how many colours it found and what is in between, such as tmux or SSH. Below that is a strip from blue to red. If the strip is smooth, your terminal has full colour. The check ends with the lines to add if the app cannot make use of it yet.

**Or let your agent help.** Copy this into Claude Code, Codex, Cursor or whichever agent you use:

```text
Help me make terminal-weather look its best in my terminal.
1. Ask me to run `terminal-weather --check` in the terminal I use, to paste the result here, and to say if the strip of colours is smooth or has steps. Don't run it yourself: your shell may not be my terminal.
2. Read https://markpasternak.github.io/terminal-weather/guide.html#what-your-terminal-needs and go by that, not by memory.
3. If all is well, say so and stop.
4. If not, suggest the smallest change to my settings. Show me the file and the lines, wait for my yes, and keep a copy of the file.
5. Don't install anything. The app needs no plugin and no font. If my terminal can't show full colour, tell me which ones can.
6. Ask me to run the check again.
```

**VS Code, Cursor, Hyper and Tabby** are built on xterm.js, which keeps a picture of every symbol in every pair of colours. A sky in full colour would fill its memory, so the app uses fewer shades there. It recognizes them by `TERM_PROGRAM`.

**Size.** The three panels want about 100 columns and 30 rows, and everything has a smaller version below that. From 20 by 10 on you see the current weather, and in anything smaller the temperature.

**Font.** The scenes are made of block symbols, which almost every monospaced font has. If you see thin lines between the blocks, turn on the option of your terminal that draws block symbols itself, or set the line height to 1.

**tmux.** If your terminal has full colour, tmux passes it on once you tell it to. Add this to `~/.tmux.conf`:

```text
set -as terminal-features ",*:RGB"
set-environment -g COLORTERM truecolor
```

Then run `tmux source ~/.tmux.conf`, detach and attach again, and start the app in a new window.

**Zellij** passes full colour on without any setup.

**SSH.** `COLORTERM` usually gets lost on the way, and most terminals then look like 256 colours. `COLORTERM=truecolor terminal-weather` brings the full colours back.

**Slow connections and quiet eyes.** `--motion reduced` keeps the scenes and calms them down, `--motion off` stops them, and `--no-flash` keeps lightning from lighting up the sky. All of them are in the settings, too. The app draws more often only while something falls or moves, so a clear sky costs little.

## Scripts

`--one-shot` prints the forecast and exits. In a pipe it leaves out the colours.

```bash
terminal-weather --one-shot Tokyo
terminal-weather --one-shot --days 3 "San Francisco"
```

To try a script without a network, add `--demo`. The weather is made up then: a fair day in Stockholm, or rain in Reykjavik, snow in Sapporo and a storm in Singapore if you name one of them.

```bash
terminal-weather --one-shot --demo Sapporo
```

`--format json` has the place, the current weather, 24 hours, 7 days or as many as `--days` says, the air quality and the alerts. `schema_version` is 1, and changes only if a field that you may rely on does.

```bash
terminal-weather --one-shot --format json Tokyo | jq .current.temperature
terminal-weather --one-shot --format json | jq -r '.daily[] | "\(.date) \(.condition)"'
```

The app can also write the completions for your shell:

```bash
terminal-weather --completions bash > /usr/local/etc/bash_completion.d/terminal-weather
```

```bash
terminal-weather --completions zsh > ~/.zfunc/_terminal-weather
```

```bash
terminal-weather --completions fish > ~/.config/fish/completions/terminal-weather.fish
```

## Options

| Option | What it does |
|--------|--------------|
| `--units <celsius\|fahrenheit>` | Celsius or Fahrenheit |
| `--theme <name>` | Colours, `auto` by default |
| `--hero-visual <atmos-canvas\|gallery\|gauge-cluster\|sky-observatory>` | Landscape, painting, instruments, or sun and moon |
| `--hourly-view <chart\|table\|hybrid>` | How the hours look |
| `--full-screen` | Start in full screen |
| `--sound <off\|weather\|noise>` | What there is to hear |
| `--motion <cinematic\|standard\|reduced\|off>` | How much moves. `--reduced-motion` and `--no-animation` are short for the last two |
| `--no-flash` | No light from lightning |
| `--fps <15-60>` | Most pictures per second, 30 by default |
| `--color <auto\|always\|never>` | Whether to use colour. `--no-color` is short for `never` |
| `--ascii-icons`, `--emoji-icons`, `--nerd-font` | Other weather icons |
| `--country-code <code>` | Prefer places in a country, such as `SE` |
| `--lat <number>` `--lon <number>` | A place by its coordinates |
| `--refresh-interval <seconds>` | Time between forecasts, 600 by default |
| `--one-shot` | Print the forecast and exit |
| `--format <text\|json>` | Format of `--one-shot` |
| `--days <1-7>` | Days that `--one-shot` prints |
| `--demo` | Show the walkthrough and exit. With `--one-shot`, print its weather |
| `--check` | Show what your terminal can do, and what to change for full colour |
| `--completions <shell>` | Print completions for a shell |
| `--config-path` | Print where the settings are |
| `--forecast-url <address>`, `--air-quality-url <address>` | Other servers for the weather |

## Settings and files

The app keeps what you choose in `settings.json`, and the last forecasts of your recent places in `forecasts.json` next to it. `terminal-weather --config-path` prints where that is:

- macOS and Linux: `~/.config/terminal-weather/`
- Windows: `%APPDATA%\terminal-weather\`

If the app cannot read a value, it uses the default for it and keeps a copy of your file as `settings.json.bak`.

| Variable | What it does |
|----------|--------------|
| `TERMINAL_WEATHER_CONFIG_DIR` | Another folder for both files |
| `TERMINAL_WEATHER_DISABLE_UPDATE_CHECK=1` | Never look for a new version |
| `TERMINAL_WEATHER_FORECAST_URL`, `TERMINAL_WEATHER_AIR_QUALITY_URL` | Other servers for the weather. The options with the same name win |
| `NO_COLOR` | 16 colours at most, and none in `--one-shot` |

Other servers must answer like Open-Meteo and must use `https://`, because requests carry your coordinates. Only servers on your own machine may use `http://`.

## Privacy

You need no account and no key, and the app counts nothing. This is what it sends, and to whom:

| To | What | When |
|----|------|------|
| [Open-Meteo](https://open-meteo.com/) | The name or the coordinates of a place | For forecasts and searches |
| [ipapi.co](https://ipapi.co/) | Your internet address, as with any request | When you start without a place |
| [Nominatim](https://nominatim.openstreetmap.org/) | Coordinates | When you start with `--lat` and `--lon`, to find the name |
| GitHub | Nothing but the request | Once a day, to look for a new version |

Settings, recent places and their forecasts stay on your machine, in files that only you can read. If you remove a place, its forecast goes too.

## If something looks wrong

- **Fewer colours than you expect:** run `terminal-weather --check`. It says what to change.
- **Broken colours or stripes:** the terminal promises colours that it does not have. Try `COLORTERM= terminal-weather`, or `--color never` for 16 colours.
- **Question marks or boxes instead of icons:** use `--ascii-icons`.
- **Leftovers on the screen:** press <kbd>Ctrl</kbd> <kbd>L</kbd>.
- **No sound on Linux:** install one of the programs named under [Sound](#sound).
- **The wrong place:** name the country, such as `terminal-weather --country-code US Paris`, or use coordinates.

For anything else, [open an issue](https://github.com/markpasternak/terminal-weather/issues).
