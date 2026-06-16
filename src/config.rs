//! 시뮬레이션 전역 **밸런스 상수**. 튜닝은 대부분 이 파일에서 한다.
//! (실행 스케줄·빨리감기는 [`crate::schedule`], 환경 모델 함수는 [`crate::environment`] 로 분리)

// ---------- 월드 (바다) ----------
/// 바다 가로 반폭 (x: -HALF_X ~ +HALF_X)
pub const HALF_X: f32 = 320.0;
/// 바다 세로 반폭 (z)
pub const HALF_Z: f32 = 320.0;
/// 바다 깊이 (y: -DEPTH ~ 0, 0이 수면)
pub const DEPTH: f32 = 200.0;

// ---------- 물리 ----------
pub const GRAVITY: f32 = 9.8;
/// 물 항력 기준 계수 (구형 기준, 속도 감쇠 /초). 체형에 따라 진행 방향 전방 단면적으로
/// 배율이 곱해진다(physics: 캡슐 장축↓·동전 넓은면↑). 구형이면 배율 1.0이라 이 값 그대로.
pub const DRAG: f32 = 2.0;
/// 유영 추진 배율 — 같은 섬모 힘 대비 직선 이동 속도. 항력 평형이라 정상 속도 ∝ 가속도라,
/// 이 값이 곧 속도 배율이다(회전 속도·유영 에너지 비용은 영향 없음).
pub const SWIM_THRUST_SCALE: f32 = 3.0;
/// 회전 항력 (각속도 감쇠 /초)
pub const ANG_DRAG: f32 = 3.0;
/// 각속도 상한 (rad/s) — 폭주 방지
pub const MAX_ANGVEL: f32 = 6.0;
/// 물리 안정성을 위한 프레임당 최대 시간 간격
pub const MAX_DT: f32 = 0.1;

// ---------- 환경 ----------
/// 빛 감쇠 계수: light = exp(y * LIGHT_FALLOFF), 수면=1.0.
/// 작을수록 빛이 깊이 침투 → 광합성 개체가 표층에만 몰리지 않고 세로로 퍼진다.
/// (DEPTH=200 기준: 중층 ~0.30, 해저 ~0.09)
pub const LIGHT_FALLOFF: f32 = 0.006;
/// 수면 온도 / 해저 온도 (정규화 0~1, 1=열대)
pub const TEMP_SURFACE: f32 = 0.95;
pub const TEMP_BOTTOM: f32 = 0.05;

// ---------- 에너지 / 대사 ----------
/// 에너지가 이 값 이하가 되면 굶어 죽는다. 0이 아니라 약간 위로 둬서, 흡혈로 0 근처까지 빨린
/// 광합성 숙주가 ε 에너지로 영구 생존(불멸 배터리)하는 걸 막는다 — 기생도 자연히 치명적이 됨.
pub const STARVE_THRESHOLD: f32 = 1.0;
/// 광합성 전역 스위치. false 면 광합성 수입이 0이고 유전자도 0으로 고정된다(초기·돌연변이 무효).
/// → 에너지는 오직 먹이(입·이빨로 포식, 입으로 무기물 섭취)에서만. **순수 먹이경쟁 관찰 모드**.
/// 다시 켜려면 true 로. (이빨·입·섬모 중심의 단순화 — G채널·Producer 역할도 자동으로 사라짐)
pub const PHOTOSYNTHESIS_ENABLED: bool = false;

/// 광합성 생산 계수. 빛은 '노출 표면적'(∝ radius²)으로만 모인다 — 약한 태양 플럭스가 상한.
pub const PHOTO_RATE: f32 = 6.0;
/// 정주성(basking) 제약: 헤엄칠수록(exertion) 광합성 효율이 급락. income ×= 1/(1+이값×exertion).
/// 움직이는(=동물형) 개체는 빛을 거의 못 모은다 — 실제 진화에서 동물이 광합성을 버린 핵심 이유.
pub const PHOTO_MOTION_PENALTY: f32 = 1.5;
/// 불투명 조직 제약: 이빨+강도(armor)에 투자할수록 엽록 조직이 빛에 가려진다.
/// income ×= max(0, 1 − 이값×(teeth+hardness)). 무장 포식자는 광합성이 거의 0이 된다.
pub const PHOTO_OPACITY_COEF: f32 = 0.5;
/// 부피(질량 ∝ radius³) 기초대사 계수 — 몸이 커지면 채광(표면적 ∝ r²)으로 감당 못 할 만큼
/// 수요(r³)가 늘어난다. 큰 몸은 빛만으로 못 살아 포식으로 내몰린다(표면적 vs 부피 법칙).
pub const BODY_BASAL_COST: f32 = 0.25;
/// 포식 시 살점 에너지 계수 (반지름² 비례). 광합성 OFF 세계에선 포식이 사실상 유일한 에너지
/// 엔진이라 높게 — 낮추면 번식이 멈추고 붕괴한다(실측). 무기물은 희박한 월드라 잘 안 먹힘.
pub const MEAT_VALUE: f32 = 60.0;
/// 포식 에너지 흡수 효율
pub const EAT_EFFICIENCY: f32 = 0.7;
/// 신경 조직 유지비 (W1 가중치당/초) — 입력·눈이 많을수록 비싸다
pub const NEURAL_COST_PER_WEIGHT: f32 = 0.0015;
/// 속도 입력 정규화 기준 (이 속도에서 입력 1.0)
pub const SPEED_REF: f32 = 18.0;

