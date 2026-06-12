//! 수중 물리: 중력, 부력(체밀도), 항력, 유영 추진, 경계, 셀 간 충돌(겹침 방지).

use bevy::prelude::*;

use crate::brain::Brain;
use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::spatial::SpatialGrid;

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
        let body_density = 0.975 + 0.09 * dna.density;
        let buoyancy_accel = (1.0 - body_density) * GRAVITY * 1.2;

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
            (transform.rotation * force) * (1.5 + 6.0 * dna.speed) / (0.4 + radius);
        let accel = swim_accel + Vec3::Y * buoyancy_accel;
        velocity.0 += accel * dt;
        velocity.0 *= (1.0 - DRAG * dt).max(0.0);

        // 회전: 합토크 → 각가속도(관성모멘트 ∝ 크기), 물 항력으로 감쇠, 상한 클램프
        let inertia = (radius * radius * (0.6 + dna.size)).max(0.05);
        let ang_accel = (transform.rotation * torque) * (1.5 + 6.0 * dna.speed) / inertia;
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
        transform.scale = Vec3::splat(radius); // 성장 반영
    }
}

/// 셀 간 충돌: 겹치면 서로 밀어내 물리적으로 통과하지 못하게 한다 (공간 격자로 가속)
fn collisions(mut cells: Query<(Entity, &mut Transform, &Dna, &Cell)>) {
    // 살아있는 셀의 (엔티티, 위치, 반지름) 스냅샷
    let snaps: Vec<(Entity, Vec3, f32)> = cells
        .iter()
        .filter(|(_, _, _, c)| c.alive)
        .map(|(e, t, dna, c)| (e, t.translation, c.radius(dna)))
        .collect();
    if snaps.len() < 2 {
        return;
    }

    let max_radius = 1.6; // adult_radius 최대값
    let grid = SpatialGrid::from_positions(max_radius * 2.2, snaps.iter().map(|s| s.1));

    let mut disp = vec![Vec3::ZERO; snaps.len()];
    for i in 0..snaps.len() {
        let (_, pi, ri) = snaps[i];
        grid.for_each_near(pi, ri + max_radius, |j| {
            if j <= i {
                return;
            }
            let (_, pj, rj) = snaps[j];
            let delta = pi - pj;
            let dist = delta.length();
            let min = ri + rj;
            if dist < min && dist > 1e-4 {
                let push = (min - dist) * 0.5 * SEPARATION_STIFFNESS;
                let n = delta / dist;
                disp[i] += n * push;
                disp[j] -= n * push;
            }
        });
    }

    for (idx, &(e, _, _)) in snaps.iter().enumerate() {
        if disp[idx] != Vec3::ZERO {
            if let Ok((_, mut t, _, _)) = cells.get_mut(e) {
                t.translation += disp[idx];
            }
        }
    }
}

pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (movement, collisions).chain().in_set(SimSet::Move));
    }
}
