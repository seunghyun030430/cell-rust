//! 감각: 시각(빛 필요, 장거리) / 후각(어둠 OK, 중거리) / 촉각(근거리)으로
//! 주변 개체를 인지하고, 내부 상태와 합쳐 신경망 입력을 만든 뒤 사고한다.

use bevy::prelude::*;

use crate::brain::{
    input_count, Brain, CORE_INPUTS, EYE_CHANNELS, IN_ANGVEL, IN_DEPTH, IN_ENERGY, IN_GROWTH,
    IN_HEADING, IN_LIGHT, IN_SMELL, IN_SPEED, IN_TEMP, IN_TOUCH,
};
use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::environment::{light_at, temperature_at};
use crate::physics::{AngularVelocity, Velocity};
use crate::schedule::{SimSet, SimStep};
use crate::spatial::{living_snapshots, Snapshot, SpatialIndex};

/// 거리→근접도 (0~1, 가까울수록 1). 사거리 밖이면 0.
fn proximity(dist: f32, range: f32) -> f32 {
    if dist.is_finite() && range > 0.0 {
        (1.0 - dist / range).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// 감각 수집 → 신경망 사고 → 추진 벡터 결정.
/// 시각은 **임의 방향·개수의 전방 원뿔형 눈**(빛 의존)이고, 후각은 무방향, 촉각은 근거리.
/// 코어 입력엔 에너지(배고픔 대체)와 이동속도(자기감각)도 들어간다.
fn sense_and_think(
    mut cells: Query<(
        Entity,
        &Transform,
        &Dna,
        &mut Brain,
        &mut Cell,
        &Velocity,
        &AngularVelocity,
    )>,
    mut index: Local<SpatialIndex>,
) {
    // 1차 패스: 살아있는 모든 셀의 스냅샷 + 공간 격자(몸 중심 기준). Local 버퍼 재사용.
    index.rebuild(
        SMELL_RANGE.max(16.0),
        living_snapshots(
            cells
                .iter()
                .map(|(e, t, dna, _, cell, _, _)| (e, t, dna, cell)),
        ),
        |s| s.pos,
    );

    // 2차 패스: 각 셀이 주변을 인지하고 사고 — 셀마다 독립적이라(자기 Brain/Cell 만 쓰고
    // index 는 읽기 전용 공유) 전 코어로 병렬화한다. par_iter 가 엔티티를 배치로 나눠 동시 처리.
    let index = &*index;
    cells.par_iter_mut().for_each(
        |(entity, transform, dna, mut brain, mut cell, velocity, angvel)| {
            if !cell.alive {
                return;
            }
            if dna.is_sessile() {
                cell.attack_intent = true;
                cell.reproduce_intent = true;
                return;
            }
            let me = Snapshot::capture(entity, transform, dna, &cell);
            let light = light_at(me.pos.y);
            let temp = temperature_at(me.pos.y);
            let rotation = transform.rotation;
            let n_eyes = dna.eyes.len();

            // 눈별 사거리(빛 의존) / 월드 방향
            let mut eye_range = vec![0.0f32; n_eyes];
            let mut eye_dir = vec![Vec3::ZERO; n_eyes];
            for (k, eye) in dna.eyes.iter().enumerate() {
                eye_range[k] = eye.acuity * VISION_RANGE * light;
                eye_dir[k] = (rotation * eye.dir).normalize_or_zero();
            }
            let smell_r = dna.smell * SMELL_RANGE;
            let touch_r = dna.touch * TOUCH_RANGE + me.radius * 2.0;
            let scan_r = eye_range
                .iter()
                .cloned()
                .fold(smell_r.max(touch_r), f32::max);

            // 눈마다 '가장 가까운 셀'의 색·거리. 후각/촉각은 라벨 없는 근접/접촉(적·먹이 판단 안 함).
            let mut eye_color = vec![Vec3::ZERO; n_eyes];
            let mut eye_dist = vec![f32::INFINITY; n_eyes];
            let mut smell_dist = f32::INFINITY;
            let mut touch_dist = f32::INFINITY;

            // 지각 한계: 가까운 이웃 최대 SENSE_MAX_NEIGHBORS 개만 본다 — 고밀도에서 감각이
            // O(밀도)로 폭증하는 걸 막아 개체수가 늘어도 프레임이 버틴다(가장 가까운 대상은 거의 포함).
            index.for_each_near_capped(me.pos, scan_r, SENSE_MAX_NEIGHBORS, |other| {
                if other.entity == entity {
                    return;
                }
                let offset = other.pos - me.pos;
                let dist = offset.length();
                if dist <= f32::EPSILON || dist > scan_r {
                    return;
                }
                let dir = offset / dist;
                // 시각: 눈 원뿔 안에서 가장 가까운 셀의 '색'을 본다(적/먹이 판단은 망이 학습)
                for k in 0..n_eyes {
                    if eye_range[k] > 0.0
                        && dist <= eye_range[k]
                        && dist < eye_dist[k]
                        && dir.dot(eye_dir[k]) >= EYE_CONE_COS
                    {
                        eye_dist[k] = dist;
                        eye_color[k] = other.color;
                    }
                }
                // 후각(무방향): 가장 가까운 셀까지 거리
                if dist <= smell_r && dist < smell_dist {
                    smell_dist = dist;
                }
                // 촉각(근거리)
                if dist <= touch_r && dist < touch_dist {
                    touch_dist = dist;
                }
            });

            let mut inputs = vec![0.0f32; input_count(n_eyes)];
            inputs[IN_ENERGY] = cell.energy_ratio();
            inputs[IN_GROWTH] = cell.growth;
            inputs[IN_DEPTH] = (-me.pos.y / DEPTH).clamp(0.0, 1.0);
            inputs[IN_LIGHT] = light;
            inputs[IN_TEMP] = temp;
            inputs[IN_SPEED] = (velocity.0.length() / SPEED_REF).clamp(0.0, 1.0);
            // 자기수용 감각: 회전 제어를 학습하도록 현재 각속도·전방 기울기를 되먹인다
            inputs[IN_ANGVEL] = (angvel.0.length() / MAX_ANGVEL).clamp(0.0, 1.0);
            inputs[IN_HEADING] = (rotation * Vec3::Z).y.clamp(-1.0, 1.0);
            inputs[IN_SMELL] = proximity(smell_dist, smell_r);
            inputs[IN_TOUCH] = proximity(touch_dist, touch_r);
            // 눈: 발현된 눈마다 RGB 3채널 = 가장 가까운 셀의 색 × 근접도. 망이 색→적/먹이를 학습.
            for k in 0..n_eyes {
                let p = proximity(eye_dist[k], eye_range[k]);
                let base = CORE_INPUTS + EYE_CHANNELS * k;
                inputs[base] = eye_color[k].x * p;
                inputs[base + 1] = eye_color[k].y * p;
                inputs[base + 2] = eye_color[k].z * p;
            }

            brain.think(&dna.brain, inputs);
            cell.attack_intent = brain.wants_attack();
            cell.reproduce_intent = brain.wants_reproduce();
        },
    );
}

pub struct SensesPlugin;

impl Plugin for SensesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(SimStep, sense_and_think.in_set(SimSet::Sense));
    }
}
