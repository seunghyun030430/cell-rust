use bevy::prelude::*;

use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::environment::light_at;
use crate::spatial::Snapshot;

use super::Selection;

/// 디버그: 선택한 셀의 **눈**(전방 원뿔, 발현된 것만)과 후각(전방위 링)을 그리고,
/// 실제로 감지하는 대상에 선을 긋는다(초록=먹이, 빨강=천적).
pub(super) fn draw_vision_debug(
    selection: Res<Selection>,
    cells: Query<(Entity, &Transform, &Dna, &Cell)>,
    mut gizmos: Gizmos,
) {
    let Some(sel) = selection.0 else { return };
    let Ok((_, sel_t, sel_dna, sel_cell)) = cells.get(sel) else {
        return;
    };
    let me = Snapshot::capture(sel, sel_t, sel_dna, sel_cell);
    let light = light_at(me.pos.y);
    let rotation = sel_t.rotation;
    let smell_r = sel_dna.smell * SMELL_RANGE;

    // 후각: 무방향 링(수평면 원)으로 표시
    if smell_r > 0.3 {
        gizmos.circle(
            Isometry3d::new(me.pos, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            smell_r,
            Color::srgba(0.85, 0.4, 0.95, 0.35),
        );
    }

    // 눈: 임의 방향 눈마다 전방 원뿔을 그린다 (중심선 + 테두리 광선 + 끝 원)
    let half_angle = EYE_CONE_COS.acos();
    let mut max_eye_r = 0.0f32;
    let eye_world: Vec<(Vec3, f32)> = sel_dna
        .eyes
        .iter()
        .map(|eye| {
            (
                (rotation * eye.dir).normalize_or(Vec3::Z),
                eye.acuity * VISION_RANGE * light,
            )
        })
        .collect();
    for &(dir, range) in &eye_world {
        if range < 0.5 {
            continue; // 빛이 없으면 못 본다
        }
        max_eye_r = max_eye_r.max(range);
        let tip = me.pos + dir * range;
        let eye_col = Color::srgba(0.3, 0.8, 1.0, 0.6);
        gizmos.line(me.pos, tip, eye_col); // 중심선(시선)
        let basis = if dir.abs_diff_eq(Vec3::Y, 0.01) {
            Vec3::X
        } else {
            Vec3::Y
        };
        let u = dir.cross(basis).normalize();
        let v = dir.cross(u);
        let spread = half_angle.tan() * range;
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2;
            let rim = tip + (u * a.cos() + v * a.sin()) * spread;
            gizmos.line(me.pos, rim, Color::srgba(0.3, 0.8, 1.0, 0.25));
        }
        gizmos.circle(
            Isometry3d::new(tip, Quat::from_rotation_arc(Vec3::Z, dir)),
            spread,
            eye_col,
        );
    }

    // 실제 감지 대상에 선을 긋는다 (눈 원뿔 또는 후각 범위 안)
    let scan = max_eye_r.max(smell_r);
    for (e, t, dna, cell) in cells.iter() {
        if e == sel || !cell.alive {
            continue;
        }
        let other = Snapshot::capture(e, t, dna, cell);
        let offset = other.pos - me.pos;
        let dist = offset.length();
        if dist <= f32::EPSILON || dist > scan {
            continue;
        }
        let dir = offset / dist;
        let seen = eye_world
            .iter()
            .any(|&(edir, range)| dist <= range && dir.dot(edir) >= EYE_CONE_COS);
        let smelled = dist <= smell_r;
        if !seen && !smelled {
            continue;
        }
        let color = if me.can_eat(&other) {
            Color::srgba(0.3, 1.0, 0.4, if seen { 0.8 } else { 0.3 }) // 먹이=초록
        } else if other.can_eat(&me) {
            Color::srgba(1.0, 0.3, 0.3, if seen { 0.8 } else { 0.3 }) // 천적=빨강
        } else {
            continue;
        };
        gizmos.line(me.pos, other.pos, color);
    }
}
