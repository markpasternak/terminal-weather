use crate::cli::ColorArg;

use super::ColorCapability;

/// What the environment says about the terminal.
#[derive(Debug, Clone, Default)]
pub(super) struct Terminal {
    pub(super) term: Option<String>,
    pub(super) colorterm: Option<String>,
    pub(super) no_color: Option<String>,
    pub(super) program: Option<String>,
    /// The id that Windows Terminal gives to a tab, also in WSL.
    pub(super) windows_session: Option<String>,
    /// Whether the app itself runs on Windows, and not in WSL.
    pub(super) on_windows: bool,
}

impl Terminal {
    pub(super) fn read() -> Self {
        let read = |name| std::env::var(name).ok();
        Self {
            term: read("TERM"),
            colorterm: read("COLORTERM"),
            no_color: read("NO_COLOR"),
            program: read("TERM_PROGRAM"),
            windows_session: read("WT_SESSION"),
            on_windows: cfg!(windows),
        }
    }

    /// The consoles of Windows draw true colour, but none of them says so.
    fn is_windows_console(&self) -> bool {
        match self.term.as_deref() {
            None => self.on_windows || self.windows_session.is_some(),
            // Another name means that tmux or the like stands in between.
            Some(term) => term == "xterm-256color" && self.windows_session.is_some(),
        }
    }
}

pub(super) fn detect_color_capability_from(mode: ColorArg, terminal: &Terminal) -> ColorCapability {
    let term = terminal.term.as_deref();
    if asks_for_no_color(mode, terminal) {
        return ColorCapability::Basic16;
    }
    if supports_truecolor(terminal.colorterm.as_deref(), term) || terminal.is_windows_console() {
        return if keeps_every_symbol(terminal.program.as_deref()) {
            ColorCapability::SteppedTrueColor
        } else {
            ColorCapability::TrueColor
        };
    }
    if supports_256_color(term) {
        ColorCapability::Xterm256
    } else {
        ColorCapability::Basic16
    }
}

pub(super) fn asks_for_no_color(mode: ColorArg, terminal: &Terminal) -> bool {
    let is_set = |value: &Option<String>| value.as_ref().is_some_and(|it| !it.is_empty());
    mode == ColorArg::Never
        || (mode == ColorArg::Auto && is_set(&terminal.no_color))
        || (terminal.term.as_ref()).is_some_and(|name| name.eq_ignore_ascii_case("dumb"))
}

fn supports_truecolor(colorterm: Option<&str>, term: Option<&str>) -> bool {
    let colorterm = colorterm.unwrap_or_default().to_lowercase();
    let term = term.unwrap_or_default().to_lowercase();
    truecolor_hint(&colorterm)
        || truecolor_hint(&term)
        || TRUECOLOR_TERMINALS.iter().any(|name| term.contains(name))
}

fn truecolor_hint(value: &str) -> bool {
    value.contains("truecolor")
        || value.contains("24bit")
        || value.contains("-direct")
        || value.ends_with("direct")
}

/// Terminals that always draw true colour. Their name still arrives over SSH,
/// where `COLORTERM` usually gets lost.
const TRUECOLOR_TERMINALS: [&str; 5] = ["kitty", "ghostty", "alacritty", "wezterm", "foot"];

/// Terminals made with xterm.js. Editors that are based on VS Code use its name.
const XTERM_JS_TERMINALS: [&str; 3] = ["vscode", "hyper", "tabby"];

fn keeps_every_symbol(term_program: Option<&str>) -> bool {
    let is_program = |name: &&str| term_program.is_some_and(|it| it.eq_ignore_ascii_case(name));
    XTERM_JS_TERMINALS.iter().any(is_program)
}

fn supports_256_color(term: Option<&str>) -> bool {
    term.unwrap_or_default().to_lowercase().contains("256color")
}
