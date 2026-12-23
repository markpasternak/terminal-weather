use super::*;

fn plain_terminal(colors: ColorCapability) -> Surroundings {
    Surroundings {
        colors,
        no_color: false,
        multiplexer: None,
        over_ssh: false,
        columns: 130,
        rows: 42,
        variables: vec![("TERM", "xterm-256color".to_string())],
    }
}

#[test]
fn a_terminal_with_full_colour_needs_nothing() {
    for colors in [
        ColorCapability::TrueColor,
        ColorCapability::SteppedTrueColor,
    ] {
        let report = plain_terminal(colors).report();
        assert!(report.contains("Colours   full colour"), "{report}");
        assert!(report.contains("Size      130 x 42, room for everything"));
        assert!(report.contains("Reports   TERM=xterm-256color"));
        assert!(report.contains("If the strip is smooth, there is nothing to do."));
        assert!(!report.contains("Through"));
        assert!(!report.contains("export COLORTERM"));
    }
}

#[test]
fn fewer_colours_come_with_the_line_that_says_there_are_more() {
    let over_ssh = Surroundings {
        over_ssh: true,
        ..plain_terminal(ColorCapability::Xterm256)
    };
    let report = over_ssh.report();
    assert!(
        report.contains("Colours   256\nThrough   SSH\n"),
        "{report}"
    );
    assert!(report.contains("\n  export COLORTERM=truecolor "));
    assert!(report.contains("\n  set -Ux COLORTERM truecolor "));
    assert!(report.ends_with(&format!("{GUIDE}\n")));
}

#[test]
fn tmux_gets_both_of_its_settings_whatever_the_app_believes() {
    // tmux may cut the colours down although COLORTERM promises all of them.
    for colors in [ColorCapability::TrueColor, ColorCapability::Xterm256] {
        let inside = Surroundings {
            multiplexer: Some(Multiplexer::Tmux),
            over_ssh: true,
            ..plain_terminal(colors)
        };
        let report = inside.report();
        assert!(report.contains("Through   tmux and SSH\n"), "{report}");
        assert!(report.contains("\n  set -as terminal-features \",*:RGB\"\n"));
        assert!(report.contains("\n  set-environment -g COLORTERM truecolor\n"));
        assert!(!report.contains("export COLORTERM"));
    }
}

#[test]
fn zellij_passes_everything_on_and_screen_does_not() {
    let inside = |multiplexer| Surroundings {
        multiplexer: Some(multiplexer),
        ..plain_terminal(ColorCapability::TrueColor)
    };
    let zellij = inside(Multiplexer::Zellij).report();
    assert!(zellij.contains("Through   Zellij\n"), "{zellij}");
    assert!(zellij.contains(WITH_FULL_COLOR));
    assert!(inside(Multiplexer::Screen).report().contains(IN_SCREEN));
}

#[test]
fn colours_that_are_off_show_no_strip() {
    let quiet = Surroundings {
        no_color: true,
        ..plain_terminal(ColorCapability::Basic16)
    };
    let report = quiet.report();
    assert!(report.contains("Colours   off"), "{report}");
    assert!(report.contains("NO_COLOR"));
    assert!(!report.contains('\x1b'));
}

#[test]
fn small_terminals_hear_which_size_fits_everything() {
    for (columns, rows, words) in [
        (100, 30, "room for everything"),
        (99, 30, "smaller panels"),
        (100, 29, "smaller panels"),
        (19, 30, "only the temperature"),
    ] {
        let small = Surroundings {
            columns,
            rows,
            ..plain_terminal(ColorCapability::TrueColor)
        };
        assert!(small.size_words().starts_with(words), "{columns} x {rows}");
    }
}

#[test]
fn the_strip_runs_from_blue_to_red_and_fits_the_terminal() {
    let strip = strip(STRIP_WIDTH);
    assert_eq!(strip.matches('█').count(), usize::from(STRIP_WIDTH));
    assert!(strip.starts_with("\x1b[38;2;0;80;255m█"));
    assert!(strip.ends_with("\x1b[38;2;255;80;0m█\x1b[0m"));
    let narrow = Surroundings {
        columns: 12,
        ..plain_terminal(ColorCapability::TrueColor)
    };
    assert_eq!(narrow.report().matches('█').count(), 12);
}
