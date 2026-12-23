use super::land::Ground;
use super::light::Light;
use super::model::Vista;
use super::sky::light_source;
use crate::ui::pixel::{
    PixelCanvas, Rgb,
    canvas::Point,
    noise::{fbm, smoothstep},
};

/// One sheet of cloud. Sizes are in scene units, heights in shares of the sky.
struct Layer {
    cover: f32,
    center: f32,
    depth: f32,
    size: Point,
    /// Units per second at full wind.
    speed: f32,
    softness: f32,
    opacity: f32,
    seed: u32,
}

pub(super) fn paint(canvas: &mut PixelCanvas, vista: &Vista, light: &Light, ground: &Ground) {
    let source = light_source(vista, canvas, ground);
    for layer in layers(vista) {
        if layer.cover > 0.04 {
            paint_layer(canvas, vista, light, ground, &layer, source);
        }
    }
}

fn layers(vista: &Vista) -> [Layer; 3] {
    let clouds = vista.clouds;
    [
        Layer {
            cover: clouds.high * 0.8,
            center: 0.22,
            depth: 0.34,
            size: Point { x: 17.0, y: 1.9 },
            speed: 1.1,
            softness: 0.30,
            opacity: 0.46,
            seed: vista.seed ^ 0x51,
        },
        Layer {
            cover: clouds.mid,
            center: 0.36,
            depth: 0.36,
            size: Point { x: 9.0, y: 2.8 },
            speed: 2.0,
            softness: 0.17,
            opacity: 0.78,
            seed: vista.seed ^ 0xA3,
        },
        Layer {
            cover: clouds.low,
            center: 0.42 - clouds.low * 0.22,
            depth: 0.44 + clouds.low * 0.16,
            size: Point { x: 13.0, y: 4.6 },
            speed: 3.4,
            softness: 0.13,
            opacity: 0.96,
            seed: vista.seed ^ 0x1F7,
        },
    ]
}

fn paint_layer(
    canvas: &mut PixelCanvas,
    vista: &Vista,
    light: &Light,
    ground: &Ground,
    layer: &Layer,
    source: Option<Point>,
) {
    // Between seeds, so that two layers never drift in step.
    let start = f32::from(u8::try_from(layer.seed & 0xff).unwrap_or(0));
    let drift = start - vista.slow_seconds * vista.wind * layer.speed / layer.size.x;
    let churn = vista.slow_seconds * 0.012;
    let billow = |at: Point| {
        fbm(
            at.x / layer.size.x + drift,
            at.y / layer.size.y + churn,
            layer.seed,
            3,
        )
    };
    let threshold = 0.74 - layer.cover * 0.50;
    canvas.cover_softly(|at| {
        let height = (at.y / ground.horizon - layer.center) / layer.depth;
        if height.abs() > 1.0 {
            return None;
        }
        let shape = billow(at) - height * height * 0.30;
        let density = smoothstep(threshold, threshold + layer.softness, shape);
        if density <= 0.02 {
            return None;
        }
        let toward = toward_light(at, source);
        // Thinner cloud on the side of the light lets more of it through.
        let relief = (shape - billow(toward) + height * height * 0.30) * 4.2;
        let bright = (0.62 + relief - height * 0.34 - density * 0.12).clamp(0.0, 1.0);
        let color = light.cloud_shade.mix(light.cloud_lit, bright);
        Some((
            color.mix(silver(light), rim(density) * light.daylight * 0.35),
            density * layer.opacity,
        ))
    });
}

fn toward_light(at: Point, source: Option<Point>) -> Point {
    let source = source.unwrap_or(Point { x: at.x, y: -20.0 });
    let (dx, dy) = (source.x - at.x, source.y - at.y);
    let distance = dx.hypot(dy).max(0.5);
    Point {
        x: at.x + dx / distance * 1.7,
        y: at.y + dy / distance * 1.3,
    }
}

/// Strongest where a cloud is thin enough for light to shine through its edge.
fn rim(density: f32) -> f32 {
    1.0 - (density * 2.0 - 0.7).abs().min(1.0)
}

fn silver(light: &Light) -> Rgb {
    light.cloud_lit.mix(Rgb::WHITE, 0.4)
}
