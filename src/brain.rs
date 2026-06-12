//! 가변 토폴로지 재귀 신경망 (Elman RNN).
//! 입력 = 코어 11 + **가변 눈 n**(개체마다 다름) + 직전 은닉 8(맥락).
//! 출력 = **가변 섬모 m**(섬모마다 활성 1개) + 고정 2(공격·번식).
//! 눈/섬모가 돌연변이로 추가·삭제되면 W1 입력 컬럼 / W2 출력 블록을 삽입·삭제한다.
//!
//! 코어 입력 11: [에너지, 성장, 깊이, 빛, 온도, 이동속도, 후각:먹이, 후각:천적, 촉각,
//!               각속도, 방향(전방 pitch)] — 뒤 둘은 회전 제어용 자기수용 감각.
//! 출력: [섬모0..섬모{m-1}, 공격, 번식]  — 섬모 활성으로 힘·토크가 창발한다.

use bevy::prelude::Component;
use rand::Rng;

pub const N_HIDDEN: usize = 8;
pub const CORE_INPUTS: usize = 11;
/// eligibility trace 감쇠 — 보상이 늦게 와도 직전 발화에 귀속시키는 잔향(0~1)
const ELIG_DECAY: f32 = 0.92;
/// 가소적 출력 가중치 절댓값 상한 — 헤비안 발산 방지
const W2_CLAMP: f32 = 4.0;
/// 섬모와 무관한 고정 출력 수 (공격·번식)
pub const FIXED_OUTPUTS: usize = 2;
pub const IN_ENERGY: usize = 0;
pub const IN_GROWTH: usize = 1;
pub const IN_DEPTH: usize = 2;
pub const IN_LIGHT: usize = 3;
pub const IN_TEMP: usize = 4;
pub const IN_SPEED: usize = 5;
pub const IN_SMELL_PREY: usize = 6;
pub const IN_SMELL_THREAT: usize = 7;
pub const IN_TOUCH: usize = 8;
/// 각속도 크기(자기수용) — 회전을 스스로 감지해 제어
pub const IN_ANGVEL: usize = 9;
/// 전방 방향의 수직 성분(pitch, -1~1) — 위/아래로 얼마나 기울었는지
pub const IN_HEADING: usize = 10;
pub const MAX_EYES: usize = 8;

pub fn input_count(n_eyes: usize) -> usize {
    CORE_INPUTS + n_eyes
}
/// W1 한 행의 폭 = 코어 + 눈 + 맥락
pub fn w1_stride(n_eyes: usize) -> usize {
    CORE_INPUTS + n_eyes + N_HIDDEN
}
/// 섬모마다 출력 2개(전방추진/횡추진) + 고정 2(공격·번식)
pub const MODES_PER_CILIUM: usize = 2;
pub fn output_count(n_cilia: usize) -> usize {
    n_cilia * MODES_PER_CILIUM + FIXED_OUTPUTS
}

fn rand_weights(n: usize, rng: &mut impl Rng) -> Vec<f32> {
    (0..n).map(|_| rng.random_range(-1.0..1.0)).collect()
}

/// DNA에 저장되는 신경망 가중치. W1 폭은 눈 수, W2/b2 크기는 섬모 수에 따라 변한다.
#[derive(Clone)]
pub struct BrainGenome {
    pub w1: Vec<f32>, // w1_stride(n_eyes) * N_HIDDEN
    pub b1: Vec<f32>, // N_HIDDEN
    pub w2: Vec<f32>, // N_HIDDEN * output_count(n_cilia)
    pub b2: Vec<f32>, // output_count(n_cilia)
}

impl BrainGenome {
    pub fn random(n_eyes: usize, n_cilia: usize, rng: &mut impl Rng) -> Self {
        let n_out = output_count(n_cilia);
        Self {
            w1: rand_weights(w1_stride(n_eyes) * N_HIDDEN, rng),
            b1: rand_weights(N_HIDDEN, rng),
            w2: rand_weights(N_HIDDEN * n_out, rng),
            b2: rand_weights(n_out, rng),
        }
    }

    /// 신경 조직 비용 근거 (W1 + W2 가중치 수)
    pub fn weight_count(&self) -> usize {
        self.w1.len() + self.w2.len()
    }

    // ---- 눈(입력) 수술: W1 컬럼 ----
    pub fn add_eye(&mut self, old_n_eyes: usize, rng: &mut impl Rng) {
        let old_stride = w1_stride(old_n_eyes);
        let insert_col = CORE_INPUTS + old_n_eyes;
        let mut new_w1 = Vec::with_capacity((old_stride + 1) * N_HIDDEN);
        for h in 0..N_HIDDEN {
            let row = &self.w1[h * old_stride..(h + 1) * old_stride];
            new_w1.extend_from_slice(&row[..insert_col]);
            new_w1.push(rng.random_range(-1.0..1.0));
            new_w1.extend_from_slice(&row[insert_col..]);
        }
        self.w1 = new_w1;
    }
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

