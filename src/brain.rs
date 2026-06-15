//! 가변 토폴로지 재귀 신경망 (Elman RNN). **W1·W2 모두 생애 학습**(보상조절 헤비안)된다.
//! 입력 = 코어 10 + **가변 눈 n × RGB 3채널**(개체마다 다름) + 직전 은닉 8(맥락).
//! 출력 = **가변 섬모 m**(섬모마다 활성 2개) + 고정 2(공격·번식).
//! 눈/섬모가 돌연변이로 추가·삭제되면 W1 입력 컬럼(눈당 3) / W2 출력 블록을 삽입·삭제한다.
//!
//! 코어 입력 10: [에너지, 성장, 깊이, 빛, 온도, 이동속도, 후각(근접), 촉각, 각속도, 방향(pitch)].
//! 눈 입력: 눈마다 가장 가까운 셀의 색(R=이빨, G=광합성, B=빨판) × 근접도 → 적/먹이를 색으로 학습.
//! 출력: [섬모0..섬모{m-1}, 공격, 번식] — 섬모 활성으로 힘·토크가 창발한다.

use bevy::prelude::Component;
use rand::Rng;

pub const N_HIDDEN: usize = 8;
/// 코어 입력 수(눈 제외). 후각·촉각은 prey/threat 라벨 없는 단일 채널.
pub const CORE_INPUTS: usize = 10;
/// 눈 1개당 입력 채널 = 색 RGB 3 (가장 가까운 셀 색 × 근접도). 적/먹이는 색으로 학습.
pub const EYE_CHANNELS: usize = 3;
/// eligibility trace 감쇠 — 보상이 늦게 와도 직전 발화에 귀속시키는 잔향(0~1)
const ELIG_DECAY: f32 = 0.92;
/// 가소적 가중치 절댓값 상한 — 헤비안 발산 방지
const W2_CLAMP: f32 = 4.0;
const W1_CLAMP: f32 = 4.0;
/// W1(입력→은닉) 생애 학습률 배율 — 특징 결합을 재구성하므로 W2보다 완만하게.
const LEARN_W1_SCALE: f32 = 0.3;
/// 섬모와 무관한 고정 출력 수 (공격·번식)
pub const FIXED_OUTPUTS: usize = 2;
pub const IN_ENERGY: usize = 0;
pub const IN_GROWTH: usize = 1;
pub const IN_DEPTH: usize = 2;
pub const IN_LIGHT: usize = 3;
pub const IN_TEMP: usize = 4;
pub const IN_SPEED: usize = 5;
/// 후각: 가장 가까운 셀 근접도 (라벨 없음 — '뭔가 가까이 있다')
pub const IN_SMELL: usize = 6;
/// 촉각: 접촉 세기 (부호 없음)
pub const IN_TOUCH: usize = 7;
/// 각속도 크기(자기수용) — 회전을 스스로 감지해 제어
pub const IN_ANGVEL: usize = 8;
/// 전방 방향의 수직 성분(pitch, -1~1) — 위/아래로 얼마나 기울었는지
pub const IN_HEADING: usize = 9;
pub const MAX_EYES: usize = 8;

