use bevy::prelude::*;

use crate::brain::MAX_EYES;
use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::physics::Velocity;
use crate::stats::SimStats;

/// 막대로 표시하는 0~1 수치들 (Avg* = 개체군 평균, Sel* = 선택 개체)
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Metric {
    AvgEnergy,
    AvgPhoto,
    AvgTeeth,
    AvgSucker,
    AvgEyes,
    AvgSmell,
    AvgCilia,
    AvgSpeed,
    AvgSize,
    SelEnergy,
    SelCapacity,
    SelAge,
    SelGrowth,
    SelDepth,
    SelLight,
    SelWaterTemp,
    SelActualSpeed,
    SelHeading,
    SelPitch,
    SelSize,
    SelCilia,
    SelSpeed,
    SelDensity,
    SelPhoto,
    SelTeeth,
    SelHardness,
    SelMouth,
    SelSucker,
    SelEyes,
    SelSmell,
    SelTouch,
    SelTemp,
}

/// 수치 색 (형질 색 규약과 통일)
pub(super) fn metric_color(m: Metric) -> Color {
    use Metric::*;
    match m {
        AvgEnergy | SelEnergy => Color::srgb(0.3, 0.85, 0.4),
        SelCapacity => Color::srgb(0.65, 0.95, 0.55),
        SelAge => Color::srgb(0.85, 0.7, 0.35),
        SelGrowth => Color::srgb(0.4, 0.85, 1.0),
        SelDepth => Color::srgb(0.25, 0.45, 0.95),
        SelLight => Color::srgb(1.0, 0.9, 0.35),
        SelWaterTemp => Color::srgb(0.95, 0.35, 0.45),
        SelActualSpeed => Color::srgb(0.95, 0.65, 0.25),
        SelHeading => Color::srgb(0.5, 0.85, 0.95),
        SelPitch => Color::srgb(0.7, 0.75, 0.95),
        AvgPhoto | SelPhoto => Color::srgb(0.3, 0.85, 0.35),
        AvgTeeth | SelTeeth => Color::srgb(0.9, 0.3, 0.25),
        SelHardness => Color::srgb(0.7, 0.7, 0.78),
        SelMouth => Color::srgb(0.85, 0.4, 0.45),
        AvgSucker | SelSucker => Color::srgb(0.35, 0.45, 0.95),
        AvgEyes | SelEyes => Color::srgb(0.9, 0.85, 0.3),
        AvgSmell | SelSmell => Color::srgb(0.7, 0.4, 0.9),
        SelTouch => Color::srgb(0.6, 0.6, 0.65),
        AvgCilia | SelCilia => Color::srgb(0.3, 0.8, 0.75),
        AvgSpeed | SelSpeed => Color::srgb(0.95, 0.6, 0.3),
        AvgSize | SelSize => Color::srgb(0.85, 0.85, 0.9),
        SelDensity => Color::srgb(0.6, 0.45, 0.3),
        SelTemp => Color::srgb(0.9, 0.45, 0.6),
    }
}

fn facing_angles(transform: &Transform) -> (f32, f32) {
    let forward = (transform.rotation * Vec3::Z).normalize_or(Vec3::Z);
    let heading = forward.x.atan2(forward.z).to_degrees();
    let pitch = forward.y.clamp(-1.0, 1.0).asin().to_degrees();
    (heading, pitch)
}

fn heading_ratio(transform: &Transform) -> f32 {
    let forward = (transform.rotation * Vec3::Z).normalize_or(Vec3::Z);
    (forward.x.atan2(forward.z) + std::f32::consts::PI) / std::f32::consts::TAU
}

fn pitch_ratio(transform: &Transform) -> f32 {
    let forward = (transform.rotation * Vec3::Z).normalize_or(Vec3::Z);
    (forward.y.clamp(-1.0, 1.0).asin() + std::f32::consts::FRAC_PI_2) / std::f32::consts::PI
}

