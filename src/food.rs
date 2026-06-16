//! 무기질/영양분 입자 (작은 공): 모든 먹이의 통일된 형태.
//! 두 가지 출처 — (1) 외부 무기질이 월드 랜덤 좌표에 떨어지고, (2) 셀이 죽으면 대량의
//! 영양분 조각으로 분해된다. 접촉한 셀이 주워 먹어 에너지로 흡수한다(섬모 청소자 지위).

use bevy::prelude::*;
use rand::Rng;

use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::schedule::{SimSet, SimStep};
use crate::spatial::{living_snapshots, SpatialIndex};

/// 먹을 수 있는 영양분 입자. 강도(hardness) 이상의 깨무는 힘이 있어야 부숴 먹을 수 있고,
/// 반지름(=Transform 스케일)이 입 크기 이하라야 삼킨다.
#[derive(Component)]
pub struct Food {
    pub energy: f32,
    pub hardness: f32,
}

#[derive(Resource)]
pub struct FoodAssets {
    pub mesh: Handle<Mesh>,
    /// 무기물 종류 A/B/C 별 머티리얼 (색으로 구분)
    pub mats: [Handle<StandardMaterial>; 3],
}

fn init_food_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mat = |rgb: (f32, f32, f32)| StandardMaterial {
        base_color: Color::srgb(rgb.0, rgb.1, rgb.2),
        emissive: LinearRgba::new(rgb.0 * 0.1, rgb.1 * 0.1, rgb.2 * 0.1, 1.0),
        perceptual_roughness: 1.0,
        ..default()
    };
    commands.insert_resource(FoodAssets {
        mesh: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()),
        mats: [
            materials.add(mat((0.70, 0.72, 0.60))), // A: 무른 회백색
            materials.add(mat((0.72, 0.58, 0.35))), // B: 단단한 황갈색
            materials.add(mat((0.55, 0.45, 0.70))), // C: 가장 단단한 보랏빛 광석
        ],
    });
}

fn spawn_one(
    commands: &mut Commands,
    assets: &FoodAssets,
    pos: Vec3,
    energy: f32,
    radius: f32,
    hardness: f32,
    kind: usize,
) {
    commands.spawn((
        Food { energy, hardness },
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.mats[kind].clone()),
        Transform::from_translation(pos).with_scale(Vec3::splat(radius)),
    ));
}

/// 사체를 여러 조각의 영양분으로 분해해 흩뿌린다 (사망 시)
pub fn spawn_detritus(
    commands: &mut Commands,
    assets: &FoodAssets,
    pos: Vec3,
    total_energy: f32,
    body_radius: f32,
    chunks: usize, // 실제로 흩뿌릴 조각 수 — 상한이 가까우면 더 적게(대신 더 크게) 쪼개 에너지 보존
    rng: &mut impl Rng,
) {
    if chunks == 0 {
        return;
    }
    let e_each = total_energy / chunks as f32;
    let r = (body_radius * 0.35).clamp(0.18, 0.6);
    for _ in 0..chunks {
        let offset = Vec3::new(
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
        ) * body_radius;
        // 사체는 무른 유기물 — A 종류(강도 0)로 둬 청소부가 쉽게 먹는다
        spawn_one(commands, assets, pos + offset, e_each, r, 0.0, 0);
    }
}

/// A/B/C 가중치로 무기물 종류 하나를 고른다
fn pick_mineral_kind(rng: &mut impl Rng) -> usize {
    let total: f32 = MINERAL_WEIGHTS.iter().sum();
    let mut pick = rng.random_range(0.0..total);
    for (k, &w) in MINERAL_WEIGHTS.iter().enumerate() {
        if pick < w {
            return k;
        }
        pick -= w;
    }
    0
}

/// 시작 시 무기물을 미리 대량으로 흩뿌린다 — 초기 개체가 먹이 누적을 기다리다 굶지 않게.
/// PostStartup 이라 init_food_assets(Startup)가 끝나 FoodAssets 가 준비된 뒤 실행된다.
fn seed_minerals(mut commands: Commands, assets: Res<FoodAssets>) {
    let mut rng = rand::rng();
    for _ in 0..INITIAL_MINERALS.min(MAX_NUTRIENT) {
        let pos = Vec3::new(
            rng.random_range(-HALF_X..HALF_X),
            rng.random_range(-DEPTH..-1.0),
            rng.random_range(-HALF_Z..HALF_Z),
        );
        let kind = pick_mineral_kind(&mut rng);
        let (radius, hardness, energy) = MINERAL_KINDS[kind];
        spawn_one(&mut commands, &assets, pos, energy, radius, hardness, kind);
    }
}

/// 무기물 생성 주기당 개수 — **런타임 조절용**(설정 패널 -/+ 버튼). 기본값 = MINERAL_PER_SPAWN.
/// 값을 조절하며 생태계를 실시간으로 지켜볼 수 있다.
#[derive(Resource)]
pub struct MineralRate(pub usize);

impl Default for MineralRate {
    fn default() -> Self {
        Self(MINERAL_PER_SPAWN)
    }
}