pub fn input_count(n_eyes: usize) -> usize {
    CORE_INPUTS + EYE_CHANNELS * n_eyes
}
/// W1 한 행의 폭 = 코어 + 눈(×RGB) + 맥락
pub fn w1_stride(n_eyes: usize) -> usize {
    CORE_INPUTS + EYE_CHANNELS * n_eyes + N_HIDDEN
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
        let insert_col = CORE_INPUTS + EYE_CHANNELS * old_n_eyes; // 눈은 RGB 3열 블록
        let mut new_w1 = Vec::with_capacity((old_stride + EYE_CHANNELS) * N_HIDDEN);
        for h in 0..N_HIDDEN {
            let row = &self.w1[h * old_stride..(h + 1) * old_stride];
            new_w1.extend_from_slice(&row[..insert_col]);
            for _ in 0..EYE_CHANNELS {
                new_w1.push(rng.random_range(-1.0..1.0));
            }
            new_w1.extend_from_slice(&row[insert_col..]);
        }
        self.w1 = new_w1;
    }
    pub fn remove_eye(&mut self, old_n_eyes: usize, k: usize) {
        let old_stride = w1_stride(old_n_eyes);
        let remove_col = CORE_INPUTS + EYE_CHANNELS * k;
        let mut new_w1 = Vec::with_capacity((old_stride - EYE_CHANNELS) * N_HIDDEN);
        for h in 0..N_HIDDEN {
            let row = &self.w1[h * old_stride..(h + 1) * old_stride];
            new_w1.extend_from_slice(&row[..remove_col]);
            new_w1.extend_from_slice(&row[remove_col + EYE_CHANNELS..]);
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

/// 셀의 두뇌 상태(활성값 + 재귀 맥락 + 생애 학습되는 시냅스).
/// b1/b2 는 BrainGenome(고정·유전)에 있고, W1·W2 는 여기서 가소적으로 변한다(생애 학습).
#[derive(Component)]
pub struct Brain {
    pub input: Vec<f32>,  // len = input_count(n_eyes)
    pub hidden: [f32; N_HIDDEN],
    pub output: Vec<f32>, // len = output_count(n_cilia)
    context: [f32; N_HIDDEN],
    /// 입력층 시냅스의 가소적 복사본(태어날 때 genome.w1 복제). 추론·학습에 이걸 쓴다.
    w1: Vec<f32>,
    /// 출력층 시냅스의 가소적 복사본(genome.w2 복제).
    pub w2: Vec<f32>,
    /// eligibility traces: 최근 (pre×post) 상관의 잔향. 보상과 곱해 W1·W2 를 갱신.
    /// 유전체는 안 바뀌므로 학습은 유전되지 않는다(다윈식; 볼드윈 효과).
    elig_w1: Vec<f32>,
    elig: Vec<f32>,
}

impl Brain {
    pub fn new(genome: &BrainGenome, n_eyes: usize) -> Self {
        Self {
            input: vec![0.0; input_count(n_eyes)],
            hidden: [0.0; N_HIDDEN],
            output: vec![0.0; genome.b2.len()],
            context: [0.0; N_HIDDEN],
            w1: genome.w1.clone(),
            w2: genome.w2.clone(),
            elig_w1: vec![0.0; genome.w1.len()],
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
                sum += self.w1[base + i] * x; // 가소적 W1 (생애 학습됨)
            }
            for (c, &ctx) in self.context.iter().enumerate() {
                sum += self.w1[base + inputs.len() + c] * ctx;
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
        // eligibility 갱신: W2 는 pre(은닉)×post(출력), W1 은 pre(입력·맥락)×post(은닉).
        for o in 0..n_out {
            let post = self.output[o];
            for h in 0..N_HIDDEN {
                let idx = o * N_HIDDEN + h;
                self.elig[idx] = ELIG_DECAY * self.elig[idx] + hidden[h] * post;
            }
        }
        let n_in = inputs.len();
        for h in 0..N_HIDDEN {
            let base = h * stride;
            let post = hidden[h]; // 입력→은닉 시냅스의 post 는 은닉 활성
            for (i, &x) in inputs.iter().enumerate() {
                self.elig_w1[base + i] = ELIG_DECAY * self.elig_w1[base + i] + x * post;
            }
            for (c, &ctx) in self.context.iter().enumerate() {
                self.elig_w1[base + n_in + c] =
                    ELIG_DECAY * self.elig_w1[base + n_in + c] + ctx * post;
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
        // W1 도 같은 보상으로 갱신(특징 결합 학습). 더 민감하므로 완만한 배율.
        let step1 = step * LEARN_W1_SCALE;
        for (w, &e) in self.w1.iter_mut().zip(self.elig_w1.iter()) {
            *w = (*w + step1 * e).clamp(-W1_CLAMP, W1_CLAMP);
        }
    }
}
