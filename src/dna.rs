//! DNA: 셀의 모든 형질을 유전자로 표현한다. 번식 시 `mutate()`로 복제되며 진화한다.
//! 눈은 **임의 방향·임의 개수**(Vec<Eye>)이고, 돌연변이로 추가/삭제될 때 신경망 W1의
//! 입력 컬럼도 함께 삽입/삭제된다(가변 토폴로지).

use bevy::prelude::*;
use rand::Rng;

use crate::brain::{BrainGenome, MAX_EYES};
use crate::config::*;

/// 눈 하나: 몸-국소 방향(전방 원뿔의 중심)과 시력(사거리)
#[derive(Clone)]
pub struct Eye {
    pub dir: Vec3,
    pub acuity: f32,
}

fn random_unit(rng: &mut impl Rng) -> Vec3 {
    let v = Vec3::new(
        rng.random_range(-1.0..1.0),
        rng.random_range(-1.0..1.0),
        rng.random_range(-1.0..1.0),
    );
    v.normalize_or(Vec3::Z)
}

/// 셀 하나의 유전체. 형질 유전자 + 눈 목록 + 신경망 가중치.
#[derive(Component, Clone)]
pub struct Dna {
    /// 성체 크기 (에너지 용량↑, 기동성↓)
    pub size: f32,
    /// 유영 근력 (추진력↑, 유지비↑)
    pub speed: f32,
    /// 섬모 — 추진 기관. 0이면 정착성(식물처럼 못 움직이고 신경망도 작동 안 함)
    pub cilia: f32,
    /// 체밀도 (0=물보다 가벼워 떠오름, 1=무거워 가라앉음)
    pub density: f32,
    /// 광합성 능력 — 생산자 형질 (빛이 있어야 작동)
    pub photosynthesis: f32,
    /// 이빨 — 포식 형질
    pub teeth: f32,
    /// 빨판 — 기생 형질
    pub sucker: f32,
    /// 후각 (무방향 전방위)
    pub smell: f32,
    /// 촉각 (근거리)
    pub touch: f32,
    /// 선호 수온 (0=한대, 1=열대)
    pub preferred_temp: f32,
    /// 눈 목록 — 개수·방향이 자유롭게 진화한다. len() = 시각 입력 뉴런 수.
    pub eyes: Vec<Eye>,
    /// 신경망 가중치 (눈 수에 맞춰 W1 폭이 결정됨)
    pub brain: BrainGenome,
}

impl Dna {
    /// 완전 무작위 유전체
    pub fn random(rng: &mut impl Rng) -> Self {
        let n_eyes = rng.random_range(0..=INITIAL_MAX_EYES);
        let eyes = (0..n_eyes)
            .map(|_| Eye { dir: random_unit(rng), acuity: rng.random() })
            .collect();
        Self {
            size: rng.random(),
            speed: rng.random(),
            cilia: rng.random(),
            density: rng.random(),
            photosynthesis: rng.random(),
            teeth: rng.random(),
            sucker: rng.random(),
            smell: rng.random(),
            touch: rng.random(),
            preferred_temp: rng.random(),
            eyes,
            brain: BrainGenome::random(n_eyes, rng),
        }
    }

    /// 돌연변이된 복제본 — 진화의 핵심
    pub fn mutate(&self, rng: &mut impl Rng) -> Self {
        let mut child = self.clone();

        // 스칼라 형질
        let mut mut_gene = |gene: &mut f32| {
            if rng.random::<f32>() < MUTATION_CHANCE {
                *gene = (*gene + rng.random_range(-MUTATION_SIGMA..MUTATION_SIGMA)).clamp(0.0, 1.0);
            }
        };
        for gene in [
            &mut child.size,
            &mut child.speed,
            &mut child.cilia,
            &mut child.density,
            &mut child.photosynthesis,
            &mut child.teeth,
            &mut child.sucker,
            &mut child.smell,
            &mut child.touch,
            &mut child.preferred_temp,
        ] {
            mut_gene(gene);
        }

        // 눈 방향·시력 변이
        for eye in child.eyes.iter_mut() {
            if rng.random::<f32>() < MUTATION_CHANCE {
                eye.dir = (eye.dir + random_unit(rng) * EYE_DIR_SIGMA).normalize_or(Vec3::Z);
            }
            if rng.random::<f32>() < MUTATION_CHANCE {
                eye.acuity = (eye.acuity + rng.random_range(-MUTATION_SIGMA..MUTATION_SIGMA)).clamp(0.05, 1.0);
            }
        }

        // 눈 추가/삭제 + 신경망 W1 컬럼 수술
        if child.eyes.len() < MAX_EYES && rng.random::<f32>() < EYE_ADD_CHANCE {
            let old = child.eyes.len();
            child.brain.add_eye(old, rng);
            child.eyes.push(Eye { dir: random_unit(rng), acuity: rng.random() });
        } else if !child.eyes.is_empty() && rng.random::<f32>() < EYE_REMOVE_CHANCE {
            let old = child.eyes.len();
            let k = rng.random_range(0..old);
            child.brain.remove_eye(old, k);
            child.eyes.remove(k);
        }

        // 신경망 가중치 변이
        child.brain.mutate(MUTATION_CHANCE * 0.5, BRAIN_MUTATION_SIGMA, rng);
        child
    }

    pub fn eye_count(&self) -> usize {
        self.eyes.len()
    }

    /// 발현된 눈들의 시력 합 (유지비·통계용)
    pub fn vision_acuity(&self) -> f32 {
        self.eyes.iter().map(|e| e.acuity).sum()
    }

    /// 성체 반지름 (월드 단위)
    pub fn adult_radius(&self) -> f32 {
        0.4 + 1.2 * self.size
    }

    /// 에너지 최대 용량
    pub fn energy_capacity(&self) -> f32 {
        40.0 + 160.0 * self.size
    }

    /// 공격력: 이빨 × 현재 몸 크기
    pub fn attack(&self, radius: f32) -> f32 {
        self.teeth * radius
    }

    /// 형질 유지비 (에너지/초). 감각·신경망 모두 비용이 있어 "입력이 많다고 무조건 이득"이 아니다.
    pub fn maintenance(&self) -> f32 {
        0.2 + 0.4 * self.size
            + 0.6 * self.teeth
            + 0.4 * self.sucker
            + 0.22 * self.vision_acuity()      // 눈 조직
            + 0.2 * self.smell
            + 0.1 * self.touch
            + 0.3 * self.speed
            + 0.3 * self.cilia
            + 0.08 * self.photosynthesis
            + NEURAL_COST_PER_WEIGHT * self.brain.w1_weight_count() as f32 // 신경 조직
    }

    /// 섬모가 거의 없으면 정착성(식물형)
    pub fn is_sessile(&self) -> bool {
        self.cilia < SESSILE_THRESHOLD
    }

    /// 형질을 색으로 표현: R=이빨, G=광합성, B=빨판
    pub fn color(&self) -> Color {
        Color::srgb(
            0.15 + 0.85 * self.teeth,
            0.15 + 0.85 * self.photosynthesis,
            0.20 + 0.80 * self.sucker,
        )
    }

    /// 통계/UI용 생태 역할 분류 (형질에서 파생)
    pub fn role(&self) -> Role {
        if self.teeth > 0.3 {
            Role::Predator
        } else if self.sucker > 0.3 {
            Role::Parasite
        } else if self.photosynthesis > 0.35 {
            Role::Producer
        } else {
            Role::Drifter
        }
    }
}

/// 형질에서 파생되는 생태 분류
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Producer,
    Predator,
    Parasite,
    Drifter,
}
