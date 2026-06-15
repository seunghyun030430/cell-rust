//! 행동: 접촉 시 포식/기생, 조건 충족 시 번식(돌연변이), 사망 처리(사체→먹이), 개체 유입.
//! 먹이사슬은 규칙이 아니라 형질(이빨/빨판/광합성)에서 자연히 발생한다.

use bevy::prelude::*;
use rand::Rng;

use crate::cell::{random_spawn_position, spawn_cell, Cell, CellAssets, MaterialCache};
use crate::config::*;
use crate::dna::Dna;
use crate::food::{spawn_detritus, Food, FoodAssets};
use crate::spatial::{living_snapshots, Snapshot, SpatialIndex};
use crate::stats::SimStats;

enum Interaction {
    /// 잡아먹기: 피식자는 죽고 에너지가 이전됨
    Predation { eater: Entity, victim: Entity },
    /// 빨판으로 에너지 흡수 (숙주는 즉사하지 않음)
    Suck { parasite: Entity, host: Entity },
}

/// 접촉한 셀 쌍 사이의 포식/기생 처리 (공간 격자로 가속)
fn eat(
    time: Res<Time>,
    mut cells: Query<(Entity, &Transform, &Dna, &mut Cell)>,
    mut index: Local<SpatialIndex>,
) {
    let dt = time.delta_secs().min(MAX_DT);
    if dt <= 0.0 {
        return;
    }

    index.rebuild(MAX_BODY_RADIUS * 2.2, living_snapshots(cells.iter()), |s| {
        s.pos
    });
    if index.snapshots().len() < 2 {
        return;
    }

    // 1차 패스(병렬): 각 셀이 "자기 입에 닿는 대상"을 찾아 자기가 거는 상호작용을 모은다.
    // 섭취는 **입(특정 부위)이 대상에 닿아야** 일어난다(몸 아무데나 닿는다고 먹지 않음).
    // 스캔은 읽기 전용이라 병렬, 실제 접촉은 드물어 push 때만 짧게 잠근다(경합 거의 없음).
    // 양 방향(a→b, b→a)은 각 셀이 가해자일 때 따로 처리돼 기존 unordered_pair 와 동치.
    let index = &*index;
    let collected = std::sync::Mutex::new(Vec::new());
    cells.par_iter().for_each(|(entity, transform, dna, cell)| {
        if !cell.alive || !cell.attack_intent {
            return;
        }
        let a = Snapshot::capture(entity, transform, dna, cell);
        index.for_each_near(a.pos, a.radius + MAX_BODY_RADIUS + MOUTH_REACH + 0.5, |b| {
            if b.entity == entity || !a.mouth_touches(b) {
                return;
            }
            let it = if a.can_eat(b) {
                Interaction::Predation {
                    eater: entity,
                    victim: b.entity,
                }
            } else if a.can_suck(b) {
                Interaction::Suck {
                    parasite: entity,
                    host: b.entity,
                }
            } else {
                return;
            };
            collected.lock().unwrap().push(it);
        });
    });
    let interactions = collected.into_inner().unwrap();

    // 2차 패스: 적용
    for interaction in interactions {
        match interaction {
            Interaction::Predation { eater, victim } => {
                let Ok([(_, _, _, mut e_cell), (_, _, v_dna, mut v_cell)]) =
                    cells.get_many_mut([eater, victim])
                else {
                    continue;
                };
                if !e_cell.alive || !v_cell.alive {
                    continue; // 같은 프레임에 이미 먹혔으면 무시
                }
                let v_radius = v_cell.radius(v_dna);
                let meat = v_cell.energy * EAT_EFFICIENCY + MEAT_VALUE * v_radius * v_radius;
                v_cell.alive = false;
                v_cell.energy = 0.0;
                e_cell.energy = (e_cell.energy + meat).min(e_cell.capacity);
            }
            Interaction::Suck { parasite, host } => {
                let Ok([(_, _, p_dna, mut p_cell), (_, _, _, mut h_cell)]) =
                    cells.get_many_mut([parasite, host])
                else {
                    continue;
                };
                if !p_cell.alive || !h_cell.alive {
                    continue;
                }
                let drain = (SUCK_RATE * p_dna.sucker * dt).min(h_cell.energy);
                h_cell.energy -= drain;
                p_cell.energy = (p_cell.energy + drain * SUCK_EFFICIENCY).min(p_cell.capacity);
            }
        }
    }
}

