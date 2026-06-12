//! 감각: 시각(빛 필요, 장거리) / 후각(어둠 OK, 중거리) / 촉각(근거리)으로
//! 주변 개체를 인지하고, 내부 상태와 합쳐 신경망 입력을 만든 뒤 사고한다.

use bevy::prelude::*;

use crate::brain::{
    Brain, CORE_INPUTS, IN_ANGVEL, IN_DEPTH, IN_ENERGY, IN_GROWTH, IN_HEADING, IN_LIGHT,
    IN_SMELL_PREY, IN_SMELL_THREAT, IN_SPEED, IN_TEMP, IN_TOUCH,
};
use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::physics::{AngularVelocity, Velocity};
use crate::spatial::SpatialGrid;

/// 상호작용 판정에 필요한 다른 셀의 요약 정보
#[derive(Clone, Copy)]
pub struct Snapshot {
    pub entity: Entity,
    pub pos: Vec3,
    pub radius: f32,
    pub attack: f32,
    pub teeth: f32,
    pub sucker: f32,
    /// 이 셀이 지금 공격할 의지가 있는지 (신경망 결정)
    pub attack_intent: bool,
}

impl Snapshot {
    pub fn capture(entity: Entity, transform: &Transform, dna: &Dna, cell: &Cell) -> Self {
        let radius = cell.radius(dna);
        Self {
            entity,
            pos: transform.translation,
            radius,
            attack: dna.attack(radius),
            teeth: dna.teeth,
            sucker: dna.sucker,
            attack_intent: cell.attack_intent,
        }
    }

    /// 포식 가능 판정: 이빨이 있고, 공격력에서 확실히 우위이며, 삼킬 수 있는 크기
    pub fn can_eat(&self, prey: &Snapshot) -> bool {
        self.teeth >= 0.15
            && self.attack > prey.attack * 1.4 + 0.05
            && self.radius * 1.5 >= prey.radius
    }

    /// 기생 가능 판정: 빨판이 있고, 상대가 자기보다 커야 함
    pub fn can_suck(&self, host: &Snapshot) -> bool {
        self.sucker >= 0.25 && host.radius > self.radius * 1.1
    }
}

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
) {
    // 1차 패스: 살아있는 모든 셀의 스냅샷 + 공간 격자
    let snapshots: Vec<Snapshot> = cells
        .iter()
        .filter(|(_, _, _, _, cell, _, _)| cell.alive)
        .map(|(e, t, dna, _, cell, _, _)| Snapshot::capture(e, t, dna, cell))
        .collect();
    let grid = SpatialGrid::from_positions(SMELL_RANGE.max(16.0), snapshots.iter().map(|s| s.pos));

    // 2차 패스: 각 셀이 주변을 인지하고 사고
    for (entity, transform, dna, mut brain, mut cell, velocity, angvel) in cells.iter_mut() {
        if !cell.alive {
            continue;
        }
        if dna.is_sessile() {
            cell.attack_intent = true;
            cell.reproduce_intent = true;
            continue;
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
        let scan_r = eye_range.iter().cloned().fold(smell_r.max(touch_r), f32::max);

        let mut eye_prey = vec![f32::INFINITY; n_eyes];
        let mut eye_threat = vec![f32::INFINITY; n_eyes];
        let (mut smell_prey, mut smell_threat) = (f32::INFINITY, f32::INFINITY);
        let (mut touch_dist, mut touch_threat) = (f32::INFINITY, false);

        grid.for_each_near(me.pos, scan_r, |idx| {
            let other = &snapshots[idx];
            if other.entity == entity {
                return;
            }
            let offset = other.pos - me.pos;
            let dist = offset.length();
            if dist <= f32::EPSILON || dist > scan_r {
                return;
            }
            let dir = offset / dist;
            let is_prey = me.can_eat(other) || me.can_suck(other);
            let is_threat = other.can_eat(&me);
            if !is_prey && !is_threat {
                return;
            }
            // 시각: 각 눈의 전방 원뿔 안에 있을 때만
            for k in 0..n_eyes {
                if eye_range[k] > 0.0 && dist <= eye_range[k] && dir.dot(eye_dir[k]) >= EYE_CONE_COS {
                    if is_prey && dist < eye_prey[k] {
                        eye_prey[k] = dist;
                    }
                    if is_threat && dist < eye_threat[k] {
                        eye_threat[k] = dist;
                    }
                }
            }
            // 후각(무방향)
            if dist <= smell_r {
                if is_prey && dist < smell_prey {
                    smell_prey = dist;
                }
                if is_threat && dist < smell_threat {
                    smell_threat = dist;
                }
            }
            // 촉각(근거리)
            if dist <= touch_r && dist < touch_dist {
                touch_dist = dist;
                touch_threat = is_threat && !is_prey;
            }
        });

        let mut inputs = vec![0.0f32; CORE_INPUTS + n_eyes];
        inputs[IN_ENERGY] = cell.energy_ratio();
        inputs[IN_GROWTH] = cell.growth;
        inputs[IN_DEPTH] = (-me.pos.y / DEPTH).clamp(0.0, 1.0);
        inputs[IN_LIGHT] = light;
        inputs[IN_TEMP] = temp;
        inputs[IN_SPEED] = (velocity.0.length() / SPEED_REF).clamp(0.0, 1.0);
        // 자기수용 감각: 회전 제어를 학습하도록 현재 각속도·전방 기울기를 되먹인다
        inputs[IN_ANGVEL] = (angvel.0.length() / MAX_ANGVEL).clamp(0.0, 1.0);
        inputs[IN_HEADING] = (rotation * Vec3::Z).y.clamp(-1.0, 1.0);
        inputs[IN_SMELL_PREY] = proximity(smell_prey, smell_r);
        inputs[IN_SMELL_THREAT] = proximity(smell_threat, smell_r);
        let touch_p = proximity(touch_dist, touch_r);
        inputs[IN_TOUCH] = if touch_threat { -touch_p } else { touch_p };
        // 눈: 발현된 눈마다 입력 1개 = 먹이(+) − 천적(−)
        for k in 0..n_eyes {
            inputs[CORE_INPUTS + k] =
                proximity(eye_prey[k], eye_range[k]) - proximity(eye_threat[k], eye_range[k]);
        }

        brain.think(&dna.brain, inputs);
        cell.attack_intent = brain.wants_attack();
        cell.reproduce_intent = brain.wants_reproduce();
    }
}

pub struct SensesPlugin;

impl Plugin for SensesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sense_and_think.in_set(SimSet::Sense));
    }
}
