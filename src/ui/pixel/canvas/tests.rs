use super::palette::for_palette;
use super::*;

const RED: Rgb = Rgb::hex(0x00ff_0000);
const BLUE: Rgb = Rgb::hex(0x0000_00ff);

fn draw(canvas: &PixelCanvas, reveal: f32) -> Buffer {
    let area = Rect::new(0, 0, 2, 1);
    let mut buf = Buffer::empty(area);
    for x in 0..2 {
        buf[(x, 0)].set_bg(Color::Rgb(0, 0, 0));
    }
    canvas.render(area, &mut buf, ColorCapability::TrueColor, |_, _| reveal);
    buf
}

#[test]
fn quadrants_match_two_color_cells_exactly() {
    for (mask, symbol) in QUADRANTS.into_iter().enumerate().skip(1) {
        let pixels = std::array::from_fn(|bit| if (mask >> bit) & 1 == 1 { RED } else { BLUE });
        assert_eq!(fit_quadrant(pixels), (symbol, RED, BLUE));
    }
    assert_eq!(fit_quadrant([RED; 4]), (' ', RED, RED));
}

#[test]
fn nearly_flat_cells_stay_blank() {
    let mut pixels = [RED; 4];
    pixels[0] = Rgb::new(254.0, 1.0, 0.0);
    assert_eq!(fit_quadrant(pixels).0, ' ');
}

#[test]
fn shapes_keep_their_proportions() {
    let canvas = PixelCanvas::new(10, 4);
    assert!((canvas.width() - 10.0).abs() < f32::EPSILON);
    assert!((canvas.height() - 8.0).abs() < f32::EPSILON);
    assert_eq!((canvas.pixel_columns(), canvas.pixel_rows()), (20, 8));
}

#[test]
fn margin_lies_left_of_the_stage() {
    let mut canvas = PixelCanvas::on_stage(Stage {
        margin: 1,
        columns: 1,
        rows: 1,
    });
    canvas.shade(|at, _| if at.x < 0.0 { RED } else { BLUE });
    canvas.glyph(Point { x: -0.5, y: 0.5 }, '*', BLUE, 1.0);
    let shown = draw(&canvas, 1.0);
    assert_eq!(shown[(0, 0)].symbol(), "*");
    assert_eq!(shown[(0, 0)].bg, Color::Rgb(255, 0, 0));
    assert_eq!(shown[(1, 0)].bg, Color::Rgb(0, 0, 255));
    assert_eq!(canvas.sample(Point { x: -0.5, y: 0.5 }), RED);
    assert!((canvas.width() - 1.0).abs() < f32::EPSILON);
    assert!((canvas.full_width() - 2.0).abs() < f32::EPSILON);
}

#[test]
fn glyphs_sit_on_the_scene_and_fade_behind_layers() {
    let mut canvas = PixelCanvas::new(2, 1);
    canvas.shade(|_, _| BLUE);
    canvas.glyph(Point { x: 0.5, y: 0.5 }, '*', RED, 1.0);
    let shown = draw(&canvas, 1.0);
    assert_eq!(shown[(0, 0)].symbol(), "*");
    assert_eq!(shown[(0, 0)].fg, Color::Rgb(255, 0, 0));
    assert_eq!(shown[(0, 0)].bg, Color::Rgb(0, 0, 255));

    canvas.cover(|_| Some((BLUE, 1.0)));
    assert_eq!(draw(&canvas, 1.0)[(0, 0)].symbol(), " ");
}

#[test]
fn reveal_blends_with_the_buffer() {
    let mut canvas = PixelCanvas::new(2, 1);
    canvas.shade(|_, _| Rgb::new(240.0, 240.0, 240.0));
    assert_eq!(draw(&canvas, 0.0)[(1, 0)].bg, Color::Rgb(0, 0, 0));
    assert_eq!(draw(&canvas, 0.5)[(1, 0)].bg, Color::Rgb(120, 120, 120));
}

#[test]
fn palettes_get_clean_greys_and_strong_hues() {
    let cloud = for_palette(Rgb::new(120.0, 126.0, 131.0));
    assert!((cloud.r - cloud.b).abs() < 0.5, "{cloud:?}");
    let woods = Rgb::new(37.0, 70.0, 56.0);
    let shown = for_palette(woods);
    assert!(shown.g - shown.r > woods.g - woods.r);
}