/// 외부 무기질이 월드 랜덤 좌표에 주기적으로 생성된다 (에너지의 외부 입력)
fn spawn_minerals(
    time: Res<Time>,
    mut acc: Local<f32>,
    mut commands: Commands,
    assets: Res<FoodAssets>,
    rate: Res<MineralRate>,
    food_count: Query<(), With<Food>>,
) {
    *acc += time.delta_secs();
    if *acc < MINERAL_SPAWN_INTERVAL {
        return;
    }
    *acc = 0.0;
    let mut n = food_count.iter().count();
    let mut rng = rand::rng();
    for _ in 0..rate.0 {
        if n >= MAX_NUTRIENT {
            break;
        }
        let pos = Vec3::new(
            rng.random_range(-HALF_X..HALF_X),
            rng.random_range(-DEPTH..-1.0),
            rng.random_range(-HALF_Z..HALF_Z),
        );
        let kind = pick_mineral_kind(&mut rng);
        let (radius, hardness, energy) = MINERAL_KINDS[kind];
        spawn_one(&mut commands, &assets, pos, energy, radius, hardness, kind);
        n += 1;
    }
}

/// 영양분의 수직 거동: 약한 부력(무른 건 위·단단한 건 아래 '경향') + 바다 상하 순환류(난류)가 섞는다.
/// 예전엔 부력만 강해 오래 두면 전부 수면/해저에 눌러붙어 중층이 텅 비었다 — 순환류로 항상 섞이게 한다.
/// 소실 없음(먹혀야 사라짐). 수면(-r)~해저(-DEPTH+r) 사이로 가둔다.
fn food_drift(time: Res<Time>, mut food: Query<(&mut Transform, &Food)>) {
    let dt = time.delta_secs().min(MAX_DT);
    let t = time.elapsed_secs();
    for (mut transform, f) in food.iter_mut() {
        let p = transform.translation;
        let r = transform.scale.x;
        // 부력: 중립 hardness 기준 위/아래 '경향'만 (약하게)
        let buoyancy = (FOOD_NEUTRAL_HARDNESS - f.hardness) * FOOD_BUOYANCY;
        // 상하 순환류: 위치·시간에 따라 오르내리는 큰 순환 셀(두 방향 사인) → 먹이를 수층 전체로 섞음
        let current =
            ((p.x * 0.018 + t * 0.27).sin() + (p.z * 0.021 - t * 0.19).sin()) * FOOD_CURRENT;
        let vy = buoyancy + current;
        transform.translation.y = (p.y + vy * dt).clamp(-DEPTH + r, -r);
    }
}

/// 접촉한 셀이 영양분을 주워 먹는다 (공간 격자로 가속).
/// **입에 닿아야** 하고, 무기물 반지름이 입 크기 이하이며, 깨무는 힘 ≥ 무기물 강도라야 먹는다.
/// (무른 A는 힘 0이라 이빨 없어도 OK → 초식/청소부 niche)
fn eat_food(
    mut commands: Commands,
    mut cells: Query<(Entity, &Transform, &Dna, &mut Cell)>,
    food: Query<(Entity, &Transform, &Food)>,
    mut index: Local<SpatialIndex>,
) {
    // 입(mouth) 위치를 격자 기준으로 둔 인덱스 — 먹이는 입에 닿아야 섭취된다. Local 버퍼 재사용.
    index.rebuild(4.0, living_snapshots(cells.iter()), |s| s.mouth_pos);
    if index.snapshots().is_empty() {
        return;
    }

    let mut eaten: Vec<(Entity, f32, Entity)> = Vec::new();
    for (food_e, food_t, f) in food.iter() {
        let fp = food_t.translation;
        let fr = food_t.scale.x;
        let mut best: Option<(f32, Entity)> = None;
        index.for_each_near(fp, fr + MOUTH_REACH + 2.2, |s| {
            let d = fp.distance(s.mouth_pos);
            // 입 접촉 + 크기 통과 + 힘 통과
            if d <= fr + s.mouth_reach
                && fr <= s.max_food_radius
                && s.bite_force >= f.hardness
                && best.is_none_or(|(bd, _)| d < bd)
            {
                best = Some((d, s.entity));
            }
        });
        if let Some((_, e)) = best {
            eaten.push((e, f.energy * NUTRIENT_EFFICIENCY, food_e));
        }
    }

    for (cell_e, energy, food_e) in eaten {
        if let Ok((_, _, _, mut cell)) = cells.get_mut(cell_e) {
            cell.energy = (cell.energy + energy).min(cell.capacity);
        }
        commands.entity(food_e).try_despawn();
    }
}

pub struct FoodPlugin;

impl Plugin for FoodPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MineralRate>()
            .add_systems(Startup, init_food_assets)
            .add_systems(PostStartup, seed_minerals) // 초반 먹이 시딩 (FoodAssets 준비 후)
            .add_systems(
                SimStep,
                (spawn_minerals, food_drift, eat_food).in_set(SimSet::Life),
            );
    }
}
