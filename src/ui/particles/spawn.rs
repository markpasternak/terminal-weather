//! How particles of each kind of weather start out.

use super::Particle;
use crate::{
    domain::weather::WeatherCategory,
    ui::animation::{MotionMode, SeededMotion, WeatherMotionProfile},
};

pub(super) fn spawn_interval(mode: MotionMode, category: WeatherCategory) -> f32 {
    scale_spawn_interval(base_spawn_interval(category), mode)
}

fn base_spawn_interval(category: WeatherCategory) -> f32 {
    match category {
        WeatherCategory::Rain | WeatherCategory::Thunder => 0.030,
        WeatherCategory::Snow => 0.050,
        WeatherCategory::Fog => 0.075,
        WeatherCategory::Cloudy => 0.090,
        WeatherCategory::Clear | WeatherCategory::Unknown => 0.120,
    }
}

fn scale_spawn_interval(base: f32, mode: MotionMode) -> f32 {
    match mode {
        MotionMode::Cinematic => base,
        MotionMode::Standard => base * 1.15,
        MotionMode::Reduced => base * 1.8,
        MotionMode::Off => f32::INFINITY,
    }
}

#[allow(clippy::cast_precision_loss, clippy::cast_sign_loss)]
pub(super) fn particle_count(profile: WeatherMotionProfile, density_scale: f32) -> usize {
    let base = match profile.category {
        WeatherCategory::Clear => 1,
        WeatherCategory::Cloudy | WeatherCategory::Fog => 2,
        WeatherCategory::Rain => 4,
        WeatherCategory::Snow => 3,
        WeatherCategory::Thunder => 5,
        WeatherCategory::Unknown => 0,
    };

    let scaled = (base as f32
        + profile.intensity * 5.0
        + profile.wind_strength * 2.0
        + profile.gustiness * 1.5)
        * density_scale;
    scaled.round().clamp(0.0, 10.0) as usize
}

pub(super) fn spawn_particle(
    profile: WeatherMotionProfile,
    seed: SeededMotion,
    index: u64,
    motion_mode: MotionMode,
) -> Option<Particle> {
    match profile.category {
        WeatherCategory::Rain | WeatherCategory::Thunder => {
            Some(spawn_rain_particle(profile, seed, index, motion_mode))
        }
        WeatherCategory::Snow => Some(spawn_snow_particle(profile, seed, index, motion_mode)),
        WeatherCategory::Fog => Some(spawn_fog_particle(profile, seed, index)),
        WeatherCategory::Cloudy => spawn_cloud_mote(profile, seed, index, motion_mode),
        WeatherCategory::Clear => spawn_clear_mote(profile, seed, index, motion_mode),
        WeatherCategory::Unknown => None,
    }
}

fn spawn_rain_particle(
    profile: WeatherMotionProfile,
    seed: SeededMotion,
    index: u64,
    motion_mode: MotionMode,
) -> Particle {
    let cinematic = motion_mode.is_cinematic();
    let x = seed.unit(index);
    let lane_bias = seed.signed(index + 1) * 0.006;
    let vy = 0.020 + profile.intensity * 0.014 + seed.unit(index + 2) * 0.008;
    let vx = profile.wind_drift_x * 0.020 + lane_bias;
    let glyph = if cinematic && seed.unit(index + 3) > 0.72 {
        '/'
    } else if seed.unit(index + 4) > 0.55 {
        '╱'
    } else {
        '│'
    };
    Particle {
        x,
        y: -seed.unit(index + 5) * 0.12,
        vx,
        vy,
        glyph,
        ttl: 1.2,
        age: 0.0,
    }
}

fn spawn_snow_particle(
    profile: WeatherMotionProfile,
    seed: SeededMotion,
    index: u64,
    motion_mode: MotionMode,
) -> Particle {
    let x = seed.unit(index);
    let sway = seed.signed(index + 1) * 0.010;
    let wind = profile.wind_drift_x * 0.008;
    let vy = 0.004 + seed.unit(index + 2) * 0.004;
    let glyph = if motion_mode.is_cinematic() && !profile.is_day && seed.unit(index + 3) > 0.72 {
        '✦'
    } else if seed.unit(index + 4) > 0.55 {
        '*'
    } else {
        '•'
    };
    Particle {
        x,
        y: -seed.unit(index + 5) * 0.10,
        vx: wind + sway,
        vy,
        glyph,
        ttl: 3.4,
        age: 0.0,
    }
}

fn spawn_fog_particle(profile: WeatherMotionProfile, seed: SeededMotion, index: u64) -> Particle {
    let glyph = if seed.unit(index + 3) > 0.65 {
        '░'
    } else {
        '·'
    };
    Particle {
        x: seed.unit(index),
        y: 0.20 + seed.unit(index + 1) * 0.70,
        vx: profile.wind_drift_x * 0.010 + seed.signed(index + 2) * 0.0025,
        vy: seed.signed(index + 4) * 0.0005,
        glyph,
        ttl: 4.8,
        age: 0.0,
    }
}