#[test]
fn palettes_mix_the_colours_they_lack() {
    // Between two shades of blue in the palette of 256.
    let sky = Rgb::new(88.0, 122.0, 205.0);
    let mut canvas = PixelCanvas::new(8, 4);
    canvas.shade(|_, _| sky);
    let area = Rect::new(0, 0, 8, 4);
    let mut buf = Buffer::empty(area);
    canvas.render(area, &mut buf, ColorCapability::Xterm256, |_, _| 1.0);
    let shades = buf.content.iter().flat_map(|cell| [cell.fg, cell.bg]);
    let shades = shades.collect::<std::collections::HashSet<_>>();
    assert!((2..=6).contains(&shades.len()), "{shades:?}");
    assert!(shades.iter().all(|it| matches!(it, Color::Indexed(_))));
    assert!(buf.content.iter().any(|cell| cell.symbol() != " "));
}

/// Every symbol and pair of colours that a slowly changing sky needs, and the
/// mean colour of a row in its last picture.
fn drifting_sky(capability: ColorCapability) -> (usize, Rgb) {
    let area = Rect::new(0, 0, 60, 60);
    let mut buf = Buffer::empty(area);
    let mut seen = std::collections::HashSet::new();
    for dusk in [0.0, 3.0, 6.0, 9.0, 12.0, 15.0, 18.0, 21.0] {
        let mut canvas = PixelCanvas::new(60, 60);
        canvas.shade(|at, _| Rgb::new(40.0 + at.y, 70.0 + at.x, 170.0 + at.y * 0.6 - dusk));
        canvas.render(area, &mut buf, capability, |_, _| 1.0);
        let cells = buf.content.iter();
        seen.extend(cells.map(|cell| (cell.symbol().to_string(), cell.fg, cell.bg)));
    }
    let row = buf.content[25 * 60..26 * 60].iter();
    let colors = row.map(crate::ui::pixel::label::scene_color);
    let mean = colors.fold(Rgb::default(), |sum, it| sum.plus(it.scale_raw(1.0 / 60.0)));
    (seen.len(), mean)
}

#[test]
fn stepped_colours_are_few_and_look_like_all_colours() {
    let (all, exact) = drifting_sky(ColorCapability::TrueColor);
    let (few, mixed) = drifting_sky(ColorCapability::SteppedTrueColor);
    assert!(few * 5 < all, "{few} of {all}");
    // From a distance, a pattern looks like its mean.
    assert!(exact.differs_by(mixed) < 6.0, "{exact:?} {mixed:?}");
}

#[test]
fn boxes_and_samples_clamp_to_the_scene() {
    let mut canvas = PixelCanvas::new(4, 2);
    let from = Point { x: -5.0, y: -5.0 };
    canvas.cover_box(from, Point { x: 1.0, y: 1.0 }, |_| Some((RED, 1.0)));
    assert_eq!(canvas.sample(from), RED);
    assert_eq!(canvas.sample(Point { x: 99.0, y: 99.0 }), Rgb::default());
    canvas.glyph(Point { x: 99.0, y: 0.0 }, '*', RED, 1.0);
    assert!(canvas.glyphs.iter().all(Option::is_none));
}

#[test]
fn small_changes_settle_and_large_ones_show() {
    let filled = |level: f32| {
        let mut canvas = PixelCanvas::new(1, 1);
        canvas.shade(|_, _| Rgb::new(level, level, level));
        canvas
    };
    let middle = Point { x: 0.5, y: 0.5 };
    let earlier = filled(100.0);
    let mut same = filled(103.0);
    same.settle(&earlier);
    assert_eq!(same.sample(middle), earlier.sample(middle));
    let mut changed = filled(110.0);
    changed.settle(&earlier);
    assert_eq!(changed.sample(middle), Rgb::new(110.0, 110.0, 110.0));
}

#[test]
fn windows_line_up_with_the_whole_stage() {
    let stage = Stage {
        margin: 4,
        columns: 20,
        rows: 3,
    };
    let pattern = |at: Point, _| Rgb {
        r: at.x + 50.0,
        g: at.y * 10.0,
        b: 0.0,
    };
    let mut whole = PixelCanvas::on_stage(stage);
    whole.shade(pattern);
    let mut part = PixelCanvas::window(stage, 6, 5);
    part.shade(pattern);
    let mut patched = PixelCanvas::on_stage(stage);
    patched.overlay(&part, |_| 1.0);
    let inside = Point { x: 8.2, y: 3.0 };
    assert_eq!(patched.sample(inside), whole.sample(inside));
    assert_eq!(patched.sample(Point { x: 1.0, y: 3.0 }), Rgb::default());
    patched.overlay(&part, |x| if x < 8.0 { 0.0 } else { 1.0 });
    assert_eq!(patched.sample(inside), whole.sample(inside));
}