/// 번식: 에너지가 넉넉한 성체가 돌연변이된 자손을 만든다 — 진화의 엔진
#[allow(clippy::too_many_arguments)]
fn reproduce(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: ResMut<MaterialCache>,
    assets: Res<CellAssets>,
    mut stats: ResMut<SimStats>,
    mut cells: Query<(&Transform, &Dna, &mut Cell)>,
) {
    let mut population = cells.iter().filter(|(_, _, c)| c.alive).count();
    let mut rng = rand::rng();

    for (transform, dna, mut cell) in cells.iter_mut() {
        if population >= MAX_POPULATION {
            break;
        }
        // 생리적 조건(성숙/나이/에너지) + 신경망의 번식 의지가 모두 충족돼야 번식
        if !cell.can_reproduce() || !cell.reproduce_intent {
            continue;
        }
        cell.energy -= cell.capacity * REPRO_COST_RATIO;

        let child_dna = dna.mutate(&mut rng);
        let offset = Vec3::new(
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
        )
        .normalize_or_zero()
            * (cell.radius(dna) * 2.5);
        spawn_cell(
            &mut commands,
            &mut materials,
            &mut cache,
            &assets,
            child_dna,
            transform.translation + offset,
            cell.generation + 1,
            CHILD_ENERGY_RATIO,
        );
        stats.births += 1;
        population += 1;
    }
}

/// 사망: 포식당함(사체 없음) / 굶주림·노화(사체→디트리터스로 분해) 처리
fn deaths(
    mut commands: Commands,
    mut stats: ResMut<SimStats>,
    food_assets: Res<FoodAssets>,
    food_count: Query<(), With<Food>>,
    cells: Query<(Entity, &Transform, &Dna, &Cell)>,
) {
    let mut n_food = food_count.iter().count();
    let mut rng = rand::rng();

    for (entity, transform, dna, cell) in cells.iter() {
        if !cell.alive {
            commands.entity(entity).try_despawn(); // 포식당함 — 포식자가 이미 섭취
            stats.deaths += 1;
            continue;
        }
        if cell.energy <= STARVE_THRESHOLD {
            // 굶어 죽음 — 몸이 무기질 조각으로 분해된다(수명은 따로 없다). 상한이 가까우면
            // 들어갈 칸 수만큼만 '더 적게·더 크게' 쪼개 biomass(에너지)를 보존한다(증발 방지).
            let chunks = CORPSE_CHUNKS.min(MAX_NUTRIENT.saturating_sub(n_food));
            if chunks > 0 {
                let radius = cell.radius(dna);
                let biomass = 12.0 * radius * radius + cell.energy.max(0.0) * 0.5;
                spawn_detritus(
                    &mut commands,
                    &food_assets,
                    transform.translation,
                    biomass,
                    radius,
                    chunks,
                    &mut rng,
                );
                n_food += chunks;
            }
            commands.entity(entity).try_despawn();
            stats.deaths += 1;
        }
    }
}

/// 전멸 방지: 개체수가 바닥나면 외해에서 새 개체가 유입된다
fn immigration(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: ResMut<MaterialCache>,
    assets: Res<CellAssets>,
    cells: Query<&Cell>,
) {
    let population = cells.iter().filter(|c| c.alive).count();
    if population >= MIN_POPULATION {
        return;
    }
    let mut rng = rand::rng();
    for _ in 0..20 {
        let dna = Dna::random(&mut rng);
        let pos = random_spawn_position(&mut rng);
        spawn_cell(
            &mut commands,
            &mut materials,
            &mut cache,
            &assets,
            dna,
            pos,
            0,
            0.7,
        );
    }
}

pub struct BehaviorPlugin;

impl Plugin for BehaviorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(SimStep, eat.in_set(SimSet::Life))
            .add_systems(
                SimStep,
                (reproduce, deaths, immigration)
                    .chain()
                    .in_set(SimSet::Population),
            );
    }
}
