//! Cell: 시뮬레이션의 기본 생명체.
//! 내부 상태(에너지/배고픔/성장/나이)와 대사를 담당한다.
//! 이빨·섬모 같은 형질은 몸에 붙은 자식 메시로 실제로 보인다.

use bevy::camera::visibility::{RenderLayers, VisibilityRange};
use bevy::prelude::*;
use rand::Rng;
use std::collections::HashMap;

use crate::brain::Brain;
use crate::config::*;
use crate::dna::Dna;
use crate::environment::{light_at, temperature_at};
use crate::schedule::{SimSet, SimStep};

/// 셀의 내부 상태
#[derive(Component)]
pub struct Cell {
    /// 현재 에너지 (STARVE_THRESHOLD 이하면 굶어 죽음 — 수명은 따로 없다)
    pub energy: f32,
    /// 에너지 최대 용량 (DNA 크기에서 결정)
    pub capacity: f32,
    /// 성장 지수 0.45(유체) ~ 1.0(성체)
    pub growth: f32,
    /// 나이 (초) — 번식 가능 최소 나이 판정용
    pub age: f32,
    /// 세대 번호 (진화 추적용)
    pub generation: u32,
    /// 생존 여부 (포식당하면 false → 사망 시스템이 제거, 사체는 안 남김)
    pub alive: bool,
    /// 이번 프레임 섬모 총 출력 (physics가 계산, metabolism이 에너지 비용으로 사용)
    pub exertion: f32,
    /// 신경망의 공격 의지 — 능력이 돼도 이게 켜져야 실제로 문다(정착성은 항상 매복)
    pub attack_intent: bool,
    /// 신경망의 번식 의지 — 조건이 돼도 이게 켜져야 번식한다(정착성은 항상 허용)
    pub reproduce_intent: bool,
    /// 직전 학습 틱의 에너지 — 헤비안 보상(Δ에너지) 계산용
    pub prev_energy: f32,
}

impl Cell {
    pub fn new(dna: &Dna, generation: u32, energy_ratio: f32) -> Self {
        let capacity = dna.energy_capacity();
        let energy = capacity * energy_ratio;
        Self {
            energy,
            capacity,
            growth: GROWTH_JUVENILE,
            age: 0.0,
            generation,
            alive: true,
            exertion: 0.0,
            attack_intent: true,
            reproduce_intent: true,
            prev_energy: energy,
        }
    }

    /// 현재 몸 반지름 (성장에 따라 커짐)
    pub fn radius(&self, dna: &Dna) -> f32 {
        dna.adult_radius() * self.growth
    }

    pub fn energy_ratio(&self) -> f32 {
        (self.energy / self.capacity).clamp(0.0, 1.0)
    }

    pub fn is_mature(&self) -> bool {
        self.growth >= ADULT_GROWTH_THRESHOLD
    }

    /// 번식 가능 조건
    pub fn can_reproduce(&self) -> bool {
        self.alive
            && self.is_mature()
            && self.age >= REPRO_MIN_AGE
            && self.energy >= self.capacity * REPRO_ENERGY_RATIO
    }
}

/// 셀들이 공유하는 렌더링 자산 (메시 + 부속기관 머티리얼)
#[derive(Resource)]
pub struct CellAssets {
    pub sphere: Handle<Mesh>,
    pub cone: Handle<Mesh>,     // 이빨
    pub cylinder: Handle<Mesh>, // 섬모
    pub tooth_mat: Handle<StandardMaterial>,
    pub cilia_mat: Handle<StandardMaterial>,
    pub mouth_mat: Handle<StandardMaterial>, // 입(섭취 부위) 표식
}

/// 몸 색 머티리얼 캐시. 색을 양자화해 재사용 → 대규모 개체군에서 드로우콜 배칭.
#[derive(Resource, Default)]
pub struct MaterialCache(HashMap<(u8, u8, u8), Handle<StandardMaterial>>);

fn quantize(color: Color) -> (u8, u8, u8) {
    let s = color.to_srgba();
    let q = |x: f32| (x.clamp(0.0, 1.0) * 5.0).round() as u8; // 0..5 (216색)
    (q(s.red), q(s.green), q(s.blue))
}

