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

/// 섬모 하나: 몸-국소 **부착 위치 pos**(표면 어디에 붙는지)와 **두 추진 모드** —
/// `fwd`(전방추진)·`trans`(횡추진). 각 모드는 뇌 출력 1개로 따로 구동된다.
/// 힘 = power×(전방활성×fwd + 횡활성×trans), 토크 = pos × 힘.
#[derive(Clone)]
pub struct Cilium {
    pub pos: Vec3,
    pub fwd: Vec3,
    pub trans: Vec3,
    pub power: f32,
}

/// 입: 몸-국소 **부착 방향 pos**(표면 어디에 입이 있는지)와 **크기 size**.
/// 먹이는 이 입 지점에 닿아야 섭취되고, size 가 삼킬 수 있는 먹이의 최대 크기를 정한다.
#[derive(Clone)]
pub struct Mouth {
    pub pos: Vec3,
    pub size: f32,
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
    /// 유영 근력 — 모든 섬모 힘에 곱해지는 전역 효율
    pub speed: f32,
    /// 체밀도 (0=물보다 가벼워 떠오름, 1=무거워 가라앉음)
    pub density: f32,
    /// 체형: 납작함 (0=구형 → 1=원반/동전형). Y축을 누르고 X·Z를 넓혀 표면적↑(광합성 유리).
    pub flatness: f32,
    /// 체형: 길쭉함 (0=구형 → 1=막대/캡슐형). Z축을 늘인 축대칭 유선형.
    pub elongation: f32,
    /// 광합성 능력 — 생산자 형질 (빛이 있어야 작동)
    pub photosynthesis: f32,
    /// 이빨 — 깨무는 힘(강도 이하의 몸·무기물을 부순다)
    pub teeth: f32,
    /// 몸 강도(armor) — 클수록 포식에 잘 안 부서진다. **눈에는 파란색(B)으로 보인다**.
    pub hardness: f32,
    /// 입(선택) — 부착 위치·크기. 없으면 못 먹는다(순수 광합성자). 먹이는 입에 닿고 크기 이하만 삼킴.
    pub mouth: Option<Mouth>,
    /// 후각 (무방향 전방위)
    pub smell: f32,
    /// 촉각 (근거리)
    pub touch: f32,
    /// 선호 수온 (0=한대, 1=열대)
    pub preferred_temp: f32,
    /// 생애 학습률 — 출력 시냅스 가소성의 세기. 높으면 빨리 배우지만 대사 비용↑.
    /// 학습 능력 자체가 진화한다(학습형 vs 본능형).
    pub learn_rate: f32,
    /// 눈 목록 — 개수·방향이 자유롭게 진화한다. len() = 시각 입력 뉴런 수.
    pub eyes: Vec<Eye>,
    /// 섬모 목록 — 부착 방향·파워가 진화한다. 추진은 이들의 합력.
    pub cilia: Vec<Cilium>,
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
        let n_cilia = rng.random_range(0..=INITIAL_MAX_CILIA);
        let cilia: Vec<Cilium> = (0..n_cilia)
            .map(|_| Cilium {
                pos: random_unit(rng),
                fwd: random_unit(rng),
                trans: random_unit(rng),
                power: rng.random(),
            })
            .collect();
        Self {
            size: rng.random(),
            speed: rng.random(),
            density: rng.random(),
            flatness: rng.random(),
            elongation: rng.random(),
            cilia,
            photosynthesis: if PHOTOSYNTHESIS_ENABLED { rng.random() } else { 0.0 },
            teeth: rng.random(),
            hardness: rng.random(),
            mouth: (rng.random::<f32>() < INITIAL_MOUTH_CHANCE)
                .then(|| Mouth { pos: random_unit(rng), size: rng.random() }),
            smell: rng.random(),
            touch: rng.random(),
            preferred_temp: rng.random(),
            learn_rate: rng.random(),
            eyes,
            brain: BrainGenome::random(n_eyes, n_cilia, rng),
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
            &mut child.density,
            &mut child.flatness,
            &mut child.elongation,
            &mut child.photosynthesis,
            &mut child.teeth,
            &mut child.hardness,
            &mut child.smell,
            &mut child.touch,
            &mut child.preferred_temp,
            &mut child.learn_rate,
        ] {
            mut_gene(gene);
        }

