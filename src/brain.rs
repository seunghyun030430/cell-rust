//! 가변 토폴로지 재귀 신경망 (Elman RNN).
//! 입력 = 고정 코어(CORE_INPUTS) + **가변 개수의 눈**(개체마다 다름) + 직전 은닉(맥락 8).
//! 눈이 돌연변이로 추가/삭제되면 W1 입력 컬럼을 삽입/삭제하는 "가중치 행렬 수술"을 한다.
//!
//! 코어 입력 9: [에너지, 성장, 깊이, 빛, 온도, 이동속도, 후각:먹이, 후각:천적, 촉각]
//! 눈 입력 n개: 각 눈의 전방 원뿔 안 먹이(+)−천적(−)
//! 출력 5: [유영 x, y, z, 공격 의지, 번식 의지]

use bevy::prelude::*;
use rand::Rng;

pub const N_HIDDEN: usize = 8;
pub const N_OUTPUTS: usize = 5;
/// 고정 코어 입력 수 (에너지/성장/깊이/빛/온도/속도/후각2/촉각)
pub const CORE_INPUTS: usize = 9;
/// 코어 입력 인덱스
pub const IN_ENERGY: usize = 0;
pub const IN_GROWTH: usize = 1;
pub const IN_DEPTH: usize = 2;
pub const IN_LIGHT: usize = 3;
pub const IN_TEMP: usize = 4;
pub const IN_SPEED: usize = 5;
pub const IN_SMELL_PREY: usize = 6;
pub const IN_SMELL_THREAT: usize = 7;
pub const IN_TOUCH: usize = 8;
/// 한 개체가 가질 수 있는 최대 눈 수 (게놈·UI 상한)
pub const MAX_EYES: usize = 8;

pub fn input_count(n_eyes: usize) -> usize {
    CORE_INPUTS + n_eyes
}
/// W1 한 행의 폭 = 코어 + 눈 + 맥락(은닉 되먹임)
pub fn w1_stride(n_eyes: usize) -> usize {
    CORE_INPUTS + n_eyes + N_HIDDEN
}

fn rand_weights(n: usize, rng: &mut impl Rng) -> Vec<f32> {
    (0..n).map(|_| rng.random_range(-1.0..1.0)).collect()
}

/// DNA에 저장되는 신경망 가중치(눈 수에 따라 W1 폭이 달라진다)
#[derive(Clone)]
pub struct BrainGenome {
    pub w1: Vec<f32>, // w1_stride(n_eyes) * N_HIDDEN
    pub b1: Vec<f32>, // N_HIDDEN
    pub w2: Vec<f32>, // N_HIDDEN * N_OUTPUTS
    pub b2: Vec<f32>, // N_OUTPUTS
}

impl BrainGenome {
    pub fn random(n_eyes: usize, rng: &mut impl Rng) -> Self {
        Self {
            w1: rand_weights(w1_stride(n_eyes) * N_HIDDEN, rng),
            b1: rand_weights(N_HIDDEN, rng),
            w2: rand_weights(N_HIDDEN * N_OUTPUTS, rng),
            b2: rand_weights(N_OUTPUTS, rng),
        }
    }

    /// 신경 조직 비용의 근거가 되는 W1 가중치 수 (눈이 많을수록 큼)
    pub fn w1_weight_count(&self) -> usize {
        self.w1.len()
    }

    /// 눈 추가: 눈 블록 끝(맥락 블록 직전)에 새 입력 컬럼을 끼워 넣는다
    pub fn add_eye(&mut self, old_n_eyes: usize, rng: &mut impl Rng) {
        let old_stride = w1_stride(old_n_eyes);
        let insert_col = CORE_INPUTS + old_n_eyes; // 맥락 블록 시작 위치
        let mut new_w1 = Vec::with_capacity((old_stride + 1) * N_HIDDEN);
        for h in 0..N_HIDDEN {
            let row = &self.w1[h * old_stride..(h + 1) * old_stride];
            new_w1.extend_from_slice(&row[..insert_col]);
            new_w1.push(rng.random_range(-1.0..1.0));
            new_w1.extend_from_slice(&row[insert_col..]);
        }
        self.w1 = new_w1;
    }

    /// 눈 삭제: k번째 눈의 입력 컬럼을 제거한다
    pub fn remove_eye(&mut self, old_n_eyes: usize, k: usize) {
        let old_stride = w1_stride(old_n_eyes);
        let remove_col = CORE_INPUTS + k;
        let mut new_w1 = Vec::with_capacity((old_stride - 1) * N_HIDDEN);
        for h in 0..N_HIDDEN {
            let row = &self.w1[h * old_stride..(h + 1) * old_stride];
            new_w1.extend_from_slice(&row[..remove_col]);
            new_w1.extend_from_slice(&row[remove_col + 1..]);
        }
        self.w1 = new_w1;
    }

    pub fn mutate(&mut self, chance: f32, sigma: f32, rng: &mut impl Rng) {
        let mut m = |v: &mut Vec<f32>| {
            for w in v.iter_mut() {
                if rng.random::<f32>() < chance {
                    *w += rng.random_range(-sigma..sigma);
                }
            }
        };
        m(&mut self.w1);
        m(&mut self.b1);
        m(&mut self.w2);
        m(&mut self.b2);
    }
}

/// 셀의 두뇌 상태(활성값 + 재귀 맥락). 가중치는 DNA의 BrainGenome 에 있다.
#[derive(Component)]
pub struct Brain {
    pub input: Vec<f32>, // 마지막 입력 (시각화용), len = CORE_INPUTS + n_eyes
    pub hidden: [f32; N_HIDDEN],
    pub output: [f32; N_OUTPUTS],
    context: [f32; N_HIDDEN],
}

impl Brain {
    pub fn new(n_eyes: usize) -> Self {
        Self {
            input: vec![0.0; input_count(n_eyes)],
            hidden: [0.0; N_HIDDEN],
            output: [0.0; N_OUTPUTS],
            context: [0.0; N_HIDDEN],
        }
    }

    pub fn wants_attack(&self) -> bool {
        self.output[3] > 0.0
    }
    pub fn wants_reproduce(&self) -> bool {
        self.output[4] > 0.0
    }

    /// 입력 → 추진 벡터. 활성값과 맥락을 기록한다. inputs.len() == CORE_INPUTS + n_eyes.
    pub fn think(&mut self, genome: &BrainGenome, inputs: Vec<f32>) -> Vec3 {
        let stride = inputs.len() + N_HIDDEN;
        let mut hidden = [0.0f32; N_HIDDEN];
        for (h, hv) in hidden.iter_mut().enumerate() {
            let base = h * stride;
            let mut sum = genome.b1[h];
            for (i, &x) in inputs.iter().enumerate() {
                sum += genome.w1[base + i] * x;
            }
            for (c, &ctx) in self.context.iter().enumerate() {
                sum += genome.w1[base + inputs.len() + c] * ctx;
            }
            *hv = sum.tanh();
        }
        let mut out = [0.0f32; N_OUTPUTS];
        for (o, ov) in out.iter_mut().enumerate() {
            let mut sum = genome.b2[o];
            for (h, &hv) in hidden.iter().enumerate() {
                sum += genome.w2[o * N_HIDDEN + h] * hv;
            }
            *ov = sum.tanh();
        }
        self.context = hidden;
        self.hidden = hidden;
        self.output = out;
        self.input = inputs;

        let v = Vec3::new(out[0], out[1], out[2]);
        if v.length_squared() > 1.0 { v.normalize() } else { v }
    }
}