fn body_material(
    cache: &mut MaterialCache,
    materials: &mut Assets<StandardMaterial>,
    color: Color,
) -> Handle<StandardMaterial> {
    let key = quantize(color);
    cache
        .0
        .entry(key)
        .or_insert_with(|| {
            let c = Color::srgb(key.0 as f32 / 5.0, key.1 as f32 / 5.0, key.2 as f32 / 5.0);
            materials.add(StandardMaterial {
                base_color: c,
                emissive: LinearRgba::from(c) * 0.25, // 어두운 심해에서도 보이도록
                perceptual_roughness: 0.6,
                ..default()
            })
        })
        .clone()
}

/// 셀 한 마리를 월드에 스폰한다 (초기 생성/번식/유입 공용)
#[allow(clippy::too_many_arguments)]
pub fn spawn_cell(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    cache: &mut MaterialCache,
    assets: &CellAssets,
    dna: Dna,
    position: Vec3,
    generation: u32,
    energy_ratio: f32,
) -> Entity {
    let cell = Cell::new(&dna, generation, energy_ratio);
    let radius = cell.radius(&dna);
    // 체형 타원체는 '몸체 메시 자식'에만 비균일 스케일로 건다(아래). 부모(셀 엔티티)는 성장만
    // 반영하는 균일 스케일(radius) — 그래야 부속기관(이빨·섬모) 자식이 함께 늘어나지 않는다.
    let axes = dna.body_axes_unit(); // dna 가 spawn 으로 move 되기 전에 계산
    let material = body_material(cache, materials, dna.color());
    let brain = Brain::new(&dna.brain, dna.eyes.len());

    // 부속기관(이빨/섬모/입)은 스폰 시 붙이지 않는다 — appendage_lod 가 카메라 거리에 따라
    // 가까운 셀에만 자식 엔티티로 생성/제거한다(원거리 군집의 수만 엔티티 비용 제거).
    commands
        .spawn((
            cell,
            dna,
            brain,
            crate::physics::Velocity::default(),
            crate::physics::AngularVelocity::default(),
            Visibility::default(),
            Transform::from_translation(position).with_scale(Vec3::splat(radius)),
        ))
        .with_children(|p| {
            // 몸체: 구체 메시를 체형 타원체로 늘린다(이 자식만 비균일 스케일). 항상 보인다.
            p.spawn((
                BodyMesh,
                Mesh3d(assets.sphere.clone()),
                MeshMaterial3d(material),
                Transform::from_scale(axes),
            ));
        })
        .id()
}

/// 섬모 자식 메시. 헤엄칠 때 base_rot 둘레로 박자에 맞춰 흔들린다.
#[derive(Component)]
pub struct Cilium {
    base_rot: Quat,
    phase: f32,
}

