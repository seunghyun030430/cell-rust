//! 수중 물리: 중력, 부력(체밀도), 항력, 유영 추진, 경계, 셀 간 충돌(겹침 방지).

use bevy::prelude::*;

use crate::brain::Brain;
use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::schedule::{SimSet, SimStep};
use crate::spatial::{living_snapshots, SpatialIndex};

#[derive(Component, Default)]
pub struct Velocity(pub Vec3);

/// 몸의 각속도 (world, rad/s). 섬모 토크의 합으로 누적되어 회전을 만든다.
#[derive(Component, Default)]
pub struct AngularVelocity(pub Vec3);

/// 힘+토크 적용 → 속도/각속도 적분 → 이동·회전 → 경계 → 스케일
fn movement(
    time: Res<Time>,
    mut cells: Query<(
        &mut Transform,
        &mut Velocity,
        &mut AngularVelocity,
        &Dna,
        &Brain,
        &mut Cell,
    )>,
) {
    let dt = time.delta_secs().min(MAX_DT);
    if dt <= 0.0 {
        return;
    }
    for (mut transform, mut velocity, mut angvel, dna, brain, mut cell) in cells.iter_mut() {
        let radius = cell.radius(dna);

        // 중력 vs 부력
        let body_density = BODY_DENSITY_BASE + BODY_DENSITY_RANGE * dna.density;
        let buoyancy_accel = (1.0 - body_density) * GRAVITY * BUOYANCY_SCALE;

        // 섬모 추진: 섬모마다 뇌 출력 2개(전방추진/횡추진)로 fwd·trans 두 방향을 섞어 민다.
        // 힘 = power×(전방활성×fwd + 횡활성×trans), 토크 = pos × 힘.
        // 모든 섬모의 힘 합 = 직선추진, 토크 합 = 회전.
        let mut force = Vec3::ZERO; // 몸-국소
        let mut torque = Vec3::ZERO; // 몸-국소
        let mut exertion = 0.0;
        for (i, c) in dna.cilia.iter().enumerate() {
            let a_fwd = brain.output.get(i * 2).copied().unwrap_or(0.0).max(0.0);
            let a_trans = brain.output.get(i * 2 + 1).copied().unwrap_or(0.0).max(0.0);
            if a_fwd <= 0.0 && a_trans <= 0.0 {
                continue;
            }
            let f = (c.fwd * a_fwd + c.trans * a_trans) * c.power;
            force += f;
            torque += c.pos.cross(f);
            exertion += c.power * (a_fwd + a_trans);
        }
        cell.exertion = exertion;

        // 직선: 몸-국소 합력을 월드로. 근력(speed)=전역 효율, 몸집↑일수록 둔함.
        let swim_accel =
            (transform.rotation * force) * (SWIM_FORCE_BASE + SWIM_FORCE_SPEED * dna.speed)
                * SWIM_THRUST_SCALE
                / (SWIM_SIZE_DAMP + radius);
        let accel = swim_accel + Vec3::Y * buoyancy_accel;
        velocity.0 += accel * dt;

        // 방향성 항력: 진행 방향의 '전방 단면적'이 클수록 더 끈다(넓은 면으로 밀면 느림).
        // 타원체 단면적 ∝ √((ay·az·dx)²+(ax·az·dy)²+(ax·ay·dz)²), 구형이면 1.0.
        // → 캡슐은 장축으로 빠르고, 동전은 넓은 면이 끌려 느리게·천천히 가라앉는 표류자가 된다.
        let speed = velocity.0.length();
        let drag_factor = if speed > 1e-4 {
            let a = dna.body_axes_unit();
            let d = (transform.rotation.conjugate() * (velocity.0 / speed)).abs();
            ((a.y * a.z * d.x).powi(2) + (a.x * a.z * d.y).powi(2) + (a.x * a.y * d.z).powi(2))
                .sqrt()
                .clamp(DRAG_FACTOR_MIN, DRAG_FACTOR_MAX) // 하한: 초유선형 폭주 방지 / 상한: 과감쇠 방지
        } else {
            1.0
        };
        velocity.0 *= (1.0 - DRAG * drag_factor * dt).max(0.0);

        // 회전: 합토크 → 각가속도(관성모멘트 ∝ 크기), 물 항력으로 감쇠, 상한 클램프
        let inertia = (radius * radius * (ROT_INERTIA_SIZE_BASE + dna.size)).max(ROT_INERTIA_MIN);
        let ang_accel =
            (transform.rotation * torque) * (SWIM_FORCE_BASE + SWIM_FORCE_SPEED * dna.speed) / inertia;
        angvel.0 += ang_accel * dt;
        angvel.0 *= (1.0 - ANG_DRAG * dt).max(0.0);
        if angvel.0.length() > MAX_ANGVEL {
            angvel.0 = angvel.0.normalize() * MAX_ANGVEL;
        }

        let mut pos = transform.translation + velocity.0 * dt;

        // 바다 경계
        if pos.x.abs() > HALF_X {
            pos.x = pos.x.clamp(-HALF_X, HALF_X);
            velocity.0.x = 0.0;
        }
        if pos.z.abs() > HALF_Z {
            pos.z = pos.z.clamp(-HALF_Z, HALF_Z);
            velocity.0.z = 0.0;
        }
        if pos.y > -radius {
            pos.y = -radius; // 수면
            velocity.0.y = velocity.0.y.min(0.0);
        }
        if pos.y < -DEPTH + radius {
            pos.y = -DEPTH + radius; // 해저
            velocity.0.y = velocity.0.y.max(0.0);
        }

        transform.translation = pos;
        // 회전 적분: 각속도를 쿼터니언에 누적 (스냅 없음 — 회전은 섬모 토크에서 창발)
        if angvel.0.length() > 1e-5 {
            transform.rotation =
                (Quat::from_scaled_axis(angvel.0 * dt) * transform.rotation).normalize();
        }
        transform.scale = Vec3::splat(radius); // 성장만 (체형 타원체는 몸체 메시 자식이 가짐)
    }
}