// ---------- 생애 학습 (보상조절 헤비안, 출력층) ----------
/// 실제 학습률 = dna.learn_rate(0~1) × 이 값 — 생애 내 행동을 실제로 바꿀 만큼 키움
pub const LEARN_RATE_SCALE: f32 = 0.2;
/// 보상 = (Δ에너지 / 용량) × 이 값, [-1,1] 로 클램프 (섭취 = 확실한 +1, 평소 ≈0)
pub const REWARD_GAIN: f32 = 9.0;
/// 가소성(학습) 대사 비용 계수 — 유익한 학습이 세금으로 죽지 않게 적당히(0은 아님)
pub const LEARN_COST_COEF: f32 = 0.15;

// ---------- 개체군 ----------
pub const INITIAL_CELLS: usize = 1500;
/// 이 수 미만이면 외부 유입 개체 스폰 (전멸 방지)
pub const MIN_POPULATION: usize = 60;
/// 이 수 이상이면 번식 중단 (과밀 방지).
/// 성능 측정 결과(M3 Pro): ~900마리 60fps, ~1500 30fps, ~2400 16fps.
/// 부드러운 기본값으로 1500을 쓰되, 더 큰 군집을 보려면 올려도 된다.
pub const MAX_POPULATION: usize = 10000;

/// 부속기관(이빨/섬모) 렌더 LOD: 카메라가 이 거리보다 멀면 부속기관을 그리지 않는다.
/// 섬모는 개당 2가닥이라 메시 수가 많아, 원거리 군집에서 드로우콜을 크게 줄인다.
/// 가까이 줌인하면 자동으로 다시 보인다. 몸체는 항상 보인다.
pub const APPENDAGE_LOD_DIST: f32 = 150.0;

// ---------- 무기질 / 영양분 (통일된 먹이 입자) ----------
/// 죽은 셀이 흩뿌리는 영양분(무기질) 조각 수 — 대량
pub const CORPSE_CHUNKS: usize = 8;
/// 영양분 섭취 효율. 광합성 OFF 시 먹이가 유일 에너지원이라 1회 수익을 키운다(번식 잉여 확보).
pub const NUTRIENT_EFFICIENCY: f32 = 1.0;
/// 영양분 입자 총수 상한. 광합성 OFF + 4배 맵이라 밀도 확보 위해 상향(맵 4배 → 캡 4배).
/// 주의: eat_food 가 먹이 수에 비례(O(food))하므로 고배속에서 버벅이면 설정 패널에서 생성률↓.
pub const MAX_NUTRIENT: usize = 32000;
/// 외부 무기질 생성 주기(초) — 월드 랜덤 좌표에 떨어진다
pub const MINERAL_SPAWN_INTERVAL: f32 = 0.5;
/// 한 주기에 생성하는 무기질 개수. 광합성 OFF 시 외부 먹이비가 유일한 에너지 기반이라 대폭 상향.
pub const MINERAL_PER_SPAWN: usize = 80;
/// 시작 시 미리 흩뿌리는 무기물 수. 빈 바다로 출발하면 초기 개체가 먹이 누적(80/0.5s)을 기다리다
/// 굶어 죽는다 — 초반 먹이를 충분히 깔아 부트스트랩을 돕는다(이후엔 MINERAL_PER_SPAWN 로 유지).
pub const INITIAL_MINERALS: usize = 6000;

