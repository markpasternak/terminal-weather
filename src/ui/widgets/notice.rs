//! A short answer to a key, just above the last row.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::Line,
};

use super::scene::scene_colors;
use crate::{
    app::state::AppState,
    ui::{
        pixel::{
            Rgb,
            label::{Ink, write_faded},
        },
        theme::resolved_theme,
    },
};

const TEXT: Rgb = Rgb::hex(0x00ff_e9c4);

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let Some(notice) = &state.notice else {
        return;
    };
    let mut line = Line::raw(format!("  {}  ", notice.text));
    if line.width() > usize::from(area.width) {
        line = Line::raw(notice.text.clone());
    }
    let width = u16::try_from(line.width()).map_or(area.width, |width| width.min(area.width));
    let place = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.bottom().saturating_sub(3).max(area.y),
        width,
        height: 1.min(area.height),
    };
    if let Some(capability) = scene_colors(state) {
        let ink = Ink {
            color: TEXT,
            opacity: notice.opacity(),
        };
        let text = line.to_string();
        let at = (place.x, place.y);
        write_faded(frame.buffer_mut(), place, at, &text, ink, capability);
    } else {
        let theme = resolved_theme(state);
        let style = Style::default().fg(theme.top).bg(theme.accent);
        frame.render_widget(line.style(style.add_modifier(Modifier::BOLD)), place);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cli::ColorArg, test_support::state_test_cli};
    use ratatui::{Terminal, backend::TestBackend};

    fn draw(state: &AppState, width: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, 6)).expect("terminal");
        terminal
            .draw(|frame| render(frame, frame.area(), state))
            .expect("draw");
        let buf = terminal.backend().buffer();
        (0..width).map(|x| buf[(x, 3)].symbol()).collect()
    }

    #[test]
    fn it_stands_above_the_last_rows_in_all_colours() {
        let mut state = AppState::new(&state_test_cli());
        assert!(draw(&state, 40).trim().is_empty());
        state.notify("Sound off");
        for mode in [ColorArg::Always, ColorArg::Never] {
            state.color_mode = mode;
            assert_eq!(draw(&state, 40).trim(), "Sound off");
        }
        assert_eq!(draw(&state, 5), "Sound");
    }
}
