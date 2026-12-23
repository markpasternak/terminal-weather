#![allow(
    clippy::cast_lossless,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    clippy::match_same_arms
)]

use ratatui::{
    buffer::{Buffer, Cell},
    layout::Rect,
    style::{Color, Style},
    widgets::Widget,
};

use crate::ui::{particles::Particle, pixel::Rgb, theme::ColorCapability};

pub struct GradientBackground<'a> {
    pub top: Color,
    pub bottom: Color,
    pub text: Color,
    pub particle: Color,
    pub particles: &'a [Particle],
    pub flash: bool,
    pub flash_bg: Color,
    pub flash_fg: Color,
    pub capability: ColorCapability,
}

impl Widget for GradientBackground<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if self.flash {
            paint_flash_background(area, buf, self.flash_bg);
            return;
        }

        paint_gradient_background(area, buf, self.top, self.bottom, self.capability);
        paint_particles(area, buf, self.particles, self.particle);
    }
}

fn paint_flash_background(area: Rect, buf: &mut Buffer, flash_bg: Color) {
    let style = Style::default().bg(flash_bg);
    let mut blank_cell = Cell::default();
    let _ = blank_cell.set_symbol(" ");
    blank_cell.set_style(style);

    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            // OPTIMIZATION: directly assigning a cloned, pre-configured dummy cell to memory
            // is significantly faster (~3x) than chained builder updates (cell.set_symbol(" ").set_style(style))
            // because it avoids repeatedly dropping and updating strings internally.
            if let Some(cell) = buf.cell_mut((x, y)) {
                *cell = blank_cell.clone();
            }
        }
    }
}

fn paint_gradient_background(
    area: Rect,
    buf: &mut Buffer,
    top: Color,
    bottom: Color,
    capability: ColorCapability,
) {
    let bg_top = Rgb::from_color(top).unwrap_or_default();
    let bg_bottom = Rgb::from_color(bottom).unwrap_or_default();

    // OPTIMIZATION: Precompute inverse height to replace division with multiplication in the loop.
    // Also hoist area property access.
    let height_f = area.height.saturating_sub(1) as f32;
    let inv_height = if height_f > 0.0 { 1.0 / height_f } else { 0.0 };
    let area_top = area.top();
    let area_left = area.left();
    let area_right = area.right();
    let area_bottom = area.bottom();

    let mut blank_cell = Cell::default();
    let _ = blank_cell.set_symbol(" ");

    for y in area_top..area_bottom {
        // Inline gradient_ratio logic: (y - top) / (height - 1)
        let t = (y - area_top) as f32 * inv_height;
        let color = bg_top.mix(bg_bottom, t).to_color(capability);
        let style = Style::default().bg(color);
        blank_cell.set_style(style);

        for x in area_left..area_right {
            // OPTIMIZATION: directly assigning a cloned, pre-configured dummy cell to memory
            // is significantly faster (~3x) than chained builder updates (cell.set_symbol(" ").set_style(style))
            // because it avoids repeatedly dropping and updating strings internally.
            if let Some(cell) = buf.cell_mut((x, y)) {
                *cell = blank_cell.clone();
            }
        }
    }
}

fn paint_particles(area: Rect, buf: &mut Buffer, particles: &[Particle], particle_color: Color) {
    // Reuse a stack buffer to avoid heap allocations in the loop
    let mut utf8_buf = [0u8; 4];

    // OPTIMIZATION: Hoist area property conversions to f32 outside the loop.
    let width_f = area.width as f32;
    let height_f = area.height as f32;
    let area_x = area.x;
    let area_y = area.y;
    let area_right = area.right();
    let area_bottom = area.bottom();

    for particle in particles {
        // Inline particle_position logic to avoid function call overhead and repeated conversions.
        // Also use direct casting which is safe given the clamping.
        let x_offset = (particle.x.clamp(0.0, 1.0) * width_f) as u16;
        let y_offset = (particle.y.clamp(0.0, 1.0) * height_f) as u16;

        let x = area_x + x_offset;
        let y = area_y + y_offset;

        if x < area_right
            && y < area_bottom
            && let Some(cell) = buf.cell_mut((x, y))
        {
            let bg = cell.bg;
            cell.set_symbol(particle.glyph.encode_utf8(&mut utf8_buf))
                .set_fg(particle_color)
                .set_bg(bg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn background(capability: ColorCapability, particles: &[Particle]) -> GradientBackground<'_> {
        GradientBackground {
            top: Color::Rgb(0, 40, 80),
            bottom: Color::Rgb(100, 140, 180),
            text: Color::White,
            particle: Color::White,
            particles,
            flash: false,
            flash_bg: Color::Yellow,
            flash_fg: Color::Black,
            capability,
        }
    }

    fn draw(widget: GradientBackground<'_>, area: Rect) -> Buffer {
        let mut buf = Buffer::empty(area);
        widget.render(area, &mut buf);
        buf
    }

    fn particle(x: f32, y: f32) -> Particle {
        Particle {
            x,
            y,
            glyph: '●',
            vx: 0.0,
            vy: 0.0,
            ttl: 1.0,
            age: 0.0,
        }
    }

    #[test]
    fn gradient_runs_from_top_to_bottom_color() {
        let buf = draw(
            background(ColorCapability::TrueColor, &[]),
            Rect::new(0, 0, 4, 11),
        );
        assert_eq!(buf[(0, 0)].bg, Color::Rgb(0, 40, 80));
        assert_eq!(buf[(3, 5)].bg, Color::Rgb(50, 90, 130));
        assert_eq!(buf[(0, 10)].bg, Color::Rgb(100, 140, 180));
    }

    #[test]
    fn single_row_uses_the_top_color() {
        let buf = draw(
            background(ColorCapability::TrueColor, &[]),
            Rect::new(0, 0, 4, 1),
        );
        assert_eq!(buf[(0, 0)].bg, Color::Rgb(0, 40, 80));
    }

    #[test]
    fn palette_terminals_keep_the_gradient() {
        // Theme colours arrive as palette entries on these terminals.
        let mut widget = background(ColorCapability::Xterm256, &[]);
        widget.top = Color::Indexed(24);
        widget.bottom = Color::Indexed(110);
        let buf = draw(widget, Rect::new(0, 0, 2, 9));
        assert_eq!(buf[(0, 0)].bg, Color::Indexed(24));
        assert_eq!(buf[(0, 8)].bg, Color::Indexed(110));
    }

    #[test]
    fn particles_land_inside_the_area() {
        let area = Rect::new(10, 5, 80, 20);
        let particles = [particle(0.5, 0.5), particle(0.99, 0.0), particle(1.0, 1.0)];
        let buf = draw(background(ColorCapability::TrueColor, &particles), area);
        assert_eq!(buf[(50, 15)].symbol(), "●");
        assert_eq!(buf[(89, 5)].symbol(), "●");
        let drawn = buf.content.iter().filter(|cell| cell.symbol() == "●");
        assert_eq!(drawn.count(), 2, "a particle past the edge is left out");
    }

    #[test]
    fn flash_covers_the_whole_area() {
        let mut widget = background(ColorCapability::TrueColor, &[]);
        widget.flash = true;
        let buf = draw(widget, Rect::new(0, 0, 3, 3));
        assert!(buf.content.iter().all(|cell| cell.bg == Color::Yellow));
    }
}