/// 막대 길이 비율 (0~1). 선택 개체가 없으면 Sel* 는 0.
pub(super) fn metric_value(
    m: Metric,
    stats: &SimStats,
    sel: Option<(&Dna, &Cell, &Transform, &Velocity)>,
) -> f32 {
    use Metric::*;
    let v = match m {
        AvgEnergy => stats.avg_energy_ratio,
        AvgPhoto => stats.avg_photosynthesis,
        AvgTeeth => stats.avg_teeth,
        AvgSucker => stats.avg_sucker,
        AvgEyes => (stats.avg_eyes / MAX_EYES as f32).min(1.0),
        AvgSmell => stats.avg_smell,
        AvgCilia => (stats.avg_cilia / 4.0).min(1.0),
        AvgSpeed => stats.avg_speed,
        AvgSize => stats.avg_size,
        _ => {
            let Some((dna, cell, transform, velocity)) = sel else {
                return 0.0;
            };
            match m {
                SelEnergy => cell.energy_ratio(),
                SelCapacity => (cell.capacity / 200.0).clamp(0.0, 1.0),
                SelAge => (cell.age / REPRO_MIN_AGE).clamp(0.0, 1.0),
                SelGrowth => cell.growth,
                SelDepth => (-transform.translation.y / DEPTH).clamp(0.0, 1.0),
                SelLight => light_at(transform.translation.y),
                SelWaterTemp => temperature_at(transform.translation.y),
                SelActualSpeed => (velocity.0.length() / SPEED_REF).clamp(0.0, 1.0),
                SelHeading => heading_ratio(transform),
                SelPitch => pitch_ratio(transform),
                SelSize => dna.size,
                SelCilia => (dna.cilia_power() / 4.0).min(1.0),
                SelSpeed => dna.speed,
                SelDensity => dna.density,
                SelPhoto => dna.photosynthesis,
                SelTeeth => dna.teeth,
                SelHardness => dna.hardness,
                SelMouth => dna.mouth.size,
                SelSucker => dna.sucker,
                SelEyes => (dna.eye_count() as f32 / MAX_EYES as f32).min(1.0),
                SelSmell => dna.smell,
                SelTouch => dna.touch,
                SelTemp => dna.preferred_temp,
                _ => 0.0,
            }
        }
    };
    v.clamp(0.0, 1.0)
}

pub(super) fn metric_text(
    m: Metric,
    stats: &SimStats,
    sel: Option<(&Dna, &Cell, &Transform, &Velocity)>,
) -> String {
    use Metric::*;
    match m {
        AvgEnergy => format!("{:.0}/100", stats.avg_energy_ratio * 100.0),
        AvgPhoto => format!("{:.2}/1", stats.avg_photosynthesis),
        AvgTeeth => format!("{:.2}/1", stats.avg_teeth),
        AvgSucker => format!("{:.2}/1", stats.avg_sucker),
        AvgEyes => format!("{:.1}/{}", stats.avg_eyes, MAX_EYES),
        AvgSmell => format!("{:.2}/1", stats.avg_smell),
        AvgCilia => format!("{:.1}/4", stats.avg_cilia),
        AvgSpeed => format!("{:.2}/1", stats.avg_speed),
        AvgSize => format!("{:.2}/1", stats.avg_size),
        _ => {
            let Some((dna, cell, transform, velocity)) = sel else {
                return "-".into();
            };
            match m {
                SelEnergy => format!("{:.0}/{:.0}", cell.energy, cell.capacity),
                SelCapacity => format!("{:.0}/200", cell.capacity),
                SelAge => format!("{:.0}/{:.0}s", cell.age, REPRO_MIN_AGE),
                SelGrowth => format!("{:.0}/100", cell.growth * 100.0),
                SelDepth => format!("{:.0}/{:.0}m", -transform.translation.y, DEPTH),
                SelLight => format!("{:.2}/1", light_at(transform.translation.y)),
                SelWaterTemp => format!("{:.2}/1", temperature_at(transform.translation.y)),
                SelActualSpeed => format!("{:.1}/{:.0}", velocity.0.length(), SPEED_REF),
                SelHeading => {
                    let (heading, _) = facing_angles(transform);
                    format!("{:+.0}/180", heading)
                }
                SelPitch => {
                    let (_, pitch) = facing_angles(transform);
                    format!("{:+.0}/90", pitch)
                }
                SelSize => format!("{:.2}/1", dna.size),
                SelCilia => format!("{:.1}/4", dna.cilia_power()),
                SelSpeed => format!("{:.2}/1", dna.speed),
                SelDensity => format!("{:.2}/1", dna.density),
                SelPhoto => format!("{:.2}/1", dna.photosynthesis),
                SelTeeth => format!("{:.2}/1", dna.teeth),
                SelHardness => format!("{:.2}/1", dna.hardness),
                SelMouth => format!("{:.2}/1", dna.mouth.size),
                SelSucker => format!("{:.2}/1", dna.sucker),
                SelEyes => format!("{}/{}", dna.eye_count(), MAX_EYES),
                SelSmell => format!("{:.2}/1", dna.smell),
                SelTouch => format!("{:.2}/1", dna.touch),
                SelTemp => format!("{:.2}/1", dna.preferred_temp),
                _ => "-".into(),
            }
        }
    }
}