// ---------- 먹이 수직 거동 (food_drift) ----------
// 부력은 약한 '경향'만 주고, 바다 상하 순환류(난류)가 먹이를 수층 전체로 섞는다.
// (예전엔 부력만 강해 오래 두면 전부 수면/해저에 눌러붙어 중층이 비었다)
/// 이 hardness 에서 중립 부력 — 이보다 무르면 뜨고, 단단하면 가라앉는 '경향'.
pub const FOOD_NEUTRAL_HARDNESS: f32 = 0.2;
/// 부력 세기(밀도차 → 상하 속도). 작을수록 약한 경향.
pub const FOOD_BUOYANCY: f32 = 1.0;
/// 상하 순환류(난류) 세기. **부력보다 커야** 먹이가 양 극단에 영구히 쌓이지 않고 섞인다.
pub const FOOD_CURRENT: f32 = 0.8;

// 무기물 3종 A/B/C: (반지름, 강도 hardness, 에너지). A→C 로 단단·크고 에너지↑.
// 단단한 것(B/C)은 강한 이빨 힘이 있어야 부숴 먹을 수 있고, 큰 것은 큰 입이 필요하다.
pub const MINERAL_KINDS: [(f32, f32, f32); 3] = [
    (0.22, 0.0, 25.0),   // A: 무름·작음 — 누구나(이빨 없어도)
    (0.34, 0.45, 60.0),  // B: 보통 — 어느 정도 이빨 필요
    (0.50, 0.85, 130.0), // C: 단단·큼·고에너지 — 강한 이빨 + 큰 입
];
/// 무기물 생성 시 A/B/C 등장 가중치 (무를수록 흔함)
pub const MINERAL_WEIGHTS: [f32; 3] = [0.6, 0.3, 0.1];

// ---------- 섭취 모델 (입=크기·위치, 이빨=힘, 강도) ----------
/// 입 크기(0~1) → 삼킬 수 있는 먹이 최대 반지름 = MIN + size×RANGE
pub const MOUTH_MIN_GAPE: f32 = 0.2;
pub const MOUTH_GAPE_RANGE: f32 = 1.4;
/// 입 접촉 여유: 입 지점에서 (대상 반지름 + 이 값) 안이면 닿은 것으로 본다.
/// 광합성 OFF: 희박한 월드에서 섭취 성공률을 올려 부트스트랩되게 크게 잡음(주변 먹이/먹잇감 흡입).
pub const MOUTH_REACH: f32 = 3.0;
/// 깨무는 힘 = teeth × (BITE_SIZE_BASE + 반지름). 강도(armor)도 같은 단위로 환산해
/// "이빨 힘 vs 강도" 대결이 본질이 되게 한다.
pub const BITE_SIZE_BASE: f32 = 0.5;
/// 강도(armor) 유지비 계수 — 단단할수록 비싸다(포식엔 강하나 기생엔 무력)
pub const HARDNESS_COST_COEF: f32 = 0.5;
/// 입 유지비 계수 — 큰 입은 비싸다
pub const MOUTH_COST_COEF: f32 = 0.3;
/// 입은 선택 형질(눈·섬모처럼 가변) — 초기 보유 확률 / 번식 시 생길·사라질 확률.
/// 입이 없으면 못 먹는다(순수 광합성자). 먹는 개체만 입을 유지한다.
pub const INITIAL_MOUTH_CHANCE: f32 = 0.9; // 광합성 OFF: 입 없으면 즉사라 초기 보유율↑
pub const MOUTH_ADD_CHANCE: f32 = 0.05;
pub const MOUTH_REMOVE_CHANCE: f32 = 0.04;

// ---------- 충돌 ----------
/// 셀끼리 겹쳤을 때 밀어내는 강도 (0~1, 프레임당 분리 비율)
pub const SEPARATION_STIFFNESS: f32 = 0.5;
/// 성체 최대 반지름 (size=1 일 때의 adult_radius). 공간 격자 셀 크기·이웃 질의 반경의 기준값.
/// adult_radius() 와 **같은 상수로 정의** — 따로 맞출 필요 없다(예전엔 1.6 하드코딩이라 어긋날 위험).
pub const MAX_BODY_RADIUS: f32 = BODY_RADIUS_BASE + BODY_RADIUS_PER_SIZE;