/// 입(섭취 부위) 표식 + 이빨(입 둘레 원뿔) + 섬모(부착 방향마다 가는 막대)를 형질에 맞춰 붙인다.
/// cilia = [(부착 방향, 파워)] — 파워가 셀수록 길고 굵게 그린다.
pub(crate) fn spawn_appendages(
    p: &mut ChildSpawnerCommands,
    assets: &CellAssets,
    axes: Vec3, // 체형 축 배율 — 부착 '위치'만 타원체 표면으로 옮긴다(메시 크기는 균일 유지)
    teeth: f32,
    mouth: Option<(Vec3, f32)>, // (방향, 크기) — 없으면(순수 광합성자) 입·이빨을 안 그린다
    cilia: &[(Vec3, Vec3, Vec3, f32)], // (부착위치 pos, 전방 fwd, 횡 trans, 파워)
    layers: RenderLayers,              // 렌더 레이어 — 월드(0) 또는 프리뷰(2)에 같은 코드 재사용
) {
    // 원거리 개체에선 부속기관을 컬링(LOD). 카메라 거리가 APPENDAGE_LOD_DIST 를 넘으면
    // 엔진이 자동으로 그리지 않는다 — 섬모 2가닥×다수로 늘어난 메시를 줌아웃 시 절약.
    // 레이어도 함께 묶어 각 부속기관에 부여한다(중첩 튜플도 Bundle).
    let lod = || (VisibilityRange::abrupt(0.0, APPENDAGE_LOD_DIST), layers.clone());

    // 입(있을 때만): 입 구체 + 이빨 다발. 입이 없으면(순수 광합성자) 둘 다 안 그린다.
    if let Some((mouth_dir, mouth_size)) = mouth {
        let mouth_dir = mouth_dir.normalize_or(Vec3::Z);
        let gape = 0.18 + 0.4 * mouth_size;
        p.spawn((
            Mesh3d(assets.sphere.clone()),
            MeshMaterial3d(assets.mouth_mat.clone()),
            Transform {
                translation: mouth_dir * 0.92 * axes,
                scale: Vec3::splat(gape),
                ..default()
            },
            lod(),
        ));

        // 이빨: 입 둘레에 원뿔 다발(입 방향 기준). 형질이 강할수록 많고 길다.
        if teeth > 0.2 {
            let to_mouth = Quat::from_rotation_arc(Vec3::Z, mouth_dir);
            let n = (1.0 + 5.0 * teeth) as usize;
            let len = 0.3 + 0.5 * teeth;
            for i in 0..n {
                let angle = i as f32 / n as f32 * std::f32::consts::TAU;
                let tilt = 0.6_f32;
                let local = (Vec3::Z * tilt.cos()
                    + (Vec3::X * angle.cos() + Vec3::Y * angle.sin()) * tilt.sin())
                .normalize();
                let dir = to_mouth * local;
                p.spawn((
                    Mesh3d(assets.cone.clone()),
                    MeshMaterial3d(assets.tooth_mat.clone()),
                    Transform {
                        translation: dir * 1.05 * axes,
                        rotation: Quat::from_rotation_arc(Vec3::Y, dir),
                        scale: Vec3::new(0.14, len, 0.14),
                    },
                    lod(),
                ));
            }
        }
    }

    // 섬모: 부착 위치(pos)마다 전방추진(fwd, 긴 막대)과 횡추진(trans, 짧은 막대) 두 가닥.
    for (j, &(pos, fwd, trans, power)) in cilia.iter().enumerate() {
        let pos = pos.normalize_or(Vec3::Z);
        let thick = 0.04 + 0.08 * power;
        // 전방추진 가닥 (길다)
        let fwd = fwd.normalize_or(Vec3::Z);
        let fwd_rot = Quat::from_rotation_arc(Vec3::Y, fwd);
        p.spawn((
            Mesh3d(assets.cylinder.clone()),
            MeshMaterial3d(assets.cilia_mat.clone()),
            Transform {
                translation: pos * axes,
                rotation: fwd_rot,
                scale: Vec3::new(thick, 0.3 + 0.7 * power, thick),
            },
            Cilium {
                base_rot: fwd_rot,
                phase: j as f32 * 0.7,
            },
            lod(),
        ));
        // 횡추진 가닥 (짧다)
        let trans = trans.normalize_or(Vec3::X);
        let trans_rot = Quat::from_rotation_arc(Vec3::Y, trans);
        p.spawn((
            Mesh3d(assets.cylinder.clone()),
            MeshMaterial3d(assets.cilia_mat.clone()),
            Transform {
                translation: pos * axes,
                rotation: trans_rot,
                scale: Vec3::new(thick * 0.8, 0.18 + 0.4 * power, thick * 0.8),
            },
            Cilium {
                base_rot: trans_rot,
                phase: j as f32 * 0.7 + 1.6,
            },
            lod(),
        ));
    }
}

/// 무작위 초기 위치 (빛이 닿는 상층부)
pub fn random_spawn_position(rng: &mut impl Rng) -> Vec3 {
    Vec3::new(
        rng.random_range(-HALF_X * 0.9..HALF_X * 0.9),
        rng.random_range(-DEPTH * 0.45..-2.0),
        rng.random_range(-HALF_Z * 0.9..HALF_Z * 0.9),
    )
}

/// 초기 개체군: 전부 무작위 유전체. 역할은 진화로 드러난다.
fn spawn_initial_population(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: ResMut<MaterialCache>,
    assets: Res<CellAssets>,
) {
    let mut rng = rand::rng();
    for _ in 0..INITIAL_CELLS {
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

fn init_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let tooth_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.95, 0.88),
        emissive: LinearRgba::new(0.2, 0.2, 0.18, 1.0),
        perceptual_roughness: 0.4,
        ..default()
    });
    let cilia_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.75, 0.9, 0.95),
        emissive: LinearRgba::new(0.1, 0.15, 0.18, 1.0),
        perceptual_roughness: 0.8,
        ..default()
    });
    let mouth_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.15, 0.02, 0.04), // 어두운 입 구멍
        emissive: LinearRgba::new(0.12, 0.0, 0.02, 1.0),
        perceptual_roughness: 0.9,
        ..default()
    });
    commands.insert_resource(CellAssets {
        sphere: meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap()),
        cone: meshes.add(Cone::new(0.5, 1.0).mesh()),
        cylinder: meshes.add(Cylinder::new(1.0, 1.0).mesh()),
        tooth_mat,
        cilia_mat,
        mouth_mat,
    });
    commands.insert_resource(MaterialCache::default());
}