    // ---- 섬모(출력) 수술: 섬모마다 2개 출력(전방/횡) → W2 블록 2개 + b2 2개 ----
    pub fn add_cilium_output(&mut self, old_n_cilia: usize, rng: &mut impl Rng) {
        let out0 = old_n_cilia * MODES_PER_CILIUM; // 섬모 출력 블록 끝(고정 출력 앞)
        let block: Vec<f32> = (0..MODES_PER_CILIUM * N_HIDDEN)
            .map(|_| rng.random_range(-1.0..1.0))
            .collect();
        self.w2.splice(out0 * N_HIDDEN..out0 * N_HIDDEN, block);
        for d in 0..MODES_PER_CILIUM {
            self.b2.insert(out0 + d, rng.random_range(-1.0..1.0));
        }
    }
    pub fn remove_cilium_output(&mut self, k: usize) {
        let out0 = k * MODES_PER_CILIUM;
        let at = out0 * N_HIDDEN;
        self.w2.drain(at..at + MODES_PER_CILIUM * N_HIDDEN);
        for _ in 0..MODES_PER_CILIUM {
            self.b2.remove(out0);
        }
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

/// 셀의 두뇌 상태(활성값 + 재귀 맥락 + 생애 학습되는 출력 시냅스).
/// W1/b1/b2 는 DNA의 BrainGenome(고정·유전)에 있고, 출력층 W2 는 여기서 가소적으로 변한다.
#[derive(Component)]
pub struct Brain {
    pub input: Vec<f32>,  // len = CORE_INPUTS + n_eyes
    pub hidden: [f32; N_HIDDEN],
    pub output: Vec<f32>, // len = n_cilia + FIXED_OUTPUTS
    context: [f32; N_HIDDEN],
    /// 출력층 시냅스의 가소적 복사본(태어날 때 genome.w2 복제). 추론·학습에 이걸 쓴다.
    /// 유전체는 안 바뀌므로 학습 결과는 유전되지 않는다(다윈식; 볼드윈 효과).
    pub w2: Vec<f32>,
    /// eligibility trace: 최근 (은닉×출력) 상관의 잔향. 보상과 곱해 w2 를 갱신.
    elig: Vec<f32>,
}

impl Brain {
    pub fn new(genome: &BrainGenome, n_eyes: usize) -> Self {
        Self {
            input: vec![0.0; input_count(n_eyes)],
            hidden: [0.0; N_HIDDEN],
            output: vec![0.0; genome.b2.len()],
            context: [0.0; N_HIDDEN],
            w2: genome.w2.clone(),
            elig: vec![0.0; genome.w2.len()],
        }
    }

    /// 공격 의지 = 끝에서 두 번째 출력
    pub fn wants_attack(&self) -> bool {
        let n = self.output.len();
        n >= 2 && self.output[n - 2] > 0.0
    }
    /// 번식 의지 = 마지막 출력
    pub fn wants_reproduce(&self) -> bool {
        let n = self.output.len();
        n >= 1 && self.output[n - 1] > 0.0
    }

    /// 입력 → 사고. 활성값·맥락·출력을 기록한다(반환값 없음; 추진은 physics가 섬모 출력으로 계산).
    pub fn think(&mut self, genome: &BrainGenome, inputs: Vec<f32>) {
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
        let n_out = genome.b2.len();
        self.output.resize(n_out, 0.0);
        // 출력층은 가소적 복사본(self.w2)으로 추론한다 (genome.w2 가 아니라).
        for o in 0..n_out {
            let mut sum = genome.b2[o];
            for (h, &hv) in hidden.iter().enumerate() {
                sum += self.w2[o * N_HIDDEN + h] * hv;
            }
            self.output[o] = sum.tanh();
        }
        // eligibility trace 갱신: pre(은닉)×post(출력) 상관을 잔향으로 누적
        for o in 0..n_out {
            let post = self.output[o];
            for h in 0..N_HIDDEN {
                let idx = o * N_HIDDEN + h;
                self.elig[idx] = ELIG_DECAY * self.elig[idx] + hidden[h] * post;
            }
        }
        self.context = hidden;
        self.hidden = hidden;
        self.input = inputs;
    }

    /// 보상조절 헤비안(3-factor): 보상 r 로 eligibility 를 가중해 출력 시냅스를 갱신.
    /// r>0(에너지 이득)이면 직전에 함께 발화한 연결을 강화 → 조작적 조건화가 창발한다.
    pub fn reward_modulate(&mut self, lr: f32, reward: f32) {
        if lr <= 0.0 || reward == 0.0 {
            return;
        }
        let step = lr * reward;
        for (w, &e) in self.w2.iter_mut().zip(self.elig.iter()) {
            *w = (*w + step * e).clamp(-W2_CLAMP, W2_CLAMP);
        }
    }
}