// ---------- 번식 ----------
/// 번식 가능 에너지 비율 (용량 대비)
pub const REPRO_ENERGY_RATIO: f32 = 0.75;
/// 번식 시 부모가 지불하는 에너지 비율
pub const REPRO_COST_RATIO: f32 = 0.45;
/// 자식이 받는 초기 에너지 비율 (자식 용량 대비)
pub const CHILD_ENERGY_RATIO: f32 = 0.5;
/// 번식 최소 나이 (초)
pub const REPRO_MIN_AGE: f32 = 12.0;
/// 유전자 하나당 돌연변이 확률
pub const MUTATION_CHANCE: f32 = 0.2;
/// 형질 유전자 돌연변이 폭
pub const MUTATION_SIGMA: f32 = 0.08;
/// 뇌 가중치 돌연변이 폭
pub const BRAIN_MUTATION_SIGMA: f32 = 0.2;

// ---------- 운동(섬모) — 임의 위치·각도·파워, 돌연변이로 추가/삭제 ----------
/// 섬모 총 파워가 이 값 미만이면 정착성(식물형): 이동 불가, 신경망 비활성
pub const SESSILE_THRESHOLD: f32 = 0.15;
/// 한 개체가 가질 수 있는 최대 섬모 수
pub const MAX_CILIA: usize = 10;
/// 초기 개체 섬모 수 상한 (0~이 값)
pub const INITIAL_MAX_CILIA: usize = 4;
pub const CILIA_ADD_CHANCE: f32 = 0.07;
pub const CILIA_REMOVE_CHANCE: f32 = 0.06;
/// 섬모 부착 방향 돌연변이 폭
pub const CILIA_DIR_SIGMA: f32 = 0.3;

// ---------- 시각(눈) — 임의 각도·개수, 돌연변이로 추가/삭제 ----------
/// 눈의 시야각(반각)의 코사인. cos(53°)≈0.6 → 전방 ~106° 원뿔만 본다
pub const EYE_CONE_COS: f32 = 0.6;
/// 번식 시 눈이 하나 새로 생길 확률
pub const EYE_ADD_CHANCE: f32 = 0.06;
/// 번식 시 눈 하나가 사라질 확률
pub const EYE_REMOVE_CHANCE: f32 = 0.05;
/// 눈 방향 돌연변이 폭 (라디안 스케일)
pub const EYE_DIR_SIGMA: f32 = 0.3;
/// 초기 개체가 가지는 눈 수 상한 (0~이 값)
pub const INITIAL_MAX_EYES: usize = 3;

// ---------- 감각 ----------
/// 시각 최대 거리 (빛 1.0 기준)
pub const VISION_RANGE: f32 = 35.0;
/// 후각 최대 거리 (빛과 무관)
pub const SMELL_RANGE: f32 = 25.0;
/// 촉각 추가 거리
pub const TOUCH_RANGE: f32 = 4.0;
/// 감각 스캔에서 한 셀이 살펴보는 최대 이웃 수(지각 한계). 고밀도 군집에서 감각 비용을
/// O(밀도)→O(상수)로 묶어, 개체수가 늘어도 프레임이 급락하지 않게 한다(가까운 이웃 우선, 근사).
pub const SENSE_MAX_NEIGHBORS: usize = 48;

// (light_at·temperature_at → environment.rs, SimSet·SimStep·Turbo·SIM_DT·MAX_TURBO → schedule.rs)

// ======== 형질 → 역학 계수 (이전엔 dna/cell/physics 에 하드코딩되어 있던 밸런스 다이얼) ========

// ---------- 체형·크기 (dna) ----------
/// 성체 반지름 = BASE + PER_SIZE × size. (MAX_BODY_RADIUS 가 이 둘의 합으로 정의됨)
pub const BODY_RADIUS_BASE: f32 = 0.4;
pub const BODY_RADIUS_PER_SIZE: f32 = 1.2;
/// 에너지 용량 = BASE + PER_SIZE × size.
pub const ENERGY_CAP_BASE: f32 = 40.0;
pub const ENERGY_CAP_PER_SIZE: f32 = 160.0;
// 체형 형태소(body_axes_unit): 부피보존 타원체의 축 변형 세기. 클수록 형태가 극단적.
/// elongation 이 X·Y축을 좁힘: (1 − 이값×e)
pub const SHAPE_ELONG_NARROW: f32 = 0.4;
/// flatness 가 X·Z축을 넓힘: (1 + 이값×f)
pub const SHAPE_FLAT_WIDEN: f32 = 0.5;
/// flatness 가 Y축을 누름: (1 − 이값×f)
pub const SHAPE_FLAT_FLATTEN: f32 = 0.8;
/// elongation 이 Z축을 늘임: (1 + 이값×e)
pub const SHAPE_ELONG_STRETCH: f32 = 2.5;

