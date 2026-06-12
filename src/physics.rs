//! 수중 물리: 중력, 부력(체밀도), 항력, 유영 추진, 경계, 셀 간 충돌(겹침 방지).

use bevy::prelude::*;

use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::spatial::SpatialGrid;

#[derive(Component, Default)]
pub struct Velocity(pub Vec3);

/// 힘 적용 → 속도 적분 → 이동 → 경계 클램프 → 진행방향으로 회전 → 스케일 갱신
fn movement(time: Res<Time>, mut cells: Query<(&mut Transform, &mut Velocity, &Dna, &Cell)>) {
    let dt = time.delta_secs().min(MAX_DT);
    if dt <= 0.0 {
        return;
    }
    for (mut transform, mut velocity, dna, cell) in cells.iter_mut() {
        let radius = cell.radius(dna);

        // 중력 vs 부력: 체밀도가 물(1.0)보다 가벼우면 떠오르고 무거우면 가라앉는다.
        // 중립점을 density≈0.35 부근에 두고 배수를 낮춰, 모두 표층으로 쏠리지 않고
        // 가벼운 개체만 뜨고 대부분은 천천히 가라앉아 세로로 퍼지게 한다.
        let body_density = 0.975 + 0.09 * dna.density; // 0.975 ~ 1.065
        let buoyancy_accel = (1.0 - body_density) * GRAVITY * 1.2;

        // 유영 추진: 섬모가 있어야 움직인다(없으면 0=정착성). 근력↑·몸집↓일수록 민첩
        let swim_accel =
            cell.thrust * dna.cilia * (1.5 + 6.0 * dna.speed) / (0.4 + radius);

        let accel = swim_accel + Vec3::Y * buoyancy_accel;
        velocity.0 += accel * dt;
        velocity.0 *= (1.0 - DRAG * dt).max(0.0); // 물 항력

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
        // 진행 방향으로 몸을 돌린다 → 앞쪽(+Z)에 붙은 이빨이 정면을 향한다
        if velocity.0.length_squared() > 0.04 {
            transform.rotation = Quat::from_rotation_arc(Vec3::Z, velocity.0.normalize());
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