        // 입(선택): 있으면 위치·크기 변이, 그리고 생기거나 사라질 확률(눈·섬모처럼 가변)
        if let Some(m) = &mut child.mouth {
            if rng.random::<f32>() < MUTATION_CHANCE {
                m.pos = (m.pos + random_unit(rng) * EYE_DIR_SIGMA).normalize_or(Vec3::Z);
            }
            if rng.random::<f32>() < MUTATION_CHANCE {
                m.size =
                    (m.size + rng.random_range(-MUTATION_SIGMA..MUTATION_SIGMA)).clamp(0.0, 1.0);
            }
        }
        if child.mouth.is_none() && rng.random::<f32>() < MOUTH_ADD_CHANCE {
            child.mouth = Some(Mouth { pos: random_unit(rng), size: rng.random() });
        } else if child.mouth.is_some() && rng.random::<f32>() < MOUTH_REMOVE_CHANCE {
            child.mouth = None;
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
        // 섬모 부착위치·두 추진방향·파워 변이
        for c in child.cilia.iter_mut() {
            if rng.random::<f32>() < MUTATION_CHANCE {
                c.pos = (c.pos + random_unit(rng) * CILIA_DIR_SIGMA).normalize_or(Vec3::Z);
            }
            if rng.random::<f32>() < MUTATION_CHANCE {
                c.fwd = (c.fwd + random_unit(rng) * CILIA_DIR_SIGMA).normalize_or(Vec3::Z);
            }
            if rng.random::<f32>() < MUTATION_CHANCE {
                c.trans = (c.trans + random_unit(rng) * CILIA_DIR_SIGMA).normalize_or(Vec3::X);
            }
            if rng.random::<f32>() < MUTATION_CHANCE {
                c.power = (c.power + rng.random_range(-MUTATION_SIGMA..MUTATION_SIGMA)).clamp(0.05, 1.0);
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
        // 섬모 추가/삭제 + 신경망 W2 출력 블록 수술 (섬모마다 뇌 출력 1개)
        if child.cilia.len() < MAX_CILIA && rng.random::<f32>() < CILIA_ADD_CHANCE {
            let old = child.cilia.len();
            child.brain.add_cilium_output(old, rng);
            child.cilia.push(Cilium {
                pos: random_unit(rng),
                fwd: random_unit(rng),
                trans: random_unit(rng),
                power: rng.random(),
            });
        } else if !child.cilia.is_empty() && rng.random::<f32>() < CILIA_REMOVE_CHANCE {
            let k = rng.random_range(0..child.cilia.len());
            child.brain.remove_cilium_output(k);
            child.cilia.remove(k);
        }

        // 신경망 가중치 변이
        child.brain.mutate(MUTATION_CHANCE * 0.5, BRAIN_MUTATION_SIGMA, rng);
        if !PHOTOSYNTHESIS_ENABLED {
            child.photosynthesis = 0.0; // 광합성 OFF — 유전자 0 고정(돌연변이 무효화)
        }
        child
    }

    pub fn eye_count(&self) -> usize {
        self.eyes.len()
    }

    /// 발현된 눈들의 시력 합 (유지비·통계용)
    pub fn vision_acuity(&self) -> f32 {
        self.eyes.iter().map(|e| e.acuity).sum()
    }

    pub fn cilia_count(&self) -> usize {
        self.cilia.len()
    }

    /// 모든 섬모의 파워 합 (유지비·정착성 판정·통계용)
    pub fn cilia_power(&self) -> f32 {
        self.cilia.iter().map(|c| c.power).sum()
    }

    /// 성체 반지름 (월드 단위)
    pub fn adult_radius(&self) -> f32 {
        BODY_RADIUS_BASE + BODY_RADIUS_PER_SIZE * self.size
    }

    /// 체형 축 배율 (부피 보존, 세 축의 곱 = 1). 구형이 (1,1,1).
    /// flatness가 Y를 누르고 X·Z를 넓혀 원반(동전)을, elongation이 Z를 늘여 막대(캡슐)를 만든다.
    /// 곱을 1로 정규화하므로 부피(∝ radius³)는 형태와 무관하게 보존된다 — 용량·기초대사 불변.
    pub fn body_axes_unit(&self) -> Vec3 {
        let (e, f) = (self.elongation, self.flatness);
        let ax = (1.0 - SHAPE_ELONG_NARROW * e) * (1.0 + SHAPE_FLAT_WIDEN * f);
        let ay = (1.0 - SHAPE_ELONG_NARROW * e) * (1.0 - SHAPE_FLAT_FLATTEN * f);
        let az = (1.0 + SHAPE_ELONG_STRETCH * e) * (1.0 + SHAPE_FLAT_WIDEN * f);
        let g = (ax * ay * az).cbrt().max(1e-4);
        Vec3::new(ax / g, ay / g, az / g)
    }

    /// 광합성 표면적 계수 (구형=1.0, 동전형≈2.0, 캡슐형≈1.4). 부피가 같아도 납작할수록
    /// 빛 받는 표면이 넓다 → 동전형이 최강 생산자. (Thomsen 타원체 표면적 근사 S/4π)
    pub fn photo_surface_factor(&self) -> f32 {
        let a = self.body_axes_unit();
        let p = 1.6075_f32;
        let (ap, bp, cp) = (a.x.powf(p), a.y.powf(p), a.z.powf(p));
        ((ap * bp + ap * cp + bp * cp) / 3.0).powf(1.0 / p)
    }

    /// 에너지 최대 용량
    pub fn energy_capacity(&self) -> f32 {
        ENERGY_CAP_BASE + ENERGY_CAP_PER_SIZE * self.size
    }

    /// 깨무는 힘 — 이 값 이상의 강도를 가진 몸·무기물을 부순다 (큰 입·이빨일수록 강함)
    pub fn bite_force(&self, radius: f32) -> f32 {
        self.teeth * (BITE_SIZE_BASE + radius)
    }

    /// 몸 강도(armor) — 힘과 같은 단위. 이 이상의 힘이라야 부숴 먹힌다.
    pub fn body_hardness(&self, radius: f32) -> f32 {
        self.hardness * (BITE_SIZE_BASE + radius)
    }

    /// 입 크기(없으면 0) — 유지비·렌더용
    pub fn mouth_size(&self) -> f32 {
        self.mouth.as_ref().map_or(0.0, |m| m.size)
    }

    /// 삼킬 수 있는 먹이의 최대 반지름. **입이 없으면 0**(아무것도 못 삼킴 → 못 먹음).
    pub fn max_food_radius(&self) -> f32 {
        match &self.mouth {
            Some(m) => MOUTH_MIN_GAPE + m.size * MOUTH_GAPE_RANGE,
            None => 0.0,
        }
    }

    /// 입의 몸-국소 방향(없으면 전방 Z 기본 — max_food_radius=0 이라 섭취엔 안 쓰임)
    pub fn mouth_dir(&self) -> Vec3 {
        match &self.mouth {
            Some(m) => m.pos.normalize_or(Vec3::Z),
            None => Vec3::Z,
        }
    }

    /// 형질 유지비 (에너지/초). 감각·신경망 모두 비용이 있어 "입력이 많다고 무조건 이득"이 아니다.
    pub fn maintenance(&self) -> f32 {
        // 몸 크기 비용은 대부분 부피 기초대사(BODY_BASAL_COST·r³, metabolism)로 옮겼다.
        // 여기 선형항은 소형 조직 유지의 잔여분만 둔다(이중계상 방지).
        MAINT_BASE + MAINT_SIZE * self.size
            + MAINT_TEETH * self.teeth
            + HARDNESS_COST_COEF * self.hardness // 강도(armor) 조직
            + MOUTH_COST_COEF * self.mouth_size() // 입 조직(없으면 0)
            + MAINT_VISION * self.vision_acuity() // 눈 조직
            + MAINT_SMELL * self.smell
            + MAINT_TOUCH * self.touch
            + MAINT_SPEED * self.speed
            + MAINT_CILIA * self.cilia_power() // 섬모 조직
            + MAINT_PHOTO * self.photosynthesis // 엽록 조직 유지비(공짜가 아니게)
            + NEURAL_COST_PER_WEIGHT * self.brain.weight_count() as f32 // 신경 조직(W1+W2)
            + LEARN_COST_COEF * self.learn_rate // 가소성(학습) 비용
    }

    /// 섬모 파워가 거의 없으면 정착성(식물형)
    pub fn is_sessile(&self) -> bool {
        self.cilia_power() < SESSILE_THRESHOLD
    }

    /// 형질을 RGB 벡터로: R=이빨(공격), G=광합성(먹이), B=강도(방어). **눈이 보는 색이 곧 이 값**이고,
    /// 망은 이 색으로 적/먹이를 스스로 판단한다(prey/threat 라벨 없음).
    pub fn color_rgb(&self) -> Vec3 {
        Vec3::new(
            0.15 + 0.85 * self.teeth,
            0.15 + 0.85 * self.photosynthesis,
            0.20 + 0.80 * self.hardness,
        )
    }

    /// 형질을 색으로 표현 (렌더용)
    pub fn color(&self) -> Color {
        let c = self.color_rgb();
        Color::srgb(c.x, c.y, c.z)
    }

    /// 통계/UI용 생태 역할 분류 (형질에서 파생)
    pub fn role(&self) -> Role {
        if self.teeth > ROLE_PREDATOR_TEETH {
            Role::Predator
        } else if self.photosynthesis > ROLE_PRODUCER_PHOTO {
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
    Drifter,
}