// ---------- 형질 유지비 계수 (dna.maintenance, 에너지/초) ----------
// 조직마다 유지 비용이 있어 "형질이 많다고 무조건 이득"이 아니게 한다.
pub const MAINT_BASE: f32 = 0.1; // 기본 생존 유지 (광합성 OFF 부트스트랩 위해 ↓)
pub const MAINT_SIZE: f32 = 0.2; // 소형 조직 잔여분(부피 기초대사는 BODY_BASAL_COST 로 별도)
pub const MAINT_TEETH: f32 = 0.6; // 이빨 조직
pub const MAINT_VISION: f32 = 0.22; // 눈 조직 (시력 합)
pub const MAINT_SMELL: f32 = 0.2; // 후각 조직
pub const MAINT_TOUCH: f32 = 0.1; // 촉각 조직
pub const MAINT_SPEED: f32 = 0.3; // 유영 근력 조직
pub const MAINT_CILIA: f32 = 0.3; // 섬모 조직 (파워 합)
pub const MAINT_PHOTO: f32 = 0.15; // 엽록 조직 (공짜가 아니게)

// ---------- 역할 분류 임계 (dna.role, 통계·UI) ----------
pub const ROLE_PREDATOR_TEETH: f32 = 0.3; // 이빨 > 이값 → 포식자
pub const ROLE_PRODUCER_PHOTO: f32 = 0.35; // (포식자 아니고) 광합성 > 이값 → 생산자

// ---------- 대사·성장 (cell.metabolism) ----------
/// 온도 대사율 = BASE + RANGE × 수온(0~1). 따뜻할수록 대사(지출)가 빠르다.
pub const TEMP_METABOLISM_BASE: f32 = 0.4;
pub const TEMP_METABOLISM_RANGE: f32 = 0.8;
/// 선호 수온에서 벗어난 정도 × 이값 = 온도 스트레스 지출.
pub const TEMP_STRESS_COEF: f32 = 0.8;
/// 유영 비용 = exertion × (SIZE_BASE + size) × COEF. 출력이 셀수록·몸이 클수록 비싸다.
pub const SWIM_COST_SIZE_BASE: f32 = 0.3;
pub const SWIM_COST_COEF: f32 = 0.6;
/// 성장 중(growth<1)에 추가로 드는 지출.
pub const GROW_COST: f32 = 0.25;
/// 갓 태어난 유체의 초기 성장 지수(0~1). 1.0 이면 성체.
pub const GROWTH_JUVENILE: f32 = 0.45;
/// 초당 성장 속도(에너지가 넉넉할 때).
pub const GROWTH_RATE: f32 = 0.03;
/// 성장하려면 필요한 최소 에너지 비율.
pub const GROWTH_ENERGY_THRESHOLD: f32 = 0.5;
/// 이 성장 지수 이상이면 성체(번식 가능 기준 중 하나).
pub const ADULT_GROWTH_THRESHOLD: f32 = 0.9;

// ---------- 유영·부력·항력·회전 (physics.movement) ----------
/// 체밀도 = BASE + RANGE × density. 1.0(물)보다 작으면 떠오르고 크면 가라앉는다.
pub const BODY_DENSITY_BASE: f32 = 0.975;
pub const BODY_DENSITY_RANGE: f32 = 0.09;
/// 부력 가속 배율(밀도차 × 중력 × 이값).
pub const BUOYANCY_SCALE: f32 = 1.2;
/// 유영 근력 = BASE + SPEED × dna.speed. 직선 추진·회전 토크에 공통으로 곱해진다.
pub const SWIM_FORCE_BASE: f32 = 1.5;
pub const SWIM_FORCE_SPEED: f32 = 6.0;
/// 직선 추진 둔화 분모(SWIM_SIZE_DAMP + radius) — 몸이 클수록 둔하다.
pub const SWIM_SIZE_DAMP: f32 = 0.4;
/// 방향성 항력 배율 클램프(초유선형 폭주 방지 / 한 프레임 과감쇠 방지).
pub const DRAG_FACTOR_MIN: f32 = 0.2;
pub const DRAG_FACTOR_MAX: f32 = 4.0;
/// 회전 관성모멘트 = radius² × (BASE + size), 하한 MIN.
pub const ROT_INERTIA_SIZE_BASE: f32 = 0.6;
pub const ROT_INERTIA_MIN: f32 = 0.05;