/// 대사: 에너지 수입(광합성)과 지출(유지비/유영/스트레스), 성장, 노화
fn metabolism(time: Res<Time>, mut cells: Query<(&Transform, &Dna, &mut Cell)>) {
    let dt = time.delta_secs().min(MAX_DT);
    if dt <= 0.0 {
        return;
    }
    for (transform, dna, mut cell) in cells.iter_mut() {
        if !cell.alive {
            continue;
        }
        let y = transform.translation.y;
        let light = light_at(y);
        let temp = temperature_at(y);
        let radius = cell.radius(dna);

        // 수입: 광합성. 빛은 '노출 표면적'(∝ radius²)으로만 모이고(약한 태양 플럭스가 상한),
        // 헤엄치면(basking 불가)·이빨/강도 같은 불투명 조직에 투자하면 효율이 급락한다.
        // → 크고·빠르고·무장한 '동물'일수록 광합성이 무력해진다(실제 진화에서 동물이 버린 이유).
        // 표면적: 같은 부피라도 납작할수록(동전형) 빛 받는 면이 넓다(photo_surface_factor).
        let area = radius * radius * dna.photo_surface_factor();
        let basking = 1.0 / (1.0 + PHOTO_MOTION_PENALTY * cell.exertion);
        let translucency = (1.0 - PHOTO_OPACITY_COEF * (dna.teeth + dna.hardness)).max(0.0);
        let income = if PHOTOSYNTHESIS_ENABLED {
            dna.photosynthesis * light * area * basking * translucency * PHOTO_RATE
        } else {
            0.0 // 광합성 OFF — 에너지는 먹이(포식·무기물 섭취)에서만 온다
        };

        // 지출: (형질 유지비 + 부피 기초대사) × 온도 대사율 + 온도 스트레스 + 유영 비용.
        // 기초대사는 질량(∝ radius³)에 비례 — 채광은 r²로 늘지만 수요는 r³로 늘어,
        // 큰 몸은 빛만으로 못 산다(표면적 vs 부피 법칙) → 포식·섭취로 내몰린다.
        let temp_metabolism = TEMP_METABOLISM_BASE + TEMP_METABOLISM_RANGE * temp; // 따뜻할수록 대사 빠름
        let temp_stress = (temp - dna.preferred_temp).abs() * TEMP_STRESS_COEF;
        let basal = BODY_BASAL_COST * radius * radius * radius;
        // 유영 비용은 섬모 총 출력에 비례 (출력이 셀수록 에너지 소모↑)
        let swim_cost = cell.exertion * (SWIM_COST_SIZE_BASE + dna.size) * SWIM_COST_COEF;
        let grow_cost = if cell.growth < 1.0 { GROW_COST } else { 0.0 };
        let expense =
            (dna.maintenance() + basal) * temp_metabolism + temp_stress + swim_cost + grow_cost;

        cell.energy = (cell.energy + (income - expense) * dt).min(cell.capacity);

        // 성장: 에너지가 넉넉할 때만
        if cell.growth < 1.0 && cell.energy_ratio() > GROWTH_ENERGY_THRESHOLD {
            cell.growth = (cell.growth + GROWTH_RATE * dt).min(1.0);
        }

        cell.age += dt;
    }
}

/// 생애 학습(보상조절 헤비안): 직전 틱 대비 에너지 변화(보상)로 출력 시냅스를 갱신한다.
/// 정착성 개체는 신경망을 안 쓰므로 건너뛴다. 학습은 Brain.w2(가소적 복사본)만 바꾸고
/// 유전체는 그대로라, 결과는 유전되지 않는다(다윈식; 학습 능력만 진화).
fn hebbian_learning(mut cells: Query<(&Dna, &mut Brain, &mut Cell)>) {
    for (dna, mut brain, mut cell) in cells.iter_mut() {
        if !cell.alive || dna.is_sessile() {
            continue;
        }
        let reward = ((cell.energy - cell.prev_energy) / cell.capacity.max(1.0) * REWARD_GAIN)
            .clamp(-1.0, 1.0);
        cell.prev_energy = cell.energy;
        brain.reward_modulate(dna.learn_rate * LEARN_RATE_SCALE, reward);
    }
}