/// 셀 간 충돌: 겹치면 서로 밀어내 물리적으로 통과하지 못하게 한다 (공간 격자로 가속).
/// 이동(movement) 직후의 위치로 인덱스를 만들어 같은 프레임 안에서 겹침을 해소한다.
fn collisions(
    mut cells: Query<(Entity, &mut Transform, &Dna, &Cell)>,
    mut index: Local<SpatialIndex>,
) {
    index.rebuild(MAX_BODY_RADIUS * 2.2, living_snapshots(cells.iter()), |s| {
        s.pos
    });
    if index.snapshots().len() < 2 {
        return;
    }
    // 각 셀이 이웃에게서 받는 분리 변위를 스스로 합산해 자기 위치를 민다 — 셀 간 공유 버퍼가
    // 없어 완전 병렬. 쌍을 양쪽에서 한 번씩 보지만 0.5 계수라 합은 기존(쌍 1회·양쪽 적용)과 같다.
    let index = &*index;
    cells
        .par_iter_mut()
        .for_each(|(entity, mut transform, dna, cell)| {
            if !cell.alive {
                return;
            }
            let pos = transform.translation;
            let r = cell.radius(dna);
            let mut push = Vec3::ZERO;
            index.for_each_near(pos, r + MAX_BODY_RADIUS, |other| {
                if other.entity == entity {
                    return;
                }
                let delta = pos - other.pos;
                let dist = delta.length();
                let min = r + other.radius;
                if dist < min && dist > 1e-4 {
                    push += (delta / dist) * ((min - dist) * 0.5 * SEPARATION_STIFFNESS);
                }
            });
            if push != Vec3::ZERO {
                transform.translation += push;
            }
        });
}

pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(SimStep, (movement, collisions).chain().in_set(SimSet::Move));
    }
}
