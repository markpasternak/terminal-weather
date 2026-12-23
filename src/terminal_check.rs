//! `--check` says what the terminal can do, and what to change for full colour.
//! Only the user can see the strip of colours in it, so it leaves the last word to them.

use std::{
    env,
    fmt::Write,
    io::{IsTerminal, stdout},
};

use anyhow::{Context, Result, ensure};
use crossterm::{
    execute,
    style::{Print, ResetColor},
    terminal,
};

use crate::{
    cli::Cli,
    domain::weather::sanitize_text,
    ui::theme::{ColorCapability, asks_for_no_color, detect_color_capability},
};

const GUIDE: &str =
    "https://markpasternak.github.io/terminal-weather/guide.html#what-your-terminal-needs";

/// What programs find out about the terminal, and the first thing to look at in a bug report.
const VARIABLES: [&str; 5] = [
    "TERM",
    "COLORTERM",
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "NO_COLOR",
];

const STRIP_WIDTH: u16 = 64;

const WITHOUT_COLOR: &str = "\
NO_COLOR, TERM=dumb or --color never turns the colours off, and the scenes
with them. Without it you see everything.
";

const WITH_FULL_COLOR: &str = "\
If the strip is smooth, there is nothing to do. If not, the terminal promises
colours that it does not have. Start the app with:

  COLORTERM= terminal-weather
";

const WITH_FEWER_COLORS: &str = "\
If the strip is smooth, your terminal has full colour and does not say so. Say
it in the settings of your shell:

  export COLORTERM=truecolor        in bash or zsh
  set -Ux COLORTERM truecolor       in fish

If it has steps, there is nothing to do: the app draws for the colours there
are. The terminals with full colour are listed in the guide:
";

const IN_SCREEN: &str = "\
screen passes on 256 colours at most, as it comes. Outside of it you get all
that your terminal has.
";

const TMUX_MAY_HOLD_BACK: &str = "\
If the strip is smooth, there is nothing to do. If it has steps and your
terminal has full colour, tmux holds it back. Add to ~/.tmux.conf:
";

const TMUX_CAN_PASS_ON: &str = "\
If your terminal has full colour, tmux can pass it on. Add to ~/.tmux.conf:
";

const TMUX_SETTINGS: &str = r#"
  set -as terminal-features ",*:RGB"
  set-environment -g COLORTERM truecolor

Then run `tmux source ~/.tmux.conf`, detach and attach again, and check again
in a new window.
"#;

/// A program between the app and the terminal, with its own idea of colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Multiplexer {
    Tmux,
    Zellij,
    Screen,
}

impl Multiplexer {
    fn detect() -> Option<Self> {
        let is_set = |name| env::var_os(name).is_some_and(|value| !value.is_empty());
        [
            ("TMUX", Self::Tmux),
            ("ZELLIJ", Self::Zellij),
            ("STY", Self::Screen),
        ]
        .into_iter()
        .find_map(|(name, multiplexer)| is_set(name).then_some(multiplexer))
    }

    fn name(self) -> &'static str {
        match self {
            Self::Tmux => "tmux",
            Self::Zellij => "Zellij",
            Self::Screen => "screen",
        }
    }
}

#[derive(Debug, Clone)]
struct Surroundings {
    colors: ColorCapability,
    no_color: bool,
    multiplexer: Option<Multiplexer>,
    over_ssh: bool,
    columns: u16,
    rows: u16,
    variables: Vec<(&'static str, String)>,
}

pub(crate) fn run(cli: &Cli) -> Result<()> {
    ensure!(
        stdout().is_terminal(),
        "--check looks at the terminal that it runs in, and here is none. \
         Run it yourself, in the terminal that you want to use."
    );
    let report = Surroundings::read(cli)?.report();
    // The reset also turns colour codes on in older consoles of Windows.
    execute!(stdout(), ResetColor, Print(report)).context("Failed to print the check")
}

impl Surroundings {
    fn read(cli: &Cli) -> Result<Self> {
        let mode = cli.effective_color_mode();
        let (columns, rows) = terminal::size().context("Failed to read the terminal size")?;
        let read = |name| Some((name, sanitize_text(&env::var(name).ok()?)));
        Ok(Self {
            colors: detect_color_capability(mode),
            no_color: asks_for_no_color(mode),
            multiplexer: Multiplexer::detect(),
            over_ssh: env::var_os("SSH_CONNECTION").is_some(),
            columns,
            rows,
            variables: VARIABLES.into_iter().filter_map(read).collect(),
        })
    }

