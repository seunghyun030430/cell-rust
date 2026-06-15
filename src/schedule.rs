//! 시뮬레이션 틱 스케줄링 인프라: 실행 단계([`SimSet`]), 전용 스케줄([`SimStep`]),
//! 빨리감기 상태([`Turbo`])와 드라이버([`drive_sim`]). 이건 **밸런스가 아니라 실행 구조**라서
//! 밸런스 상수(config)와 분리한다. 드라이버가 매 프레임 `SimStep` 을 `Turbo`회 돌린다(렌더는 1회).

use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use std::time::Duration;

/// 매 시뮬레이션 틱의 시스템 실행 순서
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum SimSet {
    /// 감각 수집 + 신경망 사고
    Sense,
    /// 힘 적용 + 이동
    Move,
    /// 대사, 성장, 포식
    Life,
    /// 번식, 유입, 사망 처리
    Population,
    /// 통계 집계 + UI 갱신
    Ui,
}

/// 시뮬레이션 틱 스케줄. `Update`와 분리돼 드라이버가 프레임당 `Turbo`회 실행한다.
/// Sense→Move→Life→Population 이 여기 들어가고, Ui·렌더·카메라·애니메이션은 `Update`에 남는다.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct SimStep;

// ---------- 빨리감기 (서브스텝) ----------
/// 한 시뮬레이션 틱의 고정 진행 시간(초). 프레임률과 무관한 결정론적 틱.
/// (1/60 ≈ 0.0167 < MAX_DT 라 기존 `.min(MAX_DT)` 클램프는 무영향)
pub const SIM_DT: f32 = 1.0 / 60.0;
/// 최대 배속 = 렌더 프레임당 시뮬레이션 틱 수 상한.
pub const MAX_TURBO: u32 = 500;

/// 빨리감기 배속 = 렌더 프레임당 시뮬레이션 틱 수. 0이면 일시정지.
/// 렌더는 프레임당 1회뿐이라, 높일수록 렌더 1회에 더 많은 진화를 압축한다(렌더 비용 분할상환).
#[derive(Resource)]
pub struct Turbo(pub u32);

impl Default for Turbo {
    fn default() -> Self {
        Self(1)
    }
}

/// 빨리감기 드라이버: 프레임당 `SimStep` 스케줄을 `Turbo`회 실행한다(렌더는 프레임당 1회).
/// 각 틱마다 전역 `Time`을 고정 `SIM_DT`만큼 진행시켜, 프레임률과 무관하게 결정론적으로 돈다
/// — 시뮬 시스템 코드는 그대로다(`time.delta_secs()`가 SIM_DT를 돌려줌).
fn drive_sim(world: &mut World) {
    let turbo = world.resource::<Turbo>().0;
    if turbo == 0 {
        return; // 일시정지
    }
    let step = Duration::from_secs_f32(SIM_DT);
    for _ in 0..turbo {
        world.resource_mut::<Time>().advance_by(step);
        world.run_schedule(SimStep);
    }
}

/// 틱 스케줄 골격(SimStep + 단계 순서) + 빨리감기 드라이버를 설치한다.
/// 각 시뮬 플러그인은 자기 시스템을 `SimStep` 의 적절한 [`SimSet`]에 등록한다 —
/// 이 플러그인은 **골격·순서·드라이버만** 담당한다.
pub struct SchedulePlugin;

impl Plugin for SchedulePlugin {
    fn build(&self, app: &mut App) {
        app.init_schedule(SimStep)
            .init_resource::<Turbo>()
            .configure_sets(
                SimStep,
                (
                    SimSet::Sense,
                    SimSet::Move,
                    SimSet::Life,
                    SimSet::Population,
                )
                    .chain(),
            )
            // 시뮬 틱은 SimStep 에서: 감각/사고 → 이동 → 대사/포식 → 번식/사망.
            // (Ui·렌더는 Update 에 남아 프레임당 1회. drive_sim 이 프레임당 Turbo회 SimStep 을 돌림)
            .add_systems(Update, drive_sim.before(SimSet::Ui));
    }
}
