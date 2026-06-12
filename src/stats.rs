//! 통계: 개체군 현황과 평균 형질을 주기적으로 집계한다.
//! 평균 형질의 변화가 곧 진화의 방향이다.

use bevy::prelude::*;

use crate::cell::Cell;
use crate::dna::{Dna, Role};
use crate::food::Food;

#[derive(Resource, Default)]
pub struct SimStats {
    pub population: usize,
    pub births: u64,
    pub deaths: u64,
    pub max_generation: u32,
    pub avg_generation: f32,
    pub avg_energy_ratio: f32,
    // 형질에서 파생되는 생태 분류별 개체수 (사전 지정이 아니라 현재 형질 기준)
    pub producers: usize,
    pub predators: usize,
    pub parasites: usize,
    pub drifters: usize,
    // 운동성: 섬모 유무로 갈리는 정착성 vs 유영성
    pub sessile: usize,
    pub motile: usize,
    /// 떠다니는 사체 조각(디트리터스) 수
    pub detritus: usize,
    // 평균 형질 — 시간에 따른 변화가 진화를 보여준다
    pub avg_size: f32,
    pub avg_speed: f32,
    pub avg_photosynthesis: f32,
    pub avg_teeth: f32,
    pub avg_sucker: f32,
    /// 평균 눈 개수 (0~4) — 시각의 진화 방향
    pub avg_eyes: f32,
    pub avg_smell: f32,
    pub avg_touch: f32,
    pub avg_cilia: f32,
    /// 평균 생애 학습률 — 세대에 걸쳐 오르면 "학습 능력"이 선택되는 것
    pub avg_learn_rate: f32,
    pub fps: f32,
}

/// 0.5초마다 개체군 통계 집계
fn collect_stats(
    time: Res<Time<Real>>,
    mut timer: Local<Option<Timer>>,
    mut stats: ResMut<SimStats>,
    cells: Query<(&Dna, &Cell)>,
    food: Query<(), With<Food>>,
) {
    let timer = timer.get_or_insert_with(|| Timer::from_seconds(0.5, TimerMode::Repeating));
    if !timer.tick(time.delta()).just_finished() {
        return;
    }
    stats.detritus = food.iter().count();

    let mut n = 0usize;
    let (mut gen_sum, mut energy_sum) = (0f64, 0f64);
    let mut roles = [0usize; 4];
    let (mut sessile, mut motile) = (0usize, 0usize);
    let mut sums = [0f64; 10]; // size, speed, photo, teeth, sucker, vision, smell, touch, cilia, learn

    for (dna, cell) in cells.iter() {
        if !cell.alive {
            continue;
        }
        n += 1;
        gen_sum += cell.generation as f64;
        energy_sum += cell.energy_ratio() as f64;
        stats.max_generation = stats.max_generation.max(cell.generation);
        match dna.role() {
            Role::Producer => roles[0] += 1,
            Role::Predator => roles[1] += 1,
            Role::Parasite => roles[2] += 1,
            Role::Drifter => roles[3] += 1,
        }
        if dna.is_sessile() {
            sessile += 1;
        } else {
            motile += 1;
        }
        for (sum, value) in sums.iter_mut().zip([
            dna.size, dna.speed, dna.photosynthesis, dna.teeth,
            dna.sucker, dna.eye_count() as f32, dna.smell, dna.touch, dna.cilia_power(),
            dna.learn_rate,
        ]) {
            *sum += value as f64;
        }
    }

    stats.population = n;
    let div = n.max(1) as f64;
    stats.avg_generation = (gen_sum / div) as f32;
    stats.avg_energy_ratio = (energy_sum / div) as f32;
    [stats.producers, stats.predators, stats.parasites, stats.drifters] =
        [roles[0], roles[1], roles[2], roles[3]];
    [stats.sessile, stats.motile] = [sessile, motile];
    [
        stats.avg_size, stats.avg_speed, stats.avg_photosynthesis, stats.avg_teeth,
        stats.avg_sucker, stats.avg_eyes, stats.avg_smell, stats.avg_touch, stats.avg_cilia,
        stats.avg_learn_rate,
    ] = sums.map(|s| (s / div) as f32);
}

/// FPS는 실제 시간 기준으로 부드럽게 추적 (일시정지와 무관)
fn track_fps(time: Res<Time<Real>>, mut stats: ResMut<SimStats>) {
    let dt = time.delta_secs();
    if dt > 0.0 {
        stats.fps = stats.fps * 0.95 + (1.0 / dt) * 0.05;
    }
}

/// 10초마다 콘솔에 생태계 현황 로그 (밸런스 관찰용)
fn log_ecosystem(time: Res<Time<Real>>, mut timer: Local<Option<Timer>>, stats: Res<SimStats>) {
    let timer = timer.get_or_insert_with(|| Timer::from_seconds(10.0, TimerMode::Repeating));
    if !timer.tick(time.delta()).just_finished() {
        return;
    }
    info!(
        "fps={:.0} pop={} (prod {} / pred {} / para {} / drift {}) sessile {} motile {} detritus {} gen max {} avg {:.1} | births {} deaths {}",
        stats.fps, stats.population, stats.producers, stats.predators, stats.parasites, stats.drifters,
        stats.sessile, stats.motile, stats.detritus,
        stats.max_generation, stats.avg_generation, stats.births, stats.deaths,
    );
}

pub struct StatsPlugin;

impl Plugin for StatsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SimStats>()
            .add_systems(Update, (collect_stats, track_fps, log_ecosystem).in_set(crate::config::SimSet::Ui));
    }
}