fn spawn_cloud_mote(
    profile: WeatherMotionProfile,
    seed: SeededMotion,
    index: u64,
    motion_mode: MotionMode,
) -> Option<Particle> {
    if matches!(motion_mode, MotionMode::Reduced | MotionMode::Off) {
        return None;
    }

    let glyph = if seed.unit(index + 1) > 0.58 {
        '░'
    } else {
        '·'
    };
    Some(Particle {
        x: seed.unit(index),
        y: 0.08 + seed.unit(index + 2) * 0.40,
        vx: profile.wind_drift_x * 0.007 + 0.002 + seed.signed(index + 3) * 0.0015,
        vy: seed.signed(index + 4) * 0.0004,
        glyph,
        ttl: 5.6,
        age: 0.0,
    })
}

fn spawn_clear_mote(
    profile: WeatherMotionProfile,
    seed: SeededMotion,
    index: u64,
    motion_mode: MotionMode,
) -> Option<Particle> {
    if !motion_mode.is_cinematic() || !profile.is_day || profile.wind_strength > 0.55 {
        return None;
    }

    Some(Particle {
        x: seed.unit(index),
        y: 0.10 + seed.unit(index + 1) * 0.45,
        vx: 0.003 + profile.wind_drift_x * 0.003 + seed.signed(index + 2) * 0.001,
        vy: -0.0007 + seed.signed(index + 3) * 0.0003,
        glyph: '·',
        ttl: 4.2,
        age: 0.0,
    })
}

pub(super) fn lane_name(category: WeatherCategory) -> &'static str {
    match category {
        WeatherCategory::Clear => "clear",
        WeatherCategory::Cloudy => "cloudy",
        WeatherCategory::Rain => "rain",
        WeatherCategory::Snow => "snow",
        WeatherCategory::Fog => "fog",
        WeatherCategory::Thunder => "thunder",
        WeatherCategory::Unknown => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::animation::{CloudDensity, VisibilityBand};

    fn particles(category: WeatherCategory, mode: MotionMode) -> Vec<Particle> {
        let profile = WeatherMotionProfile {
            category,
            intensity: 0.7,
            wind_strength: 0.5,
            wind_drift_x: 0.3,
            gustiness: 0.4,
            visibility_band: VisibilityBand::Muted,
            cloud_density: CloudDensity::Layered,
            is_day: true,
            is_transitioning: false,
        };
        let seed = SeededMotion::new(7).lane(lane_name(category));
        (0..200)
            .filter_map(|index| spawn_particle(profile, seed, index, mode))
            .collect()
    }

    fn mean_fall(particles: &[Particle]) -> f32 {
        particles.iter().map(|particle| particle.vy).sum::<f32>() / 200.0
    }

    #[test]
    fn rain_falls_faster_than_snow_and_fog_hangs() {
        let fall = |category| mean_fall(&particles(category, MotionMode::Cinematic));
        let rain = fall(WeatherCategory::Rain);
        let snow = fall(WeatherCategory::Snow);
        assert!(rain > snow * 3.0, "{rain} {snow}");
        assert!(snow > 0.003 && fall(WeatherCategory::Fog).abs() < 0.001);
        assert!(fall(WeatherCategory::Clear) < 0.0, "specks in the sun rise");
    }

    #[test]
    fn all_particles_start_on_or_just_above_the_picture() {
        for category in [
            WeatherCategory::Clear,
            WeatherCategory::Cloudy,
            WeatherCategory::Fog,
            WeatherCategory::Rain,
            WeatherCategory::Snow,
            WeatherCategory::Thunder,
        ] {
            let started = particles(category, MotionMode::Cinematic);
            assert_eq!(started.len(), 200, "{category:?}");
            for particle in started {
                assert!((0.0..=1.0).contains(&particle.x), "{particle:?}");
                assert!((-0.13..=0.91).contains(&particle.y), "{particle:?}");
                assert!(particle.ttl > 1.0, "{particle:?}");
            }
        }
    }

    #[test]
    fn calmer_motion_leaves_out_what_only_decorates() {
        let count = |category, mode| particles(category, mode).len();
        assert_eq!(count(WeatherCategory::Cloudy, MotionMode::Reduced), 0);
        assert_eq!(count(WeatherCategory::Clear, MotionMode::Standard), 0);
        assert_eq!(count(WeatherCategory::Rain, MotionMode::Reduced), 200);
        assert_eq!(count(WeatherCategory::Unknown, MotionMode::Cinematic), 0);
    }

    #[test]
    fn wild_weather_spawns_more_and_sooner() {
        let interval = |category| spawn_interval(MotionMode::Standard, category);
        assert!(interval(WeatherCategory::Rain) < interval(WeatherCategory::Snow));
        assert!(interval(WeatherCategory::Fog) < interval(WeatherCategory::Clear));
        assert!(spawn_interval(MotionMode::Off, WeatherCategory::Rain).is_infinite());
    }
}