/// 섬모 박자 애니메이션: 추진 중인 셀의 섬모를 base_rot 둘레로 흔들어 헤엄치는 모습을 낸다.
/// (정지/정착성 개체는 건드리지 않아 트랜스폼 전파 비용을 아낀다)
fn animate_cilia(
    time: Res<Time>,
    cells: Query<&Cell>,
    mut cilia: Query<(&ChildOf, &Cilium, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    for (parent, cilium, mut transform) in cilia.iter_mut() {
        let effort = cells
            .get(parent.parent())
            .map(|c| c.exertion)
            .unwrap_or(0.0);
        if effort < 0.05 {
            continue; // 멈춰 있으면 섬모도 멈춤
        }
        let amp = 0.25 + 0.4 * effort.min(1.0);
        let beat = (t * 9.0 + cilium.phase).sin() * amp;
        transform.rotation = cilium.base_rot * Quat::from_rotation_x(beat);
    }
}

/// 몸체(타원체) 메시 자식의 표식. 부모는 균일 스케일이고 이 자식만 비균일 체형 스케일을
/// 가진다 → 부속기관(다른 자식)은 안 늘어난다. appendage LOD despawn 시 이건 건드리지 않는다.
#[derive(Component)]
struct BodyMesh;

/// 부속기관 자식 엔티티가 현재 스폰돼 있는 셀의 표식.
#[derive(Component)]
struct HasAppendages;

/// 스폰↔디스폰 히스테리시스 폭(경계에서 매 프레임 churn 방지): 들어오면 LOD_DIST, 나가면 +이 값.
const APPENDAGE_LOD_HYSTERESIS: f32 = 30.0;

/// 부속기관 엔티티 LOD: 카메라에서 가까운 셀에만 부속(이빨·섬모·입) 자식 엔티티를 둔다.
/// 멀어지면 통째로 despawn → 원거리 군집에서 수만 자식 엔티티의 트랜스폼 전파·animate·가시성
/// 비용을 제거한다(렌더만 컬링하던 LOD 를 엔티티 수준으로 확장). 히스테리시스로 churn 방지.
#[allow(clippy::type_complexity)]
fn appendage_lod(
    mut commands: Commands,
    assets: Res<CellAssets>,
    camera: Single<&GlobalTransform, With<crate::camera::MainCamera>>,
    cells: Query<
        (
            Entity,
            &Transform,
            &Dna,
            Option<&Children>,
            Has<HasAppendages>,
        ),
        With<Cell>,
    >,
    body_meshes: Query<(), With<BodyMesh>>,
) {
    let cam = camera.translation();
    let spawn_d2 = APPENDAGE_LOD_DIST * APPENDAGE_LOD_DIST;
    let despawn_d2 = (APPENDAGE_LOD_DIST + APPENDAGE_LOD_HYSTERESIS).powi(2);
    for (entity, transform, dna, children, has) in &cells {
        let d2 = transform.translation.distance_squared(cam);
        if !has && d2 <= spawn_d2 {
            let cilia: Vec<(Vec3, Vec3, Vec3, f32)> = dna
                .cilia
                .iter()
                .map(|c| (c.pos, c.fwd, c.trans, c.power))
                .collect();
            let axes = dna.body_axes_unit();
            let teeth = dna.teeth;
            let mouth = dna.mouth.as_ref().map(|m| (m.pos, m.size));
            commands
                .entity(entity)
                .insert(HasAppendages)
                .with_children(|p| {
                    spawn_appendages(
                        p,
                        &assets,
                        axes,
                        teeth,
                        mouth,
                        &cilia,
                        RenderLayers::layer(0),
                    );
                });
        } else if has && d2 > despawn_d2 {
            if let Some(children) = children {
                for &child in children {
                    if body_meshes.contains(child) {
                        continue; // 몸체 메시는 유지하고 부속기관만 제거
                    }
                    commands.entity(child).try_despawn();
                }
            }
            commands.entity(entity).remove::<HasAppendages>();
        }
    }
}

pub struct CellPlugin;

impl Plugin for CellPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (init_assets, spawn_initial_population).chain())
            .add_systems(
                SimStep,
                (metabolism, hebbian_learning).chain().in_set(SimSet::Life),
            )
            // 부속 LOD·애니메이션은 sim(drive_sim) 이후에 돌도록 SimSet::Ui 에 둔다 — 그래야
            // appendage_lod 의 with_children 이 '이번 틱을 살아남은 셀'에만 붙어 고아가 안 생긴다.
            .add_systems(Update, (animate_cilia, appendage_lod).in_set(SimSet::Ui));
    }
}
