//! 무기질/영양분 입자 (작은 공): 모든 먹이의 통일된 형태.
//! 두 가지 출처 — (1) 외부 무기질이 월드 랜덤 좌표에 떨어지고, (2) 셀이 죽으면 대량의
//! 영양분 조각으로 분해된다. 접촉한 셀이 주워 먹어 에너지로 흡수한다(섬모 청소자 지위).

use bevy::prelude::*;
use rand::Rng;

use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::spatial::SpatialGrid;

/// 먹을 수 있는 영양분 입자
#[derive(Component)]
pub struct Food {
    pub energy: f32,
}

#[derive(Resource)]
pub struct FoodAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

fn init_food_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(FoodAssets {
        mesh: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.6, 0.62, 0.55), // 무기질빛 회백색
            emissive: LinearRgba::new(0.05, 0.05, 0.05, 1.0),
            perceptual_roughness: 1.0,
            ..default()
        }),
    });
}

fn spawn_one(commands: &mut Commands, assets: &FoodAssets, pos: Vec3, energy: f32, scale: f32) {
    commands.spawn((
        Food { energy },
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.material.clone()),
        Transform::from_translation(pos).with_scale(Vec3::splat(scale)),
    ));
}

/// 사체를 여러 조각의 영양분으로 분해해 흩뿌린다 (사망 시)
pub fn spawn_detritus(
    commands: &mut Commands,
    assets: &FoodAssets,
    pos: Vec3,
    total_energy: f32,
    body_radius: f32,
    rng: &mut impl Rng,
) {
    let e_each = total_energy / CORPSE_CHUNKS as f32;
    let r = (body_radius * 0.35).clamp(0.18, 0.6);
    for _ in 0..CORPSE_CHUNKS {
        let offset = Vec3::new(
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
        ) * body_radius;
        spawn_one(commands, assets, pos + offset, e_each, r);
    }
}

/// 외부 무기질이 월드 랜덤 좌표에 주기적으로 생성된다 (에너지의 외부 입력)
fn spawn_minerals(
    time: Res<Time>,
    mut acc: Local<f32>,
    mut commands: Commands,
    assets: Res<FoodAssets>,
    food_count: Query<(), With<Food>>,
) {
    *acc += time.delta_secs();
    if *acc < MINERAL_SPAWN_INTERVAL {
        return;
    }
    *acc = 0.0;
    let mut n = food_count.iter().count();
    let mut rng = rand::rng();
    for _ in 0..MINERAL_PER_SPAWN {
        if n >= MAX_NUTRIENT {
            break;
        }
        let pos = Vec3::new(
            rng.random_range(-HALF_X..HALF_X),
            rng.random_range(-DEPTH..-1.0),
            rng.random_range(-HALF_Z..HALF_Z),
        );
        spawn_one(&mut commands, &assets, pos, MINERAL_ENERGY, 0.3);
        n += 1;
    }
}

/// 영양분은 천천히 가라앉아 해저에 쌓인다 (분해 소실 없음 — 먹혀야 사라진다)
fn food_sink(time: Res<Time>, mut food: Query<&mut Transform, With<Food>>) {
    let dt = time.delta_secs().min(MAX_DT);
    for mut transform in food.iter_mut() {
        let r = transform.scale.x;
        transform.translation.y = (transform.translation.y - 2.0 * dt).max(-DEPTH + r);
    }
}

/// 접촉한 셀이 영양분을 주워 먹는다 (공간 격자로 가속)
fn eat_food(
    mut commands: Commands,
    mut cells: Query<(Entity, &Transform, &Dna, &mut Cell)>,
    food: Query<(Entity, &Transform, &Food)>,
) {
    let list: Vec<(Entity, Vec3, f32)> = cells
        .iter()
        .filter(|(_, _, _, c)| c.alive)
        .map(|(e, t, dna, c)| (e, t.translation, c.radius(dna)))
        .collect();
    if list.is_empty() {
        return;
    }
    let grid = SpatialGrid::from_positions(4.0, list.iter().map(|c| c.1));

    let mut eaten: Vec<(Entity, f32, Entity)> = Vec::new();
    for (food_e, food_t, f) in food.iter() {
        let fp = food_t.translation;
        let fr = food_t.scale.x;
        let mut best: Option<(f32, usize)> = None;
        grid.for_each_near(fp, fr + 1.6, |i| {
            let (_, cp, cr) = list[i];
            let d = fp.distance(cp);
            if d < fr + cr && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, i));
            }
        });
        if let Some((_, i)) = best {
            eaten.push((list[i].0, f.energy * NUTRIENT_EFFICIENCY, food_e));
        }
    }

    for (cell_e, energy, food_e) in eaten {
        if let Ok((_, _, _, mut cell)) = cells.get_mut(cell_e) {
            cell.energy = (cell.energy + energy).min(cell.capacity);
        }
        commands.entity(food_e).despawn();
    }
}

pub struct FoodPlugin;

impl Plugin for FoodPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, init_food_assets).add_systems(
            Update,
            (spawn_minerals, food_sink, eat_food).in_set(SimSet::Life),
        );
    }
}