    fn report(&self) -> String {
        let mut report = format!("terminal-weather {}\n\n", env!("CARGO_PKG_VERSION"));
        for (name, value) in self.findings() {
            let _ = writeln!(report, "{name:<10}{value}");
        }
        if !self.no_color {
            let _ = write!(report, "\n{}\n", strip(self.columns.min(STRIP_WIDTH)));
            report.push_str("Smooth: full colour. Clear steps or odd colours: fewer.\n");
        }
        let _ = write!(report, "\n{}", self.advice());
        report
    }

    fn findings(&self) -> Vec<(&'static str, String)> {
        let mut findings = vec![("Colours", self.color_words().to_string())];
        let ssh = self.over_ssh.then_some("SSH");
        let between: Vec<_> = self
            .multiplexer
            .map(Multiplexer::name)
            .into_iter()
            .chain(ssh)
            .collect();
        if !between.is_empty() {
            findings.push(("Through", between.join(" and ")));
        }
        let size = format!("{} x {}, {}", self.columns, self.rows, self.size_words());
        findings.push(("Size", size));
        let labels = std::iter::once("Reports").chain(std::iter::repeat(""));
        for (label, (name, value)) in labels.zip(&self.variables) {
            findings.push((label, format!("{name}={value}")));
        }
        findings
    }

    fn color_words(&self) -> &'static str {
        match self.colors {
            _ if self.no_color => "off",
            ColorCapability::TrueColor => "full colour",
            ColorCapability::SteppedTrueColor => "full colour, in fewer shades because of xterm.js",
            ColorCapability::Xterm256 => "256",
            ColorCapability::Basic16 => "16",
        }
    }

    fn size_words(&self) -> &'static str {
        match (self.columns, self.rows) {
            (100.., 30..) => "room for everything",
            (20.., 10..) => "smaller panels. All of them fit from 100 x 30 on",
            _ => "only the temperature. The panels fit from 100 x 30 on",
        }
    }

    fn has_full_color(&self) -> bool {
        matches!(
            self.colors,
            ColorCapability::TrueColor | ColorCapability::SteppedTrueColor
        )
    }

    fn advice(&self) -> String {
        if self.no_color {
            return WITHOUT_COLOR.to_string();
        }
        match (self.multiplexer, self.has_full_color()) {
            (Some(Multiplexer::Tmux), true) => format!("{TMUX_MAY_HOLD_BACK}{TMUX_SETTINGS}"),
            (Some(Multiplexer::Tmux), false) => format!("{TMUX_CAN_PASS_ON}{TMUX_SETTINGS}"),
            (Some(Multiplexer::Screen), _) => IN_SCREEN.to_string(),
            (_, true) => WITH_FULL_COLOR.to_string(),
            (_, false) => format!("{WITH_FEWER_COLORS}{GUIDE}\n"),
        }
    }
}

/// From blue to red in as many shades as there are columns.
fn strip(columns: u16) -> String {
    let last = u32::from(columns.saturating_sub(1).max(1));
    let mut strip = String::new();
    for column in 0..columns {
        let red = u32::from(column) * 255 / last;
        let _ = write!(strip, "\x1b[38;2;{red};80;{}m█", 255 - red);
    }
    strip.push_str("\x1b[0m");
    strip
}

#[cfg(test)]
mod tests;
